//! Output tools: PNG, contact sheet, WebVTT, GIF (gif + color_quant) and native MP4 (prayog-raster frames -> openh264 -> `mp4` muxer).
//! No browser and no system ffmpeg: everything is Rust, with the OpenH264 C++ source built by the crate.
use bytes::Bytes;
use prayog_core::{frame_compiled, Compiled};
use prayog_tools::tools::output::ExportVideoArgs;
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
    if !hf.is_finite() || hf > prayog_raster::MAX_DIM as f64 {
        return Err(format!("frame height {hf} exceeds the maximum of {} px", prayog_raster::MAX_DIM));
    }
    let height = (hf as u32).max(2) & !1;
    Ok((width, height))
}

/// Render one frame to YUV 4:2:0 (rows beyond the even height are cropped).
fn frame_yuv(cp: &Compiled, t: f64, width: u32, height: u32) -> Result<YUVBuffer, String> {
    let dl = frame_compiled(cp, t);
    let pm = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width)?;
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
        return Err(format!("format `{}` is not supported (mp4 or gif)", a.format.as_deref().unwrap_or("")));
    }
    let fps = a.fps.unwrap_or(30);
    if ![24, 30, 60].contains(&fps) {
        return Err(format!("fps {fps} must be 24, 30 or 60"));
    }
    let (w, h) = video_dims(cp.scene.viewport.w as f64, cp.scene.viewport.h as f64, a)?;
    let duration = cp.scene.duration;
    if !(0.0..=prayog_core::ir::MAX_DURATION).contains(&duration) {
        return Err(format!("duration {duration} s outside 0..={} s", prayog_core::ir::MAX_DURATION));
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

/// GIF frame budget and rough size budget (bytes, estimated before rendering).
const GIF_MAX_FRAMES: u64 = 1500;
const GIF_MAX_BYTES: u64 = 50_000_000;

fn render_rgba(cp: &Compiled, t: f64, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let dl = frame_compiled(cp, t);
    let pm = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width)?;
    if pm.width() != width || pm.height() < height {
        return Err(format!("renderer produced {}x{}, wanted {width}x{height}", pm.width(), pm.height()));
    }
    Ok(pm.data()[..(width * height * 4) as usize].to_vec())
}

/// Map RGBA pixels to palette indices, optionally with Floyd-Steinberg error diffusion.
fn quantize(nq: &color_quant::NeuQuant, pal: &[u8], rgba: &[u8], w: usize, dither: bool) -> Vec<u8> {
    let n = rgba.len() / 4;
    if !dither {
        let mut cache = std::collections::HashMap::<u32, u8>::new();
        return rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| *cache.entry(u32::from_le_bytes([p[0], p[1], p[2], 255])).or_insert_with(|| nq.index_of(&[p[0], p[1], p[2], 255]) as u8))
            .collect();
    }
    let h = n / w;
    let mut err = vec![[0f32; 3]; n];
    let mut out = vec![0u8; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut c = [0u8; 3];
            for k in 0..3 {
                c[k] = (rgba[i * 4 + k] as f32 + err[i][k]).round().clamp(0.0, 255.0) as u8;
            }
            let idx = nq.index_of(&[c[0], c[1], c[2], 255]);
            out[i] = idx as u8;
            for k in 0..3 {
                let e = rgba[i * 4 + k] as f32 + err[i][k] - pal[idx * 3 + k] as f32;
                let mut put = |dx: isize, dy: usize, f: f32| {
                    let nx = x as isize + dx;
                    if nx >= 0 && (nx as usize) < w && y + dy < h {
                        err[(y + dy) * w + nx as usize][k] += e * f;
                    }
                };
                put(1, 0, 7.0 / 16.0);
                put(-1, 1, 3.0 / 16.0);
                put(0, 1, 5.0 / 16.0);
                put(1, 1, 1.0 / 16.0);
            }
        }
    }
    out
}

