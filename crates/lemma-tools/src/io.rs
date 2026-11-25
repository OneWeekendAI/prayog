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
