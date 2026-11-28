//! Voice-over data and timing (pure; the speech itself is made by the host, see prayog-mcp `tts`).
//! A scene keeps `narration: [{caption, text?, duration?}]`, keyed by caption object id. A beat is spoken from its caption
//! (TeX turned into words) unless `text` overrides it; `duration` is the synthesized audio length, which retiming respects.
use crate::host_tool;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{action_kind, action_span, action_target, arr, is_reveal, kind_of, obj_id};
use crate::session::Session;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// Silence kept after the audio of a beat, before its caption fades out (seconds).
pub const PAD: f64 = 0.35;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NarrateArgs {
    /// TTS backend: "auto" (default: say, then espeak-ng), "say", "espeak-ng", "elevenlabs" or "openai" (the last two only
    /// with ELEVENLABS_API_KEY / OPENAI_API_KEY set; they send the narration text to that service) or "tone" (silent test sound).
    pub backend: Option<String>,
    /// Voice name of the backend (say: `say -v ?`; espeak-ng: e.g. en-us; cloud: the voice id / name).
    pub voice: Option<String>,
    /// Speaking rate: words per minute for say / espeak-ng (default: the backend's own).
    pub wpm: Option<u32>,
    /// WAV file to write, relative to the repo (default exports/<title>.wav). Must end in .wav.
    pub path: Option<String>,
    /// Stretch beats that are shorter than their audio (default true).
    pub retime: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NarrationEntry {
    /// Id of the caption text object (for example `beat1_caption`).
    pub caption: String,
    /// Spoken text overriding the caption.
    pub text: Option<String>,
    /// Audio length in seconds (normally set by `narrate`).
    pub duration: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NarrationSetArgs {
    /// Entries to add or replace, by caption id.
    pub beats: Vec<NarrationEntry>,
    /// Stretch beats shorter than their audio afterwards (default true).
    pub retime: Option<bool>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        host_tool!("narrate", "output", 5, "Voice-over: speak every captioned beat (its `narration` text if the beat has one, else the caption with $TeX$ turned into words: \\frac{a}{b} is \"a over b\", ^2 \"squared\", \\pi \"pi\", = \"equals\"), write the audio as a WAV (default exports/<title>.wav, mono 16-bit PCM), record each beat's audio length in the scene and stretch any beat shorter than its audio (so the video never cuts the voice; lesson_retime respects it too). Backends: auto (say on macOS, else espeak-ng; error with an install hint if neither), say, espeak-ng, elevenlabs / openai (only when ELEVENLABS_API_KEY / OPENAI_API_KEY is set; they send the text to that service), tone (silent test sound). Returns the per-beat durations. export_video with narration: true then adds the audio.", NarrateArgs, r#"{"backend":"auto"}"#),
        crate::tool!("narration_set", "output", 5, "Set the spoken text and/or audio length of captions by caption id (for audio made elsewhere), then stretch beats shorter than their audio (retime: false skips that). Beats and storyboard beats also take a `narration` text.", NarrationSetArgs, r#"{"beats":[{"caption":"beat1_caption","duration":4.2}]}"#, narration_set),
    ]
}

/// One caption beat as the narrator sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct NBeat {
    pub caption: String,
    /// Text to speak (override or the caption turned into words).
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub duration: Option<f64>,
}

fn entry<'a>(scene: &'a Value, caption: &str) -> Option<&'a Value> {
    arr(scene, "narration").iter().find(|e| e.get("caption").and_then(Value::as_str) == Some(caption))
}

/// Audio length stored for a caption, if it was synthesized.
pub fn audio_secs(scene: &Value, caption: &str) -> Option<f64> {
    entry(scene, caption)?.get("duration")?.as_f64().filter(|d| d.is_finite() && *d > 0.0)
}

/// Time a beat must last for its audio: the audio plus `PAD`.
pub fn need_secs(scene: &Value, caption: &str) -> Option<f64> {
    audio_secs(scene, caption).map(|d| d + PAD)
}

/// All captioned beats in time order with the text to speak.
pub fn beats(scene: &Value) -> Vec<NBeat> {
    let tl = arr(scene, "timeline");
    let duration = scene.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let mut out = vec![];
    for o in arr(scene, "objects").iter().filter(|o| kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption")) {
        let id = obj_id(o);
        let Some(start) = tl.iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)).map(|a| action_span(a).0).reduce(f64::min) else { continue };
        let end = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out" && action_span(a).0 >= start).map(|a| action_span(a).0).reduce(f64::min).unwrap_or(duration);
        let ov = entry(scene, id).and_then(|e| e.get("text")).and_then(Value::as_str).filter(|t| !t.trim().is_empty());
        let text = match ov {
            Some(t) => tex_to_speech(t),
            None => tex_to_speech(o.get("text").and_then(Value::as_str).unwrap_or("")),
        };
        out.push(NBeat { caption: id.to_string(), text, start, end, duration: audio_secs(scene, id) });
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// Record (or clear) a spoken-text override for a caption; used by `timeline_beat` and the storyboard.
pub fn set_text(s: &mut Session, caption: &str, text: &str) -> Result<()> {
    upsert(s, &[(caption.to_string(), Some(text.to_string()), None)])
}

