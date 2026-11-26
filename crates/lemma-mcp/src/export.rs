//! Output tools: PNG, contact sheet, WebVTT and native MP4 (lemma-raster frames -> openh264 -> `mp4` muxer).
//! No browser and no system ffmpeg: everything is Rust, with the OpenH264 C++ source built by the crate.
use bytes::Bytes;
use lemma_core::{frame_compiled, Compiled};
use lemma_tools::tools::output::ExportVideoArgs;
use mp4::{AvcConfig, FourCC, MediaConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig, TrackType};
use openh264::encoder::{BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, QpRange, RateControlMode, UsageType, VuiConfig};
use openh264::OpenH264API;
use openh264::formats::{RgbaSliceU8, YUVBuffer};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::io::BufWriter;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

/// File-name friendly form of a scene title.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "scene".into() } else { out }
}

/// `path` (relative to the repo, no `..`, right extension) or the default `exports/<name>`.
pub fn resolve_path(root: &Path, path: &Option<String>, default_name: &str, ext: &str) -> Result<PathBuf, String> {
    let rel = match path {
        Some(p) => p.trim().to_string(),
        None => format!("exports/{default_name}.{ext}"),
    };
    let p = Path::new(&rel);
    if rel.is_empty() || p.is_absolute() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(format!("path `{rel}` must be relative to the repo and must not contain `..` (e.g. exports/lesson.{ext})"));
    }
    if p.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case(ext)) {
        return Err(format!("path `{rel}` must end in .{ext}"));
    }
    Ok(root.join(p))
}

pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Output frame size: even sides, the scene's aspect ratio.
pub fn video_dims(vw: f64, vh: f64, a: &ExportVideoArgs) -> Result<(u32, u32), String> {
    let width = match (a.width, a.preset.as_deref()) {
        (Some(_), Some(_)) => return Err("give width or preset, not both".into()),
        (Some(w), None) if (160..=3840).contains(&w) => w,
        (Some(w), None) => return Err(format!("width {w} must be between 160 and 3840")),
        (None, p) => {
            let short = match p.unwrap_or("720p") {
                "720p" => 720.0,
                "1080p" => 1080.0,
                o => return Err(format!("unknown preset `{o}` (720p or 1080p)")),
            };
            (vw * short / vw.min(vh)).round() as u32
        }
    };
    let width = width & !1;
    let hf = (vh * width as f64 / vw).round();
    if !hf.is_finite() || hf > lemma_raster::MAX_DIM as f64 {
        return Err(format!("frame height {hf} exceeds the maximum of {} px", lemma_raster::MAX_DIM));
    }
    let height = (hf as u32).max(2) & !1;
    Ok((width, height))
}

/// Render one frame to YUV 4:2:0 (rows beyond the even height are cropped).
fn frame_yuv(cp: &Compiled, t: f64, width: u32, height: u32) -> Result<YUVBuffer, String> {
    let dl = frame_compiled(cp, t);
    let pm = lemma_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width)?;
    if pm.width() != width || pm.height() < height {
        return Err(format!("renderer produced {}x{}, wanted {width}x{height}", pm.width(), pm.height()));
    }
    // the background is opaque, so premultiplied and straight RGBA are the same
    let data = &pm.data()[..(width * height * 4) as usize];
    Ok(YUVBuffer::from_rgba8_source(RgbaSliceU8::new(data, (width as usize, height as usize))))
}

/// Strip the Annex B start code (00 00 01 or 00 00 00 01).
fn strip_start(nal: &[u8]) -> &[u8] {
    let z = nal.iter().take_while(|b| **b == 0).count();
    if z >= 2 && nal.get(z) == Some(&1) { &nal[z + 1..] } else { nal }
}

struct Sink {
    mux: Mp4Writer<BufWriter<std::fs::File>>,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
    pending: Option<Mp4Sample>,
    next_start: u64,
    frame_ticks: u32,
    width: u16,
    height: u16,
    samples: u64,
}

const TIMESCALE: u32 = 90_000;

