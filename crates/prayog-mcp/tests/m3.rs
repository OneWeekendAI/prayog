//! M3 integration: live preview over HTTP while the MCP server runs over stdio.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

struct Client {
    child: Child,
    stdin: ChildStdin,
    out: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prayog-mcp"))
            .env("PRAYOG_WEB_DIST", "/nonexistent-prayog-dist")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn prayog-mcp");
        let stdin = child.stdin.take().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Client { child, stdin, out, next: 1 }
    }
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        writeln!(self.stdin, "{}", json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).unwrap();
        self.stdin.flush().unwrap();
        loop {
            let mut line = String::new();
            assert!(self.out.read_line(&mut line).unwrap() > 0, "server closed stdout before answering {method}");
            let v: Value = serde_json::from_str(line.trim()).unwrap_or_else(|e| panic!("bad JSON on stdout (stdout must be MCP only): {e}: {line}"));
            if v.get("id") == Some(&json!(id)) {
                return v;
            }
        }
    }
    /// Call a tool; returns the text of the first content block.
    fn tool(&mut self, name: &str, args: Value) -> String {
        let r = self.request("tools/call", json!({"name": name, "arguments": args}));
        assert!(r.get("error").is_none(), "{name}: {r}");
        assert!(r["result"]["isError"] != json!(true), "{name} failed: {r}");
        r["result"]["content"][0]["text"].as_str().unwrap().to_string()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
    let mut buf = String::new();
    s.read_to_string(&mut buf).unwrap();
    let status = buf.split(' ').nth(1).unwrap().parse().unwrap();
    (status, buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
}

struct Sse {
    r: BufReader<TcpStream>,
}

impl Sse {
    fn connect(port: u16) -> Sse {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET /api/events HTTP/1.1\r\nHost: localhost\r\nAccept: text/event-stream\r\n\r\n").unwrap();
        s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        Sse { r: BufReader::new(s) }
    }
    /// Next `scene` event revision within `within`.
    fn next_revision(&mut self, within: Duration) -> Option<u64> {
        let end = Instant::now() + within;
        let mut event = String::new();
        while Instant::now() < end {
            let mut line = String::new();
            match self.r.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) => {
                    let l = line.trim();
                    if let Some(e) = l.strip_prefix("event:") {
                        event = e.trim().to_string();
                    } else if let (Some(d), "scene") = (l.strip_prefix("data:"), event.as_str()) {
                        return serde_json::from_str::<Value>(d.trim()).unwrap()["revision"].as_u64();
                    }
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => panic!("sse read: {e}"),
            }
        }
        None
    }
}

#[test]
fn live_preview_pushes_every_scene_change() {
    let mut c = Client::start();
    c.request("initialize", json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"m3-test","version":"0"}}));
    writeln!(c.stdin, "{}", json!({"jsonrpc":"2.0","method":"notifications/initialized"})).unwrap();
    c.tool("toolsets_enable", json!({"names": ["output"]}));
    c.tool("scene_new", json!({"title": "First"}));

    let status: Value = serde_json::from_str(&c.tool("preview_status", json!({}))).unwrap();
    assert_eq!(status["running"], false);

    let opened: Value = serde_json::from_str(&c.tool("open_preview", json!({"open_browser": false}))).unwrap();
    let url = opened["url"].as_str().unwrap();
    assert!(url.starts_with("http://127.0.0.1:") && url.ends_with("/?live=1"), "{url}");
    let port: u16 = url["http://127.0.0.1:".len()..].split('/').next().unwrap().parse().unwrap();
    // idempotent
    let again: Value = serde_json::from_str(&c.tool("open_preview", json!({"open_browser": false}))).unwrap();
    assert_eq!(again["url"], opened["url"]);

    let (code, body) = http_get(port, "/api/scene");
    assert_eq!(code, 200);
    let scene: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(scene["title"], "First");

    // the web app is not built (dist overridden to a missing dir): a helpful page, not a crash
    let (code, body) = http_get(port, "/");
    assert_eq!(code, 503);
    assert!(body.contains("npm run build"));
    assert_eq!(http_get(port, "/../Cargo.toml").0, 404);

    let mut sse = Sse::connect(port);
    let r0 = sse.next_revision(Duration::from_secs(3)).expect("scene event on connect");
    let status: Value = serde_json::from_str(&c.tool("preview_status", json!({}))).unwrap();
    assert_eq!(status["running"], true);
    assert_eq!(status["clients"], 1);
    assert_eq!(status["revision"], r0);

    c.tool("scene_new", json!({"title": "Second"}));
    let r1 = sse.next_revision(Duration::from_secs(3)).expect("scene event after a mutating tool");
    assert!(r1 > r0, "{r1} > {r0}");
    assert_eq!(serde_json::from_str::<Value>(&http_get(port, "/api/scene").1).unwrap()["title"], "Second");

    c.tool("undo", json!({}));
    let r2 = sse.next_revision(Duration::from_secs(3)).expect("scene event after undo");
    assert!(r2 > r1, "{r2} > {r1}");
    assert_eq!(serde_json::from_str::<Value>(&http_get(port, "/api/scene").1).unwrap()["title"], "First");

    drop(sse);
}