fn upsert(s: &mut Session, rows: &[(String, Option<String>, Option<f64>)]) -> Result<()> {
    s.edit(|d| {
        let list = d.scene.as_object_mut().ok_or("scene is not an object")?.entry("narration").or_insert_with(|| json!([]));
        let list = list.as_array_mut().ok_or("narration is not an array")?;
        for (cap, text, dur) in rows {
            let pos = list.iter().position(|e| e.get("caption").and_then(Value::as_str) == Some(cap.as_str()));
            let e = match pos {
                Some(p) => &mut list[p],
                None => {
                    list.push(json!({"caption": cap}));
                    list.last_mut().ok_or("narration list is empty")?
                }
            };
            if let Some(t) = text {
                e["text"] = json!(t);
            }
            if let Some(du) = dur {
                e["duration"] = json!((du * 1e6).round() / 1e6);
            }
        }
        Ok(())
    })
}

/// Store audio lengths (caption id, seconds) and, unless `retime` is false, stretch every beat shorter than its audio.
pub fn apply_durations(s: &mut Session, rows: &[(String, Option<String>, Option<f64>)], retime: bool) -> Result<Outcome> {
    let known: Vec<String> = beats(s.scene()).into_iter().map(|b| b.caption).collect();
    for (cap, _, d) in rows {
        if !known.contains(cap) {
            return Err(ToolError(format!("`{cap}` is not a revealed caption of this scene (captions: {})", known.join(", "))));
        }
        if d.is_some_and(|d| !(d.is_finite() && d > 0.0)) {
            return Err(ToolError(format!("duration of `{cap}` must be a positive number of seconds")));
        }
    }
    let before = s.scene()["duration"].as_f64().unwrap_or(0.0);
    s.batch("narration_set", |s| {
        upsert(s, rows)?;
        if retime && !arr(s.scene(), "narration").is_empty() && rows.iter().any(|r| r.2.is_some()) {
            crate::tools::lesson::stretch_to_narration(s)?;
        }
        Ok(())
    })?;
    let after = s.scene()["duration"].as_f64().unwrap_or(0.0);
    let list: Vec<Value> = beats(s.scene()).iter().map(|b| json!({"caption": b.caption, "start": b.start, "end": b.end, "audio_seconds": b.duration, "text": b.text})).collect();
    Ok(Outcome::new(format!("narration for {} caption(s); scene {before:.1}s to {after:.1}s", rows.len())).changed(rows.iter().map(|r| r.0.clone()).collect()).data(json!({"beats": list, "duration_before": before, "duration_after": after})))
}

fn narration_set(s: &mut Session, a: NarrationSetArgs) -> Result<Outcome> {
    let rows: Vec<_> = a.beats.into_iter().map(|e| (e.caption, e.text, e.duration)).collect();
    apply_durations(s, &rows, a.retime.unwrap_or(true))
}

// ---------------------------------------------------------------- TeX to speech

struct P<'a> {
    c: &'a [char],
    i: usize,
}

impl P<'_> {
    /// The next `{group}` (its raw inside) or single token.
    fn arg(&mut self) -> String {
        while self.i < self.c.len() && self.c[self.i] == ' ' {
            self.i += 1;
        }
        if self.i >= self.c.len() {
            return String::new();
        }
        if self.c[self.i] == '{' {
            let mut depth = 0;
            let start = self.i + 1;
            while self.i < self.c.len() {
                match self.c[self.i] {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            let s: String = self.c[start..self.i].iter().collect();
                            self.i += 1;
                            return s;
                        }
                    }
                    _ => {}
                }
                self.i += 1;
            }
            return self.c[start..].iter().collect();
        }
        if self.c[self.i] == '\\' {
            let st = self.i;
            self.i += 1;
            while self.i < self.c.len() && self.c[self.i].is_ascii_alphabetic() {
                self.i += 1;
            }
            if self.i == st + 1 && self.i < self.c.len() {
                self.i += 1;
            }
            return self.c[st..self.i].iter().collect();
        }
        let ch = self.c[self.i];
        self.i += 1;
        ch.to_string()
    }
}