/// Render `cp` (optionally only `from..to`) to an animated GIF at `path`: one global 256-colour palette
/// (NeuQuant over a sample of frames), delays from the fps, identical consecutive frames merged.
pub fn export_gif(cp: &Compiled, a: &ExportVideoArgs, path: &Path) -> Result<Value, String> {
    use gif::{Encoder as GifEncoder, Frame, Repeat};
    let started = Instant::now();
    let fps = a.fps.unwrap_or(15);
    if !(1..=50).contains(&fps) {
        return Err(format!("gif fps {fps} must be between 1 and 50"));
    }
    if a.preset.is_some() {
        return Err("gif takes `width`, not `preset`".into());
    }
    let width = (a.width.unwrap_or(640)).clamp(0, 3840);
    if width < 16 {
        return Err(format!("width {width} must be between 16 and 3840"));
    }
    let (vw, vh) = (cp.scene.viewport.w as f64, cp.scene.viewport.h as f64);
    let hf = (vh * width as f64 / vw).round();
    if !hf.is_finite() || hf < 1.0 || hf > prayog_raster::MAX_DIM as f64 {
        return Err(format!("frame height {hf} outside 1..={} px", prayog_raster::MAX_DIM));
    }
    let (w, h) = (width, hf as u32);
    let duration = cp.scene.duration;
    let from = a.from.unwrap_or(0.0);
    let to = a.to.unwrap_or(duration);
    if !from.is_finite() || !to.is_finite() || from < 0.0 || to > duration + 1e-9 || to <= from {
        return Err(format!("time range {from}..{to} s must satisfy 0 <= from < to <= scene duration {duration} s"));
    }
    let clip = to - from;
    let frames = ((clip * fps as f64).ceil() as u64).max(1);
    let est = w as u64 * h as u64 * frames / 4;
    if frames > GIF_MAX_FRAMES || est > GIF_MAX_BYTES {
        return Err(format!(
            "gif would have {frames} frames (about {} MB); the limit is {GIF_MAX_FRAMES} frames / {} MB. Lower fps or width, or pick a shorter clip with from/to",
            est / 1_000_000,
            GIF_MAX_BYTES / 1_000_000
        ));
    }
    let time = |k: u64| (from + k as f64 / fps as f64).min(to);
    // palette from up to 12 evenly spaced frames
    let nsamp = frames.min(12);
    let samples: Vec<Vec<u8>> = (0..nsamp)
        .into_par_iter()
        .map(|s| render_rgba(cp, time(if nsamp == 1 { 0 } else { s * (frames - 1) / (nsamp - 1) }), w, h))
        .collect::<Result<_, _>>()?;
    let all: Vec<u8> = samples.concat();
    drop(samples);
    let nq = color_quant::NeuQuant::new(10, 256, &all);
    drop(all);
    let pal = nq.color_map_rgb();
    let dither = a.dither.unwrap_or(false);

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    let mut enc = GifEncoder::new(BufWriter::new(file), w as u16, h as u16, &pal).map_err(|e| format!("gif: {e}"))?;
    enc.set_repeat(match a.loop_count.unwrap_or(0) {
        0 => Repeat::Infinite,
        n => Repeat::Finite(n),
    })
    .map_err(|e| format!("gif: {e}"))?;
    // delay of frame k = centisecond boundary of k+1 minus that of k, so the total tracks the clip length
    let cs = |k: u64| (k as f64 * 100.0 / fps as f64).round() as u64;
    let mut pending: Option<(Vec<u8>, u64)> = None; // (indices, accumulated delay in cs)
    let mut written = 0u64;
    let write = |enc: &mut GifEncoder<BufWriter<std::fs::File>>, idx: Vec<u8>, delay: u64| -> Result<(), String> {
        let mut f = Frame::from_indexed_pixels(w as u16, h as u16, idx, None);
        f.delay = delay.min(u16::MAX as u64) as u16;
        enc.write_frame(&f).map_err(|e| format!("gif: {e}"))
    };
    let batch = (rayon::current_num_threads() * 2).max(4) as u64;
    let mut i = 0;
    while i < frames {
        let end = (i + batch).min(frames);
        let made: Vec<Vec<u8>> = (i..end)
            .into_par_iter()
            .map(|k| render_rgba(cp, time(k), w, h).map(|rgba| quantize(&nq, &pal, &rgba, w as usize, dither)))
            .collect::<Result<_, _>>()?;
        for (j, idx) in made.into_iter().enumerate() {
            let k = i + j as u64;
            let d = cs(k + 1) - cs(k);
            match pending.take() {
                Some((p, acc)) if p == idx => pending = Some((p, acc + d)),
                Some((p, acc)) => {
                    write(&mut enc, p, acc)?;
                    written += 1;
                    pending = Some((idx, d));
                }
                None => pending = Some((idx, d)),
            }
        }
        i = end;
    }
    if let Some((p, acc)) = pending {
        write(&mut enc, p, acc)?;
        written += 1;
    }
    drop(enc);
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "path": path.display().to_string(),
        "format": "gif",
        "width": w,
        "height": h,
        "fps": fps,
        "from": from,
        "to": to,
        "frames": frames,
        "encoded_frames": written,
        "merged_frames": frames - written,
        "duration": cs(frames) as f64 / 100.0,
        "loop": a.loop_count.unwrap_or(0),
        "dither": dither,
        "size_bytes": size,
        "elapsed_s": (started.elapsed().as_secs_f64() * 100.0).round() / 100.0,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prayog_core::Scene;

    fn scene() -> Compiled {
        let json = r##"{"version":"0.1","title":"Tiny Test","duration":1.5,"background":"#0f1117","viewport":{"w":640,"h":360},"trackers":{},
            "objects":[{"id":"t","type":"text","text":"hello","pos":[320,180],"size":48,"align":"center"}],
            "timeline":[{"action":"fade_in","target":"t","start":0.2,"duration":0.8}]}"##;
        Compiled::new(Scene::from_json(json).unwrap())
    }

    fn args0() -> ExportVideoArgs {
        ExportVideoArgs { format: None, width: None, preset: None, fps: None, path: None, from: None, to: None, loop_count: None, dither: None, narration: None }
    }

    fn find(buf: &[u8], tag: &[u8; 4]) -> Option<usize> {
        buf.windows(4).position(|w| w == tag)
    }
    fn be32(b: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    #[test]
    fn writes_a_valid_h264_mp4_with_the_right_frame_count_and_duration() {
        let dir = std::env::temp_dir().join(format!("prayog-export-test-{}", std::process::id()));
        let path = dir.join("tiny.mp4");
        let args = ExportVideoArgs { format: Some("mp4".into()), width: Some(320), fps: Some(24), ..args0() };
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

    fn decode(path: &Path) -> (gif::Repeat, u16, u16, Vec<u16>) {
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(gif::ColorOutput::Indexed);
        let mut d = o.read_info(std::fs::File::open(path).unwrap()).unwrap();
        let (w, h) = (d.width(), d.height());
        let mut delays = vec![];
        while let Some(f) = d.read_next_frame().unwrap() {
            delays.push(f.delay);
        }
        (d.repeat(), w, h, delays)
    }

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("prayog-gif-test-{}", std::process::id())).join(name)
    }

    #[test]
    fn gif_has_frames_size_loop_and_delays_and_merges_static_holds() {
        let path = tmp("a.gif");
        let args = ExportVideoArgs { format: Some("gif".into()), width: Some(320), fps: Some(10), ..args0() };
        let r = export_gif(&scene(), &args, &path).unwrap();
        assert_eq!(r["frames"], 15);
        let (rep, w, h, delays) = decode(&path);
        assert_eq!((w, h), (320, 180));
        assert!(matches!(rep, gif::Repeat::Infinite));
        // static tail (after the fade) and static head are merged into fewer frames
        assert!((delays.len() as u64) < 15 && delays.len() as u64 == r["encoded_frames"].as_u64().unwrap());
        let total: u32 = delays.iter().map(|d| *d as u32).sum();
        assert_eq!(total, 150, "delays sum to 1.5 s");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn gif_range_loop_dither_and_budget() {
        let path = tmp("b.gif");
        let args = ExportVideoArgs { format: Some("gif".into()), width: Some(200), fps: Some(10), from: Some(0.5), to: Some(1.0), loop_count: Some(3), dither: Some(true), ..args0() };
        let r = export_gif(&scene(), &args, &path).unwrap();
        assert_eq!(r["frames"], 5);
        let (rep, _, _, delays) = decode(&path);
        assert!(matches!(rep, gif::Repeat::Finite(3)));
        assert_eq!(delays.iter().map(|d| *d as u32).sum::<u32>(), 50);
        let bad = ExportVideoArgs { width: Some(200), fps: Some(50), ..args0() };
        let big = Compiled::new(prayog_core::Scene::from_json(r##"{"version":"0.1","title":"Long","duration":60,"background":"#000000","viewport":{"w":640,"h":360},"trackers":{},"objects":[],"timeline":[]}"##).unwrap());
        let e = export_gif(&big, &bad, &path).unwrap_err();
        assert!(e.contains("frames") && e.contains("from/to"), "{e}");
        assert!(export_gif(&scene(), &ExportVideoArgs { from: Some(1.0), to: Some(0.5), ..args0() }, &path).is_err());
        assert!(export_gif(&scene(), &ExportVideoArgs { to: Some(9.0), ..args0() }, &path).is_err());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn dims_paths_and_slugs() {
        let a = |w, p: Option<&str>| ExportVideoArgs { width: w, preset: p.map(String::from), ..args0() };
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
