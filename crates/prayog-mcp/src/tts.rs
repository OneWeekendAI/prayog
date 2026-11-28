//! Text to speech behind one trait. Local backends (`say`, `espeak-ng`) run a program; cloud backends run only when their
//! API key is set in the environment (the narration text is sent to that service, nothing is sent otherwise); `tone` makes
//! silent PCM whose length follows the text, for tests. All backends return mono 16-bit PCM at `RATE`.
use prayog_tools::tools::narration::NBeat;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Sample rate of everything this module returns and writes.
pub const RATE: u32 = 22050;

/// Speaking speed of the `tone` test backend, characters per second (the lint's reading speed).
pub const TONE_CHARS_PER_SEC: f64 = 15.0;

#[derive(Debug, Clone, Default)]
pub struct Opts {
    pub voice: Option<String>,
    pub wpm: Option<u32>,
}

pub trait Tts {
    fn name(&self) -> &'static str;
    /// Mono 16-bit samples at `RATE` for `text`.
    fn synth(&self, text: &str, o: &Opts) -> Result<Vec<i16>, String>;
}

/// First `name` found on `path_var` (default: the process PATH).
pub fn which(name: &str, path_var: Option<&OsStr>) -> Option<PathBuf> {
    let var: OsString = path_var.map(OsStr::to_os_string).or_else(|| std::env::var_os("PATH"))?;
    std::env::split_paths(&var).map(|d| d.join(name)).find(|p| p.is_file())
}

pub const INSTALL_HINT: &str = "no speech engine found: on macOS `say` is built in; on Linux install espeak-ng (apt install espeak-ng); or set OPENAI_API_KEY / ELEVENLABS_API_KEY and pass backend openai / elevenlabs (this sends the narration text to that service)";

/// Resolve a backend by name. `auto` is `say`, then `espeak-ng`; cloud backends are never chosen by `auto`.
pub fn backend(name: &str, path_var: Option<&OsStr>) -> Result<Box<dyn Tts>, String> {
    let pv = || path_var.map(OsStr::to_os_string);
    match name.to_ascii_lowercase().as_str() {
        "auto" => {
            if which("say", path_var).is_some() {
                Ok(Box::new(Say { path_var: pv() }))
            } else if which("espeak-ng", path_var).is_some() {
                Ok(Box::new(Espeak { path_var: pv() }))
            } else {
                Err(INSTALL_HINT.to_string())
            }
        }
        "say" if which("say", path_var).is_some() => Ok(Box::new(Say { path_var: pv() })),
        "say" => Err("`say` is not on PATH (it ships with macOS); use espeak-ng elsewhere".into()),
        "espeak-ng" | "espeak" if which("espeak-ng", path_var).is_some() => Ok(Box::new(Espeak { path_var: pv() })),
        "espeak-ng" | "espeak" => Err("`espeak-ng` is not on PATH: install it (apt install espeak-ng, brew install espeak-ng)".into()),
        "tone" | "silent" => Ok(Box::new(Tone)),
        "openai" => Ok(Box::new(Cloud::new(CloudKind::OpenAi)?)),
        "elevenlabs" => Ok(Box::new(Cloud::new(CloudKind::ElevenLabs)?)),
        other => Err(format!("unknown backend `{other}` (auto, say, espeak-ng, elevenlabs, openai, tone)")),
    }
}

/// Test backend: silence of `chars / 15` seconds (at least 0.2 s for any text).
pub struct Tone;
impl Tts for Tone {
    fn name(&self) -> &'static str {
        "tone"
    }
    fn synth(&self, text: &str, _: &Opts) -> Result<Vec<i16>, String> {
        let n = text.chars().count();
        if n == 0 {
            return Ok(vec![]);
        }
        Ok(vec![0; ((n as f64 / TONE_CHARS_PER_SEC).max(0.2) * RATE as f64).round() as usize])
    }
}