fn word(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "cdot" | "times" | "ast" => "times",
        "div" => "divided by",
        "pm" => "plus or minus",
        "mp" => "minus or plus",
        "leq" | "le" => "less than or equal to",
        "geq" | "ge" => "greater than or equal to",
        "neq" | "ne" => "not equal to",
        "approx" => "approximately",
        "equiv" => "is equivalent to",
        "to" | "rightarrow" => "to",
        "infty" => "infinity",
        "int" => "the integral of",
        "sum" => "the sum of",
        "prod" => "the product of",
        "lim" => "the limit",
        "partial" => "partial",
        "nabla" => "nabla",
        "circ" => "degrees",
        "in" => "in",
        "ldots" | "cdots" | "dots" => "and so on",
        "angle" => "angle",
        "perp" => "is perpendicular to",
        "parallel" => "is parallel to",
        "Rightarrow" | "implies" => "implies",
        "vec" | "hat" | "bar" | "overline" => "",
        "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "displaystyle" | "quad" | "qquad" => "",
        _ => return None,
    })
}

fn speak_math(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut p = P { c: &c, i: 0 };
    let mut out = String::new();
    let push = |out: &mut String, w: &str| {
        out.push(' ');
        out.push_str(w);
        out.push(' ');
    };
    while p.i < c.len() {
        let ch = c[p.i];
        p.i += 1;
        match ch {
            '\\' => {
                let st = p.i;
                while p.i < c.len() && c[p.i].is_ascii_alphabetic() {
                    p.i += 1;
                }
                if p.i == st {
                    // a symbol command: \\ \, \; \{ \% ...
                    if p.i < c.len() {
                        let s = c[p.i];
                        p.i += 1;
                        match s {
                            '%' => push(&mut out, "percent"),
                            '$' => push(&mut out, "dollars"),
                            _ => out.push(' '),
                        }
                    }
                    continue;
                }
                let cmd: String = c[st..p.i].iter().collect();
                match cmd.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let (a, b) = (p.arg(), p.arg());
                        push(&mut out, &format!("{} over {}", speak_math(&a), speak_math(&b)));
                    }
                    "sqrt" => {
                        if c.get(p.i) == Some(&'[') {
                            while p.i < c.len() && c[p.i] != ']' {
                                p.i += 1;
                            }
                            p.i += 1;
                        }
                        let a = p.arg();
                        push(&mut out, &format!("square root of {}", speak_math(&a)));
                    }
                    "text" | "mathrm" | "mathbf" | "mathit" | "mathbb" | "mathcal" | "operatorname" | "textbf" | "textit" | "boldsymbol" => {
                        let a = p.arg();
                        push(&mut out, &speak_math(&a));
                    }
                    "id" => {
                        let _name = p.arg();
                        let a = p.arg();
                        push(&mut out, &speak_math(&a));
                    }
                    "color" => {
                        let _ = p.arg();
                    }
                    other => match word(other) {
                        Some(w) => push(&mut out, w),
                        None => push(&mut out, other),
                    },
                }
            }
            '^' => {
                let a = speak_math(&p.arg());
                let a = a.trim();
                match a {
                    "2" => push(&mut out, "squared"),
                    "3" => push(&mut out, "cubed"),
                    "degrees" => push(&mut out, "degrees"),
                    "" => {}
                    _ => push(&mut out, &format!("to the {a}")),
                }
            }
            '_' => {
                let a = speak_math(&p.arg());
                push(&mut out, &format!("sub {}", a.trim()));
            }
            '=' => push(&mut out, "equals"),
            '+' => push(&mut out, "plus"),
            '-' | '\u{2212}' => push(&mut out, "minus"),
            '*' => push(&mut out, "times"),
            '/' => push(&mut out, "over"),
            '<' => push(&mut out, "less than"),
            '>' => push(&mut out, "greater than"),
            '!' => push(&mut out, "factorial"),
            '\'' => push(&mut out, "prime"),
            '{' | '}' | '(' | ')' | '[' | ']' | '&' | '~' | '|' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A caption (or narration override) as words to speak: text outside `$...$` is kept, math is turned into words.
pub fn tex_to_speech(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut math = String::new();
    let mut in_math = false;
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' if c.get(i + 1) == Some(&'$') && !in_math => {
                out.push('$');
                i += 2;
                continue;
            }
            '$' => {
                if in_math {
                    out.push(' ');
                    out.push_str(&speak_math(&math));
                    out.push(' ');
                    math.clear();
                }
                in_math = !in_math;
            }
            ch if in_math => math.push(ch),
            ch => out.push(ch),
        }
        i += 1;
    }
    if in_math {
        out.push(' ');
        out.push_str(&speak_math(&math));
    }
    let s = out.split_whitespace().collect::<Vec<_>>().join(" ");
    s.replace(" ,", ",").replace(" .", ".").replace(" ;", ";").replace(" :", ":").replace(" ?", "?")
}
