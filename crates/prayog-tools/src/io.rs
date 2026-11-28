//! Scene storage behind a small trait, so native, wasm and tests can each plug their own.
use crate::outcome::{Result, ToolError};
use std::collections::BTreeMap;

pub trait SceneIo: Send {
    /// JSON text of the named scene.
    fn read(&self, name: &str) -> Result<String>;
    /// Store the JSON text; returns where it went (a path or a label).
    fn write(&mut self, name: &str, json: &str) -> Result<String>;
    /// Names of stored scenes, sorted.
    fn list(&self) -> Result<Vec<String>>;
    /// JSON text of a repo-relative `.json` path (see [`check_rel_path`]).
    fn read_path(&self, _path: &str) -> Result<String> {
        Err("file paths are not available here".into())
    }
    /// Write to a repo-relative `.json` path, creating parent dirs; returns the absolute path written.
    fn write_path(&mut self, _path: &str, _json: &str) -> Result<String> {
        Err("file paths are not available here".into())
    }
}

/// A repo-relative path: non-empty, ends `.json`, not absolute, no `..` or `.` parts.
pub fn check_rel_path(p: &str) -> Result<&str> {
    let bad = |why: &str| Err(ToolError(format!("invalid path `{p}`: {why} (use a repo-relative path like projects/my-lesson/scene.json)")));
    if p.is_empty() || p.starts_with('/') || p.starts_with('\\') || p.contains(':') || p.contains('\0') {
        return bad("must be relative");
    }
    if p.split(['/', '\\']).any(|c| c.is_empty() || c == ".." || c == ".") {
        return bad("no `..`, `.` or empty parts");
    }
    if !p.ends_with(".json") {
        return bad("must end in .json");
    }
    Ok(p)
}

/// Disk storage rooted at a repo directory: named scenes in `<root>/web/src/scenes`, paths under `<root>`.
pub struct DirIo(pub std::path::PathBuf);
impl DirIo {
    fn named(&self, n: &str) -> Result<std::path::PathBuf> {
        Ok(self.0.join("web/src/scenes").join(format!("{}.json", safe_name(n)?)))
    }
}
fn write_file(path: &std::path::Path, json: &str) -> Result<String> {
    let fail = |e: std::io::Error| ToolError(format!("cannot write {}: {e}", path.display()));
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(fail)?;
    }
    std::fs::write(path, json).map_err(fail)?;
    Ok(path.display().to_string())
}
impl SceneIo for DirIo {
    fn read(&self, name: &str) -> Result<String> {
        let p = self.named(name)?;
        std::fs::read_to_string(&p).map_err(|e| ToolError(format!("cannot read scene `{name}`: {e}")))
    }
    fn write(&mut self, name: &str, json: &str) -> Result<String> {
        write_file(&self.named(name)?, json)
    }
    fn list(&self) -> Result<Vec<String>> {
        let mut v: Vec<String> = std::fs::read_dir(self.0.join("web/src/scenes"))
            .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()).filter(|_| e.path().extension().is_some_and(|x| x == "json"))).collect())
            .unwrap_or_default();
        v.sort();
        Ok(v)
    }
    fn read_path(&self, path: &str) -> Result<String> {
        let p = self.0.join(check_rel_path(path)?);
        std::fs::read_to_string(&p).map_err(|e| ToolError(format!("cannot read {}: {e}", p.display())))
    }
    fn write_path(&mut self, path: &str, json: &str) -> Result<String> {
        write_file(&self.0.join(check_rel_path(path)?), json)
    }
}

/// Letters, digits, `-` and `_` only.
pub fn safe_name(n: &str) -> Result<&str> {
    if !n.is_empty() && n.len() <= 80 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(n)
    } else {
        Err(ToolError(format!("invalid scene name `{n}` (use letters, digits, - and _)")))
    }
}

/// No storage: every call fails politely. The default for wasm until the host supplies one.
pub struct NullIo;
impl SceneIo for NullIo {
    fn read(&self, _: &str) -> Result<String> {
        Err("scene storage is not available here".into())
    }
    fn write(&mut self, _: &str, _: &str) -> Result<String> {
        Err("scene storage is not available here".into())
    }
    fn list(&self) -> Result<Vec<String>> {
        Ok(vec![])
    }
}

/// In-memory storage, for tests and browsers.
#[derive(Default)]
pub struct MemIo(pub BTreeMap<String, String>);
impl SceneIo for MemIo {
    fn read(&self, name: &str) -> Result<String> {
        self.0.get(name).cloned().ok_or_else(|| ToolError(format!("no saved scene named `{name}`")))
    }
    fn write(&mut self, name: &str, json: &str) -> Result<String> {
        self.0.insert(name.to_string(), json.to_string());
        Ok(format!("memory:{name}"))
    }
    fn list(&self) -> Result<Vec<String>> {
        Ok(self.0.keys().cloned().collect())
    }
}