fn tmp_file(ext: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("prayog-tts-{}-{}.{ext}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

fn run_with_stdin(mut cmd: Command, input: &str) -> Result<std::process::Output, String> {
    let name = cmd.get_program().to_string_lossy().to_string();
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("cannot run {name}: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let text = input.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(text.as_bytes());
    });
    let out = child.wait_with_output().map_err(|e| format!("{name} failed: {e}"))?;
    let _ = writer.join();
    if !out.status.success() {
        return Err(format!("{name} exited with {}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out)
}

/// Decode WAV bytes to mono 16-bit at `RATE`.
pub fn wav_to_pcm(bytes: &[u8]) -> Result<Vec<i16>, String> {
    let mut r = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(|e| format!("bad WAV from the speech engine: {e}"))?;
    let spec = r.spec();
    let raw: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 16) => r.samples::<i16>().map(|s| s.map(|v| v as f32)).collect::<Result<_, _>>(),
        (hound::SampleFormat::Int, 8) => r.samples::<i8>().map(|s| s.map(|v| v as f32 * 256.0)).collect::<Result<_, _>>(),
        (hound::SampleFormat::Int, b) if b <= 32 => {
            let shift = b as u32 - 16;
            r.samples::<i32>().map(|s| s.map(|v| (v >> shift) as f32)).collect::<Result<_, _>>()
        }
        (hound::SampleFormat::Float, 32) => r.samples::<f32>().map(|s| s.map(|v| v * 32767.0)).collect::<Result<_, _>>(),
        (f, b) => return Err(format!("unsupported WAV format {f:?} {b}-bit")),
    }
    .map_err(|e| format!("bad WAV data: {e}"))?;
    Ok(resample(&mono(&raw, spec.channels as usize), spec.sample_rate))
}

fn mono(raw: &[f32], ch: usize) -> Vec<f32> {
    if ch <= 1 {
        return raw.to_vec();
    }
    raw.chunks(ch).map(|f| f.iter().sum::<f32>() / f.len() as f32).collect()
}

/// Linear resampling to `RATE` (speech engines already speak near it, so this stays simple).
fn resample(x: &[f32], from: u32) -> Vec<i16> {
    let q = |v: f32| v.round().clamp(-32768.0, 32767.0) as i16;
    if from == RATE || from == 0 || x.is_empty() {
        return x.iter().map(|&v| q(v)).collect();
    }
    let n = (x.len() as f64 * RATE as f64 / from as f64).round() as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * from as f64 / RATE as f64;
            let (a, f) = (p.floor() as usize, (p - p.floor()) as f32);
            let (u, v) = (x[a.min(x.len() - 1)], x[(a + 1).min(x.len() - 1)]);
            q(u + (v - u) * f)
        })
        .collect()
}

fn pcm_le_bytes(b: &[u8]) -> Vec<i16> {
    b.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect()
}

struct Say {
    path_var: Option<OsString>,
}
impl Tts for Say {
    fn name(&self) -> &'static str {
        "say"
    }
    fn synth(&self, text: &str, o: &Opts) -> Result<Vec<i16>, String> {
        let exe = which("say", self.path_var.as_deref()).ok_or("`say` is not on PATH")?;
        let out = tmp_file("wav");
        let mut c = Command::new(exe);
        c.arg("-o").arg(&out).arg(format!("--data-format=LEI16@{RATE}"));
        if let Some(v) = &o.voice {
            c.arg("-v").arg(v);
        }
        if let Some(w) = o.wpm {
            c.arg("-r").arg(w.to_string());
        }
        c.args(["-f", "-"]);
        let r = run_with_stdin(c, text);
        let bytes = std::fs::read(&out);
        let _ = std::fs::remove_file(&out);
        r?;
        wav_to_pcm(&bytes.map_err(|e| format!("say wrote no audio: {e}"))?)
    }
}

struct Espeak {
    path_var: Option<OsString>,
}
impl Tts for Espeak {
    fn name(&self) -> &'static str {
        "espeak-ng"
    }
    fn synth(&self, text: &str, o: &Opts) -> Result<Vec<i16>, String> {
        let exe = which("espeak-ng", self.path_var.as_deref()).ok_or("`espeak-ng` is not on PATH")?;
        let mut c = Command::new(exe);
        c.arg("--stdout");
        if let Some(v) = &o.voice {
            c.arg("-v").arg(v);
        }
        if let Some(w) = o.wpm {
            c.arg("-s").arg(w.to_string());
        }
        c.arg("--stdin");
        let out = run_with_stdin(c, text)?;
        wav_to_pcm(&out.stdout)
    }
}

