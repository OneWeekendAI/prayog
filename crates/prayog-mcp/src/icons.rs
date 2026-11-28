//! Icon host for the MCP server: local `.svg` files, the on-disk cache (`<PRAYOG_ROOT>/.cache/icons`) and the one
//! blocking HTTP GET an Iconify name needs (10 s timeout).
use prayog_tools::icons::IconHost;
use prayog_tools::outcome::{Result, ToolError};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const MAX_BYTES: u64 = 2_000_000;

pub struct FsIconHost {
    root: PathBuf,
}

impl FsIconHost {
    pub fn new(root: PathBuf) -> Self {
        FsIconHost { root }
    }
    fn cache_dir(&self) -> PathBuf {
        self.root.join(".cache/icons")
    }
    /// Cache path for `prefix/name.svg`; nothing but plain components, so a key cannot leave the cache directory.
    fn cache_path(&self, key: &str) -> Option<PathBuf> {
        let p = Path::new(key);
        let plain = p.components().all(|c| matches!(c, Component::Normal(_))) && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'));
        plain.then(|| self.cache_dir().join(p))
    }
}

impl IconHost for FsIconHost {
    fn read_file(&self, path: &str) -> Result<String> {
        let p = Path::new(path);
        let full = if p.is_absolute() {
            p.to_path_buf()
        } else {
            if p.components().any(|c| matches!(c, Component::ParentDir)) {
                return Err(ToolError(format!("`{path}` goes outside the workspace; use an absolute path or one under PRAYOG_ROOT ({})", self.root.display())));
            }
            self.root.join(p)
        };
        let meta = std::fs::metadata(&full).map_err(|e| ToolError(format!("cannot read {}: {e}", full.display())))?;
        if meta.len() > MAX_BYTES {
            return Err(ToolError(format!("{} is {} bytes; icons over {MAX_BYTES} bytes are refused", full.display(), meta.len())));
        }
        std::fs::read_to_string(&full).map_err(|e| ToolError(format!("cannot read {}: {e}", full.display())))
    }

    fn cache_get(&self, key: &str) -> Option<String> {
        std::fs::read_to_string(self.cache_path(key)?).ok()
    }

    fn cache_put(&mut self, key: &str, text: &str) -> Result<()> {
        let p = self.cache_path(key).ok_or_else(|| ToolError(format!("bad cache key `{key}`")))?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| ToolError(format!("cannot create {}: {e}", d.display())))?;
        }
        std::fs::write(&p, text).map_err(|e| ToolError(format!("cannot write {}: {e}", p.display())))
    }

    fn http_get(&self, url: &str) -> Result<String> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).user_agent("prayog-mcp").build();
        match agent.get(url).call() {
            Ok(r) => {
                let mut body = String::new();
                r.into_reader().take(MAX_BYTES).read_to_string(&mut body).map_err(|e| ToolError(format!("reading the answer failed: {e}")))?;
                Ok(body)
            }
            Err(ureq::Error::Status(code, _)) => Err(ToolError(format!("HTTP {code}"))),
            Err(e) => Err(ToolError(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prayog_tools::{call, Session};
    use serde_json::json;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("prayog-icons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn cache_keys_cannot_escape_and_files_round_trip() {
        let root = tmp("cache");
        let mut h = FsIconHost::new(root.clone());
        h.cache_put("lucide/heart.svg", "<svg/>").unwrap();
        assert_eq!(h.cache_get("lucide/heart.svg").as_deref(), Some("<svg/>"));
        assert!(root.join(".cache/icons/lucide/heart.svg").is_file());
        assert!(h.cache_put("../evil.svg", "x").is_err());
        assert!(h.cache_put("/abs.svg", "x").is_err());
        assert!(h.cache_get("a/../../b").is_none());
        std::fs::write(root.join("mine.svg"), "<svg/>").unwrap();
        assert_eq!(h.read_file("mine.svg").unwrap(), "<svg/>");
        assert_eq!(h.read_file(root.join("mine.svg").to_str().unwrap()).unwrap(), "<svg/>");
        assert!(h.read_file("../mine.svg").unwrap_err().0.contains("outside the workspace"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unreachable_server_is_an_error_not_a_hang() {
        // port 1 refuses at once: no waiting for the 10 s timeout
        let e = FsIconHost::new(tmp("offline")).http_get("http://127.0.0.1:1/x").unwrap_err();
        assert!(!e.0.is_empty());
    }

    /// Real network: `cargo test -p prayog-mcp -- --ignored live_iconify`.
    #[test]
    #[ignore]
    fn live_iconify_fetch_search_and_cache() {
        let root = tmp("live");
        let mut s = Session::default();
        s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        s.icons = Box::new(FsIconHost::new(root.clone()));
        call(&mut s, "scene_new", json!({"title": "T"})).unwrap();
        let o = call(&mut s, "icon_search", json!({"query": "rocket", "limit": 5})).unwrap();
        assert!(!o.data["icons"].as_array().unwrap().is_empty(), "{o:?}");
        let o = call(&mut s, "icon_add", json!({"name": "lucide:heart", "id": "h"})).unwrap();
        assert!(o.summary.contains("lucide:heart"), "{}", o.summary);
        assert!(root.join(".cache/icons/lucide/heart.svg").is_file());
        assert_eq!(s.scene()["objects"][0]["licence"], "ISC");
        let e = call(&mut s, "icon_add", json!({"name": "lucide:hart"})).unwrap_err();
        assert!(e.0.contains("lucide:heart"), "{}", e.0);
        let _ = std::fs::remove_dir_all(root);
    }
}
