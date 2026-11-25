//! What every tool returns, and the error type.
use serde::Serialize;
use serde_json::Value;

/// `{ created, changed, summary, warnings }` plus an optional `data` payload for read-only tools.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Outcome {
    pub created: Vec<String>,
    pub changed: Vec<String>,
    pub summary: String,
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub data: Value,
}

impl Outcome {
    pub fn new(summary: impl Into<String>) -> Self {
        Outcome { summary: summary.into(), ..Default::default() }
    }
    pub fn created(mut self, ids: Vec<String>) -> Self {
        self.created = ids;
        self
    }
    pub fn changed(mut self, ids: Vec<String>) -> Self {
        self.changed = ids;
        self
    }
    pub fn warnings(mut self, w: Vec<String>) -> Self {
        self.warnings = w;
        self
    }
    pub fn data(mut self, d: Value) -> Self {
        self.data = d;
        self
    }
}

/// A plain-language failure, written for the assistant that called the tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolError(pub String);

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ToolError {}
impl From<String> for ToolError {
    fn from(s: String) -> Self {
        ToolError(s)
    }
}
impl From<&str> for ToolError {
    fn from(s: &str) -> Self {
        ToolError(s.to_string())
    }
}

pub type Result<T> = std::result::Result<T, ToolError>;
