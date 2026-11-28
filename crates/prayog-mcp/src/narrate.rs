//! Voice-over: the `narrate` tool and `export_video` with `narration: true`.
//! `narrate` speaks every captioned beat (see `prayog_tools::tools::narration`), stores each audio length in the scene,
//! stretches beats shorter than their audio, and writes one mono 16-bit WAV with each line at its beat's start.
//! The video stays pure Rust; the audio is muxed in as AAC only when `ffmpeg` is on PATH, else the files sit side by side.
use crate::export;
use crate::tts::{self, Opts};
use prayog_core::Compiled;
use prayog_tools::tools::narration::{self, NarrateArgs};
use prayog_tools::tools::output::ExportVideoArgs;
use prayog_tools::Session;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// The WAV the last `narrate` wrote (so `export_video` finds it when the video goes elsewhere).
static LAST_WAV: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Speak the scene's captions and write the WAV. `path_var` overrides PATH for finding speech engines (tests).
pub fn narrate(session: &mut Session, root: &Path, a: &NarrateArgs, path_var: Option<&OsStr>) -> Result<Value, String> {
    session.typed().map_err(|e| e.0)?;
    let tts = tts::backend(a.backend.as_deref().unwrap_or("auto"), path_var)?;
    let opts = Opts { voice: a.voice.clone(), wpm: a.wpm };
    let title = session.scene()["title"].as_str().unwrap_or("scene").to_string();
    let path = export::resolve_path(root, &a.path, &export::slug(&title), "wav")?;
    let spoken: Vec<_> = narration::beats(session.scene()).into_iter().filter(|b| !b.text.trim().is_empty()).collect();
    if spoken.is_empty() {
        return Err("the scene has no captions to speak (add some with timeline_beat or lesson_storyboard)".into());
    }
    let mut cache: std::collections::HashMap<String, Vec<i16>> = Default::default();
    let mut audio: Vec<Vec<i16>> = vec![];
    for b in &spoken {
        if !cache.contains_key(&b.text) {
            let pcm = tts.synth(&b.text, &opts).map_err(|e| format!("beat `{}`: {e}", b.caption))?;
            cache.insert(b.text.clone(), pcm);
        }
        audio.push(cache[&b.text].clone());
    }
    let rows: Vec<_> = spoken.iter().zip(&audio).map(|(b, p)| (b.caption.clone(), None, Some((p.len() as f64 / tts::RATE as f64).max(0.01)))).collect();
    let before = session.scene()["duration"].as_f64().unwrap_or(0.0);
    let out = narration::apply_durations(session, &rows, a.retime.unwrap_or(true)).map_err(|e| e.0)?;
    // start times may have moved: lay the audio out on the final timeline
    let by_id: std::collections::HashMap<String, Vec<i16>> = spoken.iter().zip(audio).map(|(b, p)| (b.caption.clone(), p)).collect();
    let placed: Vec<_> = narration::beats(session.scene()).into_iter().filter_map(|b| by_id.get(&b.caption).cloned().map(|p| (b, p))).collect();
    let total = session.scene()["duration"].as_f64().unwrap_or(0.0);
    let track = tts::assemble(&placed, total);
    tts::write_wav(&path, &track)?;
    *LAST_WAV.lock().map_err(|_| "lock poisoned")? = Some(path.clone());
    let overran = track.len() as f64 / tts::RATE as f64 > total + 0.01;
    Ok(json!({
        "path": path.display().to_string(),
        "backend": tts.name(),
        "sample_rate": tts::RATE,
        "samples": track.len(),
        "seconds": track.len() as f64 / tts::RATE as f64,
        "scene_duration": total,
        "scene_duration_before": before,
        "beats": out.data["beats"],
        "note": if overran { "the audio runs past the end of the scene (overlapping beats were queued): lengthen the last beat or lower the speaking rate" } else { "ok" },
    }))
}

/// What `export_video` did with the audio.
pub struct AudioReport {
    pub muxed: bool,
    pub note: String,
}