#[derive(Clone, Copy)]
enum CloudKind {
    OpenAi,
    ElevenLabs,
}

/// OpenAI / ElevenLabs over `curl`, only when the key variable is set. The key goes to curl through its config on stdin
/// (never on the command line), and the request body through a temp file.
struct Cloud {
    kind: CloudKind,
    key: String,
}
impl Cloud {
    fn new(kind: CloudKind) -> Result<Cloud, String> {
        let (var, name) = match kind {
            CloudKind::OpenAi => ("OPENAI_API_KEY", "openai"),
            CloudKind::ElevenLabs => ("ELEVENLABS_API_KEY", "elevenlabs"),
        };
        match std::env::var(var) {
            Ok(k) if !k.trim().is_empty() => Ok(Cloud { kind, key: k.trim().to_string() }),
            _ => Err(format!("the {name} backend needs {var} to be set; it sends the narration text to that service, so nothing is sent without it")),
        }
    }
}
impl Tts for Cloud {
    fn name(&self) -> &'static str {
        match self.kind {
            CloudKind::OpenAi => "openai",
            CloudKind::ElevenLabs => "elevenlabs",
        }
    }
    fn synth(&self, text: &str, o: &Opts) -> Result<Vec<i16>, String> {
        let body = tmp_file("json");
        let (url, header, payload) = match self.kind {
            CloudKind::OpenAi => ("https://api.openai.com/v1/audio/speech".to_string(), format!("Authorization: Bearer {}", self.key), serde_json::json!({"model": "gpt-4o-mini-tts", "input": text, "voice": o.voice.clone().unwrap_or_else(|| "alloy".into()), "response_format": "wav"})),
            CloudKind::ElevenLabs => (
                format!("https://api.elevenlabs.io/v1/text-to-speech/{}?output_format=pcm_{RATE}", o.voice.clone().unwrap_or_else(|| "21m00Tcm4TlvDq8ikWAM".into())),
                format!("xi-api-key: {}", self.key),
                serde_json::json!({"text": text, "model_id": "eleven_multilingual_v2"}),
            ),
        };
        std::fs::write(&body, payload.to_string()).map_err(|e| format!("cannot write temp file: {e}"))?;
        let mut c = Command::new("curl");
        c.args(["--silent", "--show-error", "--fail-with-body", "--config", "-"]);
        let cfg = format!("url = \"{url}\"\nheader = \"{header}\"\nheader = \"Content-Type: application/json\"\ndata-binary = \"@{}\"\n", body.display());
        let r = run_with_stdin(c, &cfg);
        let _ = std::fs::remove_file(&body);
        let out = r?;
        match self.kind {
            CloudKind::OpenAi => wav_to_pcm(&out.stdout),
            CloudKind::ElevenLabs => Ok(pcm_le_bytes(&out.stdout)),
        }
    }
}

/// Lay each beat's audio at its caption start (never overlapping the previous beat's audio) in a track of `total` seconds.
pub fn assemble(beats: &[(NBeat, Vec<i16>)], total: f64) -> Vec<i16> {
    let mut len = (total * RATE as f64).ceil() as usize;
    let mut track = vec![0i16; len];
    let mut cursor = 0usize;
    for (b, pcm) in beats {
        let at = ((b.start * RATE as f64).round() as usize).max(cursor);
        let end = at + pcm.len();
        if end > len {
            len = end;
            track.resize(len, 0);
        }
        track[at..end].copy_from_slice(pcm);
        cursor = end;
    }
    track
}

pub fn write_wav(path: &Path, pcm: &[i16]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    for &s in pcm {
        w.write_sample(s).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

/// Sample count of a WAV written by `write_wav`.
pub fn wav_samples(path: &Path) -> Result<u32, String> {
    hound::WavReader::open(path).map(|r| r.duration()).map_err(|e| format!("cannot read {}: {e}", path.display()))
}
