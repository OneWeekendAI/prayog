//! Output tools. Their arguments are declared here (so help and schemas are uniform) and the host
//! (prayog-mcp) runs them, because they need files and the rasteriser. `vtt` is pure and lives here
//! so it can be tested without a host.
use crate::host_tool;
use crate::registry::ToolDef;
use crate::scene::{action_kind, action_span, action_target, arr, is_reveal, kind_of, obj_id};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportPngArgs {
    /// Time in seconds (clamped to the scene).
    pub t: f64,
    /// Image width in pixels (default 1280).
    pub width: Option<u32>,
    /// File to write, relative to the repo (default exports/<scene title>-t<t>.png). Must end in .png.
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportSheetArgs {
    /// Number of evenly spaced frames, 1 to 24 (default 8).
    pub frames: Option<u32>,
    /// Sheet width in pixels (default 1600).
    pub width: Option<u32>,
    /// File to write, relative to the repo (default exports/<scene title>-sheet.png). Must end in .png.
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportVttArgs {
    /// File to write, relative to the repo (default exports/<scene title>.vtt). Must end in .vtt.
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportVideoArgs {
    /// "mp4" (H.264, default) or "gif".
    pub format: Option<String>,
    /// Output width in pixels (even; 160 to 3840). Give this or `preset`.
    pub width: Option<u32>,
    /// "720p" (default) or "1080p": the short side of the frame.
    pub preset: Option<String>,
    /// mp4: 24, 30 (default) or 60. gif: 1 to 50 (default 15).
    pub fps: Option<u32>,
    /// File to write, relative to the repo (default exports/<scene title>.mp4 or .gif, which is gitignored). Must end in the format's extension.
    pub path: Option<String>,
    /// Start of the clip in seconds (default 0). Format gif only.
    pub from: Option<f64>,
    /// End of the clip in seconds (default the scene end). Format gif only.
    pub to: Option<f64>,
    /// GIF loop count: 0 or absent = loop forever, n = play n extra times.
    #[serde(rename = "loop")]
    pub loop_count: Option<u16>,
    /// GIF only: Floyd-Steinberg dithering (default false; smoother gradients, larger file).
    pub dither: Option<bool>,
    /// mp4 only: add the voice-over made by `narrate`. The MP4 is written natively; if `ffmpeg` is on PATH the WAV is muxed in as AAC (one file with sound), else `<name>.mp4`, `<name>.wav` and `<name>.vtt` are left side by side and the result says so. Default false.
    pub narration: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenPreviewArgs {
    /// Open the default browser at the preview URL (default true). Set false to just get the URL.
    pub open_browser: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewStatusArgs {}

pub fn defs() -> Vec<ToolDef> {
    vec![
        host_tool!("open_preview", "output", 5, "THE way to show the user live progress: starts the built-in local live-preview server (127.0.0.1, read-only) and opens the browser on it. Call it once, before building; the page redraws itself after every edit, undo or redo, so do not restart it per edit, reload the page or start a dev server (npm run dev, vite, python -m http.server). Returns the URL; safe to call again. preview_status says whether a tab is connected.", OpenPreviewArgs, r#"{"open_browser":true}"#),
        host_tool!("preview_status", "output", 5, "Is the live preview running? Returns its URL, how many browser tabs are connected, and the scene revision.", PreviewStatusArgs, r#"{}"#),
        host_tool!("export_png", "output", 5, "Render the session scene at time t to a PNG file (and show it). Default path exports/<title>-t<t>.png.", ExportPngArgs, r#"{"t":4,"width":1280}"#),
        host_tool!("export_contact_sheet", "output", 5, "Render N evenly spaced frames as one labelled PNG grid file (and show it). Default path exports/<title>-sheet.png.", ExportSheetArgs, r#"{"frames":8,"width":1600,"path":"exports/img/my-lesson.png"}"#),
        host_tool!("export_vtt", "output", 5, "Write the caption texts as a WebVTT subtitle file: one cue per caption, from when it appears to when it fades out. Default path exports/<title>.vtt.", ExportVttArgs, r#"{}"#),
        host_tool!("export_video", "output", 5, "Render the session scene to an H.264 MP4 (default) or a GIF, natively (no browser, no ffmpeg): frames are rendered in parallel, then encoded with openh264 or, for format gif, with a global 256-colour palette (width default 640, fps default 15, optional from/to clip, loop, dither; identical consecutive frames are merged; refuses more than 1500 frames or about 50 MB, so lower fps/width or give from/to). Returns path, duration, frame count, size and elapsed time. Default path exports/<title>.mp4 or .gif.", ExportVideoArgs, r#"{"preset":"720p","fps":30}"#),
    ]
}

fn stamp(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// A caption cue: from when the caption appears to when it starts to fade out (or the scene ends).
pub fn cues(scene: &Value) -> Vec<(f64, f64, String)> {
    let duration = scene.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let tl = arr(scene, "timeline");
    let mut out: Vec<(f64, f64, String)> = vec![];
    for o in arr(scene, "objects").iter().filter(|o| kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption")) {
        let id = obj_id(o);
        let Some(start) = tl.iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)).map(|a| action_span(a).0).reduce(f64::min) else { continue };
        let mut end = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out" && action_span(a).0 >= start).map(|a| action_span(a).0).reduce(f64::min).unwrap_or(duration);
        // a narrated caption is on the subtitle track while it is spoken (audio + pad), not for the whole hold
        if let Some(need) = crate::tools::narration::need_secs(scene, id) {
            end = end.min(start + need);
        }
        let text = prayog_core::rich::plain(o.get("text").and_then(Value::as_str).unwrap_or("")).trim().to_string();
        if !text.is_empty() && end > start {
            out.push((start, end, text));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// WebVTT text for the scene's captions.
pub fn vtt(scene: &Value) -> String {
    let mut s = String::from("WEBVTT\n");
    for (i, (a, b, text)) in cues(scene).iter().enumerate() {
        s.push_str(&format!("\n{}\n{} --> {}\n{}\n", i + 1, stamp(*a), stamp(*b), text));
    }
    s
}