fn run_ffmpeg(ffmpeg: &Path, video: &Path, wav: &Path, out: &Path) -> Result<(), String> {
    let r = Command::new(ffmpeg)
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(video)
        .arg("-i")
        .arg(wav)
        .args(["-c:v", "copy", "-c:a", "aac", "-shortest"])
        .arg(out)
        .output()
        .map_err(|e| format!("cannot run ffmpeg: {e}"))?;
    if r.status.success() {
        Ok(())
    } else {
        Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&r.stderr).trim()))
    }
}

/// `export_video` with `narration: true`: write the pure-Rust MP4, then mux the WAV in with ffmpeg if it is on PATH,
/// else leave `<stem>.mp4`, `<stem>.wav` and `<stem>.vtt` side by side.
pub fn export_with_narration(cp: &Compiled, scene: &Value, a: &ExportVideoArgs, final_path: &Path, path_var: Option<&OsStr>) -> Result<Value, String> {
    let stem_wav = final_path.with_extension("wav");
    let wav = if stem_wav.is_file() {
        stem_wav.clone()
    } else {
        LAST_WAV.lock().map_err(|_| "lock poisoned")?.clone().filter(|p| p.is_file()).ok_or("narration: true needs a WAV: call `narrate` first (it writes exports/<title>.wav next to the default video)")?
    };
    let secs = tts::wav_samples(&wav)? as f64 / tts::RATE as f64;
    if (secs - cp.scene.duration).abs() > 0.15 {
        return Err(format!("the narration WAV is {secs:.2}s but the scene lasts {:.2}s (the scene changed after `narrate`): call `narrate` again", cp.scene.duration));
    }
    let ffmpeg = tts::which("ffmpeg", path_var);
    let video_path = if ffmpeg.is_some() { final_path.with_extension("video-only.mp4") } else { final_path.to_path_buf() };
    let mut report = export::export_video(cp, a, &video_path)?;
    // side files: the WAV next to the video, and the captions
    if wav != stem_wav {
        std::fs::copy(&wav, &stem_wav).map_err(|e| format!("cannot copy {} to {}: {e}", wav.display(), stem_wav.display()))?;
    }
    let vtt_path = final_path.with_extension("vtt");
    if !prayog_tools::tools::output::cues(scene).is_empty() {
        export::write_file(&vtt_path, prayog_tools::tools::output::vtt(scene).as_bytes())?;
    }
    let audio = match &ffmpeg {
        Some(ff) => match run_ffmpeg(ff, &video_path, &stem_wav, final_path) {
            Ok(()) => {
                let _ = std::fs::remove_file(&video_path);
                AudioReport { muxed: true, note: "audio muxed into the MP4 as AAC with ffmpeg".into() }
            }
            Err(e) => {
                std::fs::rename(&video_path, final_path).map_err(|x| format!("cannot move the video: {x}"))?;
                AudioReport { muxed: false, note: format!("{e}; the video has no sound, use the .wav next to it") }
            }
        },
        None => AudioReport { muxed: false, note: "ffmpeg is not on PATH, so the audio was not muxed: the silent .mp4, the .wav and the .vtt are side by side (install ffmpeg and export again to get one file with sound)".into() },
    };
    report["path"] = json!(final_path.display().to_string());
    report["size_bytes"] = json!(std::fs::metadata(final_path).map(|m| m.len()).unwrap_or(0));
    report["narration"] = json!({
        "audio": if audio.muxed { "muxed" } else { "side_by_side" },
        "wav": stem_wav.display().to_string(),
        "vtt": vtt_path.is_file().then(|| vtt_path.display().to_string()),
        "ffmpeg": ffmpeg.map(|p| p.display().to_string()),
        "note": audio.note,
    });
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prayog_tools::{call, MemIo};
    use std::ffi::OsString;

    fn all_on(s: &mut Session) {
        let all: Vec<String> = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        s.enabled.extend(all);
    }

    fn lesson() -> Session {
        let mut s = Session::new(Box::new(MemIo::default()));
        all_on(&mut s);
        call(&mut s, "scene_new", json!({"title": "Voice Test"})).unwrap();
        call(&mut s, "timeline_beat", json!({"caption": "Short.", "id": "a"})).unwrap();
        call(&mut s, "timeline_beat", json!({"caption": "The area is $\\frac{1}{2}bh$ and so $x^2 = 4$, which makes this one long enough to need a stretch.", "narration": "Half base times height, and x squared equals four. Remember that the second line is deliberately wordy so the audio is longer than the caption.", "id": "b"})).unwrap();
        s
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("prayog-narr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn args(path: &str) -> NarrateArgs {
        NarrateArgs { backend: Some("tone".into()), voice: None, wpm: None, path: Some(path.into()), retime: None }
    }

    #[test]
    fn narrate_writes_a_wav_with_the_expected_sample_count_and_stretches_beats() {
        let root = tmp("wav");
        let mut s = lesson();
        let r = narrate(&mut s, &root, &args("out/v.wav"), None).unwrap();
        let wav = root.join("out/v.wav");
        let n = tts::wav_samples(&wav).unwrap() as usize;
        assert_eq!(n as u64, r["samples"].as_u64().unwrap());
        let total = s.scene()["duration"].as_f64().unwrap();
        assert_eq!(n, (total * tts::RATE as f64).ceil() as usize, "the track covers the scene");
        let beats = narration::beats(s.scene());
        assert_eq!(beats.len(), 2);
        for b in &beats {
            let d = b.duration.expect("audio length stored");
            assert!(b.end - b.start + 1e-6 >= d + narration::PAD, "{} lasts {} but its audio is {d}", b.caption, b.end - b.start);
        }
        // the tone backend speaks chars / 15 s: the override text, not the caption, sets beat b's length
        let b = &beats[1];
        let spoken_chars = b.text.chars().count() as f64;
        assert!((b.duration.unwrap() - spoken_chars / tts::TONE_CHARS_PER_SEC).abs() < 0.01);
        assert!(b.text.contains("x squared equals four"));
        // the scene still validates and keeps narration data
        assert!(s.typed().unwrap().narration.len() == 2);
    }

    #[test]
    fn narrate_errors_without_captions_and_for_unknown_or_unkeyed_backends() {
        let root = tmp("err");
        let mut s = Session::new(Box::new(MemIo::default()));
        all_on(&mut s);
        call(&mut s, "scene_new", json!({"title": "Empty"})).unwrap();
        assert!(narrate(&mut s, &root, &args("e.wav"), None).unwrap_err().contains("no captions"));
        let mut s = lesson();
        let mut a = args("e.wav");
        a.backend = Some("nope".into());
        assert!(narrate(&mut s, &root, &a, None).unwrap_err().contains("unknown backend"));
    }

    #[test]
    fn auto_without_engines_gives_an_install_hint_and_cloud_needs_a_key() {
        let empty = OsString::from(tmp("emptypath"));
        let e = tts::backend("auto", Some(&empty)).err().unwrap();
        assert!(e.contains("espeak-ng") && e.contains("say"), "{e}");
        // no key, nothing is sent
        if std::env::var("OPENAI_API_KEY").is_err() {
            assert!(tts::backend("openai", None).err().unwrap().contains("OPENAI_API_KEY"));
        }
        if std::env::var("ELEVENLABS_API_KEY").is_err() {
            assert!(tts::backend("elevenlabs", None).err().unwrap().contains("ELEVENLABS_API_KEY"));
        }
    }

    fn small_args() -> ExportVideoArgs {
        serde_json::from_value(json!({"width": 320, "fps": 24})).unwrap()
    }

    #[test]
    fn export_without_ffmpeg_leaves_mp4_wav_and_vtt_side_by_side() {
        let root = tmp("noff");
        let mut s = lesson();
        narrate(&mut s, &root, &args("vid/lesson.wav"), None).unwrap();
        let cp = Compiled::new(s.typed().unwrap());
        let empty = OsString::from(tmp("emptypath2"));
        let r = export_with_narration(&cp, s.scene(), &small_args(), &root.join("vid/lesson.mp4"), Some(&empty)).unwrap();
        assert_eq!(r["narration"]["audio"], "side_by_side");
        assert!(r["narration"]["note"].as_str().unwrap().contains("ffmpeg is not on PATH"));
        for f in ["lesson.mp4", "lesson.wav", "lesson.vtt"] {
            assert!(root.join("vid").join(f).is_file(), "{f} missing");
        }
        assert!(!root.join("vid/lesson.video-only.mp4").exists());
    }

    #[test]
    fn export_refuses_a_stale_wav() {
        let root = tmp("stale");
        let mut s = lesson();
        narrate(&mut s, &root, &args("v.wav"), None).unwrap();
        call(&mut s, "timeline_beat", json!({"caption": "Added later, so the audio is stale.", "id": "c"})).unwrap();
        let cp = Compiled::new(s.typed().unwrap());
        let e = export_with_narration(&cp, s.scene(), &small_args(), &root.join("v.mp4"), None).unwrap_err();
        assert!(e.contains("narrate"), "{e}");
    }

    fn ffprobe(file: &Path) -> String {
        let o = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type,codec_name", "-of", "csv=p=0"]).arg(file).output().expect("ffprobe");
        String::from_utf8_lossy(&o.stdout).to_string()
    }

    #[test]
    #[ignore = "needs ffmpeg and ffprobe on PATH"]
    fn export_with_ffmpeg_makes_an_mp4_with_an_audio_stream() {
        let root = tmp("ff");
        let mut s = lesson();
        narrate(&mut s, &root, &args("lesson.wav"), None).unwrap();
        let cp = Compiled::new(s.typed().unwrap());
        let r = export_with_narration(&cp, s.scene(), &small_args(), &root.join("lesson.mp4"), None).unwrap();
        assert_eq!(r["narration"]["audio"], "muxed", "{r}");
        let streams = ffprobe(&root.join("lesson.mp4"));
        assert!(streams.contains("video") && streams.contains("audio") && streams.contains("aac"), "{streams}");
        assert!(!root.join("lesson.video-only.mp4").exists());
    }

    #[test]
    #[ignore = "needs a real speech engine (macOS say or espeak-ng)"]
    fn real_engine_speaks_the_captions() {
        let root = tmp("real");
        let mut s = lesson();
        let mut a = args("real.wav");
        a.backend = Some("auto".into());
        let r = narrate(&mut s, &root, &a, None).unwrap();
        assert!(r["samples"].as_u64().unwrap() > tts::RATE as u64);
        let wav = std::fs::read(root.join("real.wav")).unwrap();
        let pcm = tts::wav_to_pcm(&wav).unwrap();
        assert!(pcm.iter().any(|&v| v.unsigned_abs() > 500), "speech should not be silent");
    }

    /// Dev harness: PRAYOG_SAMPLE_SCENE=<repo-relative scene.json> PRAYOG_SAMPLE_OUT=<dir> cargo test -p prayog-mcp sample_scene -- --ignored --nocapture
    #[test]
    #[ignore = "writes a narrated sample video; set PRAYOG_SAMPLE_SCENE and PRAYOG_SAMPLE_OUT"]
    fn sample_scene_narrated_with_the_real_engine() {
        let (Ok(scene), Ok(out)) = (std::env::var("PRAYOG_SAMPLE_SCENE"), std::env::var("PRAYOG_SAMPLE_OUT")) else { return };
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut s = Session::new(Box::new(prayog_tools::io::DirIo(repo)));
        all_on(&mut s);
        call(&mut s, "scene_open", json!({"path": scene})).unwrap();
        let out = PathBuf::from(out);
        let mut a = args("m04.wav");
        a.backend = Some(std::env::var("PRAYOG_SAMPLE_BACKEND").unwrap_or_else(|_| "auto".into()));
        let r = narrate(&mut s, &out, &a, None).unwrap();
        println!("narrate: {r}");
        let cp = Compiled::new(s.typed().unwrap());
        let v = export_with_narration(&cp, s.scene(), &small_args(), &out.join("m04.mp4"), None).unwrap();
        println!("export: {v}");
    }
}
