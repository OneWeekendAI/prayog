//! M2 integration: spawn the real binary over stdio and exercise prompts + resources.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    stdin: ChildStdin,
    out: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prayog-mcp")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("spawn prayog-mcp");
        let stdin = child.stdin.take().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Client { child, stdin, out, next: 1 }
    }

    fn send(&mut self, v: Value) {
        writeln!(self.stdin, "{v}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// Send a request and return the full response message (skips notifications).
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        loop {
            let mut line = String::new();
            assert!(self.out.read_line(&mut line).unwrap() > 0, "server closed stdout before answering {method}");
            let v: Value = serde_json::from_str(line.trim()).unwrap_or_else(|e| panic!("bad JSON from server: {e}: {line}"));
            if v.get("id") == Some(&json!(id)) {
                return v;
            }
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        let r = self.request(method, params);
        assert!(r.get("error").is_none(), "{method} failed: {r}");
        r["result"].clone()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn prompts_and_resources_over_stdio() {
    let mut c = Client::start();
    let init = c.ok("initialize", json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"m2-test","version":"0"}}));
    assert!(init["capabilities"]["prompts"].is_object(), "prompts capability missing: {init}");
    assert!(init["capabilities"]["resources"].is_object(), "resources capability missing: {init}");
    assert!(init["capabilities"]["tools"].is_object());
    c.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));

    // prompts
    let list = c.ok("prompts/list", json!({}));
    let prompts = list["prompts"].as_array().unwrap();
    let p = prompts.iter().find(|p| p["name"] == "make_lesson").expect("make_lesson listed");
    let args = p["arguments"].as_array().unwrap();
    assert!(args.iter().any(|a| a["name"] == "topic" && a["required"] == true));
    let got = c.ok("prompts/get", json!({"name":"make_lesson","arguments":{"topic":"chain rule"}}));
    let text = got["messages"][0]["content"]["text"].as_str().expect("text message");
    assert_eq!(got["messages"][0]["role"], "user");
    for needle in ["chain rule", "30-second", "high school", "lesson_storyboard", "cas", "lint_scene", "lesson_autofix", "lesson_retime", "render_contact_sheet", "scene_save", "export_video", "export_vtt", "recap: false", "after:<beat id>+0.5", "open_preview"] {
        assert!(text.contains(needle), "prompt lacks {needle}");
    }
    assert!(c.request("prompts/get", json!({"name":"make_lesson","arguments":{}})).get("error").is_some(), "missing topic must error");

    // resources
    let list = c.ok("resources/list", json!({}));
    let uris: Vec<String> = list["resources"].as_array().unwrap().iter().map(|r| r["uri"].as_str().unwrap().to_string()).collect();
    for want in ["prayog://schema", "prayog://catalog", "prayog://style-guide"] {
        assert!(uris.iter().any(|u| u == want), "{want} not listed");
    }
    let samples: Vec<&String> = uris.iter().filter(|u| u.starts_with("prayog://samples/")).collect();
    let on_disk = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/scenes")).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "json")).count();
    assert_eq!(samples.len(), on_disk, "one sample resource per web/src/scenes/*.json");
    for u in &uris {
        let r = c.ok("resources/read", json!({"uri": u}));
        let item = &r["contents"][0];
        assert_eq!(item["uri"], json!(u));
        let body = item["text"].as_str().unwrap_or_else(|| panic!("{u}: no text"));
        assert!(!body.trim().is_empty(), "{u} empty");
        let mime = item["mimeType"].as_str().unwrap();
        assert!(mime == "text/markdown" || mime == "application/json", "{u}: mime {mime}");
        if u.starts_with("prayog://samples/") {
            assert_eq!(mime, "application/json");
            let scene = prayog_core::Scene::from_json(body).unwrap_or_else(|e| panic!("{u}: {e}"));
            assert!(scene.validate().is_empty(), "{u} fails validation");
        }
    }

    // unknown URI
    let bad = c.request("resources/read", json!({"uri":"prayog://does-not-exist"}));
    assert!(bad.get("error").is_some(), "unknown URI must be an MCP error: {bad}");
    assert!(bad.get("result").is_none());
}
