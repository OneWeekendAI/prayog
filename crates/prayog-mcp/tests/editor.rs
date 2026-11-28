//! `prayog-mcp editor`: starts a local server that serves the web app and exports a video without an MCP client.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Editor {
    child: Child,
    port: u16,
}
impl Editor {
    fn start(dist: &str) -> Editor {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prayog-mcp"))
            .args(["editor", "--no-open"])
            .env("PRAYOG_WEB_DIST", dist)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let port = line.trim().rsplit(':').next().unwrap().trim_end_matches('/').parse().unwrap_or_else(|_| panic!("no url in `{line}`"));
        Editor { child, port }
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn http(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    write!(s, "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
    s.write_all(body).unwrap();
    let mut raw = vec![];
    s.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let code = head.split(' ').nth(1).unwrap().parse().unwrap();
    let chunked = head.to_lowercase().contains("transfer-encoding: chunked");
    let body = raw[split + 4..].to_vec();
    (code, if chunked { dechunk(&body) } else { body })
}

fn dechunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    loop {
        let nl = b.windows(2).position(|w| w == b"\r\n").unwrap();
        let n = usize::from_str_radix(std::str::from_utf8(&b[..nl]).unwrap().trim(), 16).unwrap();
        if n == 0 {
            return out;
        }
        out.extend_from_slice(&b[nl + 2..nl + 2 + n]);
        b = &b[nl + 2 + n + 2..];
    }
}

fn demo() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/scenes/derivative-of-sin.json")).unwrap()
}

#[test]
fn serves_the_app_and_exports_mp4() {
    let dist = std::env::temp_dir().join(format!("prayog-editor-test-{}", std::process::id()));
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(dist.join("index.html"), "<html>editor-marker</html>").unwrap();
    let ed = Editor::start(dist.to_str().unwrap());
    let (c, b) = http(ed.port, "GET", "/", b"");
    assert_eq!(c, 200);
    assert!(String::from_utf8_lossy(&b).contains("editor-marker"));
    assert_eq!(http(ed.port, "GET", "/../etc/passwd", b"").0, 404);
    let (c, b) = http(ed.port, "GET", "/api/health", b"");
    assert!(c == 200 && String::from_utf8_lossy(&b).contains("\"editor\":true"));

    let scene: serde_json::Value = serde_json::from_str(&demo()).unwrap();
    let body = serde_json::json!({"scene": scene, "args": {"width": 320, "fps": 24, "format": "mp4"}}).to_string();
    let (c, mp4) = http(ed.port, "POST", "/api/export", body.as_bytes());
    assert_eq!(c, 200, "{}", String::from_utf8_lossy(&mp4));
    assert_eq!(&mp4[4..8], b"ftyp", "not an MP4");
    if let Ok(dir) = std::env::var("PRAYOG_EDITOR_TEST_OUT") {
        std::fs::write(format!("{dir}/editor-export.mp4"), &mp4).unwrap();
    }

    let (c, b) = http(ed.port, "POST", "/api/export", br#"{"scene":{"nope":1}}"#);
    assert_eq!(c, 400, "{}", String::from_utf8_lossy(&b));
    let _ = std::fs::remove_dir_all(dist);
}

#[test]
fn missing_web_app_fails_clearly() {
    let out = Command::new(env!("CARGO_BIN_EXE_prayog-mcp")).args(["editor", "--no-open"]).env("PRAYOG_WEB_DIST", "/nonexistent-prayog-dist").output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("web app was not found"));
}
