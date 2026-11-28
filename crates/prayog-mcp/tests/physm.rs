//! Physics phase 2 over stdio: the make_physics_lesson prompt and the physics style-guide resource.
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
fn physics_prompt_and_style_guide_over_stdio() {
    let mut c = Client::start();
    c.ok("initialize", json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"phys-test","version":"0"}}));
    c.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let list = c.ok("prompts/list", json!({}));
    let p = list["prompts"].as_array().unwrap().iter().find(|p| p["name"] == "make_physics_lesson").expect("make_physics_lesson listed").clone();
    let names: Vec<&str> = p["arguments"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["topic", "length", "audience"]);
    assert!(list["prompts"].as_array().unwrap().iter().any(|p| p["name"] == "make_lesson"), "make_lesson still listed");
    let got = c.ok("prompts/get", json!({"name":"make_physics_lesson","arguments":{"topic":"inclined plane","length":"50","audience":"A-level"}}));
    let text = got["messages"][0]["content"]["text"].as_str().unwrap();
    for needle in ["inclined plane", "50-second", "A-level", "recipe_inclined_plane", "phys_world", "cas", "lint_scene", "render_contact_sheet", "export_video", "prayog://physics-style-guide", "missing_units"] {
        assert!(text.contains(needle), "prompt lacks {needle}");
    }
    assert!(c.request("prompts/get", json!({"name":"make_physics_lesson","arguments":{}})).get("error").is_some(), "missing topic must error");
    let uris: Vec<String> = c.ok("resources/list", json!({}))["resources"].as_array().unwrap().iter().map(|r| r["uri"].as_str().unwrap().to_string()).collect();
    assert!(uris.iter().any(|u| u == "prayog://physics-style-guide"));
    let r = c.ok("resources/read", json!({"uri":"prayog://physics-style-guide"}));
    let body = r["contents"][0]["text"].as_str().unwrap();
    assert_eq!(r["contents"][0]["mimeType"], "text/markdown");
    for needle in ["Units", "Vector colours", "#58c4dd", "#ff8a65", "recipe_newton_second_law"] {
        assert!(body.contains(needle), "style guide lacks {needle}");
    }
}