impl Sink {
    /// One encoded frame (Annex B NAL units). The first IDR carries the SPS and PPS the track needs.
    fn push(&mut self, nals: &[Vec<u8>]) -> Result<(), String> {
        let mut avcc: Vec<u8> = vec![];
        let (mut sync, mut has_slice) = (false, false);
        for n in nals {
            let nal = strip_start(n);
            if nal.is_empty() {
                continue;
            }
            match nal[0] & 0x1f {
                7 => self.sps = self.sps.take().or_else(|| Some(nal.to_vec())),
                8 => self.pps = self.pps.take().or_else(|| Some(nal.to_vec())),
                t @ (1 | 5 | 6) => {
                    sync |= t == 5;
                    has_slice |= t != 6;
                    avcc.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    avcc.extend_from_slice(nal);
                }
                _ => {}
            }
        }
        let start = self.next_start;
        self.next_start += self.frame_ticks as u64;
        if !has_slice {
            // the encoder dropped this frame: the previous picture stays on screen for one more frame
            if let Some(p) = self.pending.as_mut() {
                p.duration += self.frame_ticks;
            }
            return Ok(());
        }
        if self.samples == 0 {
            let (Some(sps), Some(pps)) = (self.sps.clone(), self.pps.clone()) else { return Err("the first encoded frame has no SPS/PPS".into()) };
            let cfg = TrackConfig { track_type: TrackType::Video, timescale: TIMESCALE, language: "und".into(), media_conf: MediaConfig::AvcConfig(AvcConfig { width: self.width, height: self.height, seq_param_set: sps, pic_param_set: pps }) };
            self.mux.add_track(&cfg).map_err(|e| format!("mp4 track: {e}"))?;
        }
        self.flush()?;
        self.pending = Some(Mp4Sample { start_time: start, duration: self.frame_ticks, rendering_offset: 0, is_sync: sync, bytes: Bytes::from(avcc) });
        self.samples += 1;
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        if let Some(p) = self.pending.take() {
            self.mux.write_sample(1, &p).map_err(|e| format!("mp4 write: {e}"))?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<(), String> {
        self.flush()?;
        self.mux.write_end().map_err(|e| format!("mp4 finish: {e}"))
    }
}

/// Render `cp` to an H.264 MP4 at `path`. Frames are rendered in parallel (rayon) in batches and fed,
/// in order, to the encoder thread through a bounded queue.
pub fn export_video(cp: &Compiled, a: &ExportVideoArgs, path: &Path) -> Result<Value, String> {
    let started = Instant::now();
    if a.format.as_deref().is_some_and(|f| !f.eq_ignore_ascii_case("mp4")) {
        return Err(format!("format `{}` is not supported (mp4 only)", a.format.as_deref().unwrap_or("")));
    }
    let fps = a.fps.unwrap_or(30);
    if ![24, 30, 60].contains(&fps) {
        return Err(format!("fps {fps} must be 24, 30 or 60"));
    }
    let (w, h) = video_dims(cp.scene.viewport.w as f64, cp.scene.viewport.h as f64, a)?;
    let duration = cp.scene.duration;
    if !(0.0..=lemma_core::ir::MAX_DURATION).contains(&duration) {
        return Err(format!("duration {duration} s outside 0..={} s", lemma_core::ir::MAX_DURATION));
    }
    let frames = ((duration * fps as f64).ceil() as u64).max(1);
    if frames > 600 * 120 {
        return Err(format!("{frames} frames exceeds the export limit"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    let cfg = Mp4Config { major_brand: FourCC::from(*b"isom"), minor_version: 512, compatible_brands: ["isom", "iso2", "avc1", "mp41"].iter().map(|b| FourCC::from(<[u8; 4]>::try_from(b.as_bytes()).unwrap_or(*b"isom"))).collect(), timescale: TIMESCALE };
    // (movie and track share one timescale: the muxer converts durations sample by sample, so any other value drifts)
    let mux = Mp4Writer::write_start(BufWriter::new(file), &cfg).map_err(|e| format!("mp4: {e}"))?;
    let mut sink = Sink { mux, sps: None, pps: None, pending: None, next_start: 0, frame_ticks: TIMESCALE / fps, width: w as u16, height: h as u16, samples: 0 };

    let short = w.min(h);
    let bitrate = (short as u64 * short as u64 * 16 * fps as u64 / 30).clamp(1_000_000, 40_000_000) as u32;
    let econf = EncoderConfig::new()
        .bitrate(BitRate::from_bps(bitrate))
        .max_frame_rate(FrameRate::from_hz(fps as f32))
        .skip_frames(false)
        .usage_type(UsageType::ScreenContentRealTime)
        .rate_control_mode(RateControlMode::Quality)
        .qp(QpRange::new(8, 28))
        .adaptive_quantization(false)
        .background_detection(false)
        .intra_frame_period(IntraFramePeriod::from_num_frames(fps * 2))
        .vui(VuiConfig::bt601());
    let mut enc = Encoder::with_api_config(OpenH264API::from_source(), econf).map_err(|e| format!("encoder: {e}"))?;

    // encoder thread: takes YUV batches in order, returns the muxer sink when the queue closes
    let (tx, rx) = mpsc::sync_channel::<Vec<YUVBuffer>>(2);
    let worker = std::thread::spawn(move || -> Result<Sink, String> {
        for batch in rx {
            for yuv in batch {
                let bs = enc.encode(&yuv).map_err(|e| format!("encode: {e}"))?;
                let mut nals: Vec<Vec<u8>> = vec![];
                for l in 0..bs.num_layers() {
                    let Some(layer) = bs.layer(l) else { continue };
                    for n in 0..layer.nal_count() {
                        if let Some(nal) = layer.nal_unit(n) {
                            nals.push(nal.to_vec());
                        }
                    }
                }
                sink.push(&nals)?;
            }
        }
        Ok(sink)
    });

    let batch = (rayon::current_num_threads() * 2).max(4) as u64;
    let mut render_err: Option<String> = None;
    let mut i = 0;
    while i < frames {
        let end = (i + batch).min(frames);
        let made: Result<Vec<YUVBuffer>, String> = (i..end).into_par_iter().map(|k| frame_yuv(cp, (k as f64 / fps as f64).min(duration), w, h)).collect();
        match made {
            Ok(b) => {
                if tx.send(b).is_err() {
                    break; // the encoder stopped: its error is collected below
                }
            }
            Err(e) => {
                render_err = Some(e);
                break;
            }
        }
        i = end;
    }
    drop(tx);
    let sink = worker.join().map_err(|_| "the encoder thread panicked".to_string())??;
    if let Some(e) = render_err {
        return Err(e);
    }
    let written = sink.samples;
    sink.finish()?;
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "path": path.display().to_string(),
        "format": "mp4",
        "codec": "h264",
        "width": w,
        "height": h,
        "fps": fps,
        "frames": frames,
        "encoded_frames": written,
        "duration": frames as f64 / fps as f64,
        "scene_duration": duration,
        "size_bytes": size,
        "elapsed_s": (started.elapsed().as_secs_f64() * 100.0).round() / 100.0,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lemma_core::Scene;

    fn scene() -> Compiled {
        let json = r##"{"version":"0.1","title":"Tiny Test","duration":1.5,"background":"#0f1117","viewport":{"w":640,"h":360},"trackers":{},
            "objects":[{"id":"t","type":"text","text":"hello","pos":[320,180],"size":48,"align":"center"}],
            "timeline":[{"action":"fade_in","target":"t","start":0.2,"duration":0.8}]}"##;
        Compiled::new(Scene::from_json(json).unwrap())
    }

    fn find(buf: &[u8], tag: &[u8; 4]) -> Option<usize> {
        buf.windows(4).position(|w| w == tag)
    }
    fn be32(b: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    #[test]
    fn writes_a_valid_h264_mp4_with_the_right_frame_count_and_duration() {
        let dir = std::env::temp_dir().join(format!("lemma-export-test-{}", std::process::id()));
        let path = dir.join("tiny.mp4");
        let args = ExportVideoArgs { format: Some("mp4".into()), width: Some(320), preset: None, fps: Some(24), path: None };
        let r = export_video(&scene(), &args, &path).unwrap();
        assert_eq!(r["frames"], 36);
        assert_eq!((r["width"].as_u64(), r["height"].as_u64()), (Some(320), Some(180)));
        let b = std::fs::read(&path).unwrap();
        assert_eq!(&b[4..8], b"ftyp");
        assert!(find(&b, b"avc1").is_some() && find(&b, b"avcC").is_some(), "H.264 track");
        let stsz = find(&b, b"stsz").unwrap();
        assert_eq!(be32(&b, stsz + 12), 36, "sample count");
        let mvhd = find(&b, b"mvhd").unwrap();
        let (ts, dur) = (be32(&b, mvhd + 16) as f64, be32(&b, mvhd + 20) as f64);
        assert!((dur / ts - 1.5).abs() < 0.005, "duration {}", dur / ts);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dims_paths_and_slugs() {
        let a = |w, p: Option<&str>| ExportVideoArgs { format: None, width: w, preset: p.map(String::from), fps: None, path: None };
        assert_eq!(video_dims(1280.0, 720.0, &a(None, None)).unwrap(), (1280, 720));
        assert_eq!(video_dims(1280.0, 720.0, &a(None, Some("1080p"))).unwrap(), (1920, 1080));
        assert_eq!(video_dims(720.0, 1280.0, &a(None, Some("720p"))).unwrap(), (720, 1280));
        assert_eq!(video_dims(1280.0, 720.0, &a(Some(641), None)).unwrap(), (640, 360));
        assert!(video_dims(1280.0, 720.0, &a(Some(640), Some("720p"))).is_err());
        assert!(video_dims(1280.0, 720.0, &a(None, Some("4k"))).is_err());
        assert_eq!(slug("What is a derivative?"), "what-is-a-derivative");
        let root = Path::new("/repo");
        assert_eq!(resolve_path(root, &None, "x", "mp4").unwrap(), Path::new("/repo/exports/x.mp4"));
        assert!(resolve_path(root, &Some("../evil.mp4".into()), "x", "mp4").is_err());
        assert!(resolve_path(root, &Some("/etc/x.mp4".into()), "x", "mp4").is_err());
        assert!(resolve_path(root, &Some("a/b.txt".into()), "x", "mp4").is_err());
    }
}
