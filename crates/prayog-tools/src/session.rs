//! The session: the current scene, palette, history and enabled toolsets.
use crate::io::{NullIo, SceneIo};
use crate::outcome::{Result, ToolError};
use crate::scene::{action_span, arr, find_object, fresh_id};
use crate::types::{default_palette, Palette};
use prayog_core::ir::Scene;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const MAX_HISTORY: usize = 200;

/// Everything undo restores.
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub scene: Value,
    pub palette: Palette,
    /// Duration follows the timeline until `scene_settings` fixes it.
    pub auto_duration: bool,
    /// Seconds held after the last action when the duration is automatic (`scene_settings` `tail`).
    pub tail: f64,
}

pub fn viewport_for(aspect: &str) -> Result<(f64, f64)> {
    Ok(match aspect {
        "16:9" => (1280.0, 720.0),
        "9:16" => (720.0, 1280.0),
        "1:1" => (720.0, 720.0),
        "4:3" => (960.0, 720.0),
        o => return Err(ToolError(format!("unknown aspect `{o}` (16:9, 9:16, 1:1 or 4:3)"))),
    })
}

pub fn new_scene_value(title: &str, vp: (f64, f64), background: &str, duration: f64) -> Value {
    json!({
        "version": "0.1",
        "title": title,
        "duration": duration,
        "background": background,
        "viewport": {"w": vp.0, "h": vp.1},
        "trackers": {},
        "objects": [],
        "timeline": []
    })
}

impl Doc {
    pub fn empty() -> Doc {
        Doc { scene: new_scene_value("Untitled", (1280.0, 720.0), "#0f1117", 2.0), palette: default_palette(), auto_duration: true, tail: DEFAULT_TAIL }
    }
    pub fn objects_mut(&mut self) -> &mut Vec<Value> {
        ensure_array(&mut self.scene, "objects")
    }
    pub fn timeline_mut(&mut self) -> &mut Vec<Value> {
        ensure_array(&mut self.scene, "timeline")
    }
    pub fn trackers_mut(&mut self) -> &mut serde_json::Map<String, Value> {
        let m = self.scene.as_object_mut().expect("scene is an object");
        if !m.get("trackers").is_some_and(Value::is_object) {
            m.insert("trackers".into(), json!({}));
        }
        m.get_mut("trackers").and_then(Value::as_object_mut).expect("just inserted")
    }
    /// A readable id unique in this scene: `pt1`, `seg2` ...
    pub fn fresh_id(&self, prefix: &str) -> String {
        fresh_id(&self.scene, prefix)
    }
}

fn ensure_array<'a>(scene: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    let m = scene.as_object_mut().expect("scene is an object");
    if !m.get(key).is_some_and(Value::is_array) {
        m.insert(key.into(), json!([]));
    }
    m.get_mut(key).and_then(Value::as_array_mut).expect("just inserted")
}

/// Parse and validate. `Err` carries readable messages.
pub fn check_scene(scene: &Value) -> std::result::Result<Scene, Vec<String>> {
    let s: Scene = serde_json::from_value(scene.clone()).map_err(|e| vec![format!("invalid scene: {e}")])?;
    let errs = s.validate();
    if errs.is_empty() { Ok(s) } else { Err(errs) }
}

/// Default hold after the last action for an automatic duration.
pub const DEFAULT_TAIL: f64 = 0.25;

/// End of the last action, plus the default hold.
pub fn auto_duration(scene: &Value) -> f64 {
    auto_duration_with(scene, DEFAULT_TAIL)
}

/// End of the last action plus `tail` seconds (at least 2 s in all; rounded to 0.05 s so a small tail survives).
pub fn auto_duration_with(scene: &Value, tail: f64) -> f64 {
    let end = arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max);
    ((end + tail).max(2.0) * 20.0).round() / 20.0
}

/// One tool calling another through the registry (recorded so tests can prove a composite
/// is built from lower-tier tools).
#[derive(Debug, Clone, PartialEq)]
pub struct NestedCall {
    pub caller: String,
    pub callee: String,
    pub created: Vec<String>,
    pub changed: Vec<String>,
}

pub struct Session {
    doc: Doc,
    pushes: usize,
    /// Nested tool calls made so far (cleared by `take_trace`).
    pub trace: Vec<NestedCall>,
    undo: Vec<(Doc, String)>,
    redo: Vec<(Doc, String)>,
    pub enabled: BTreeSet<String>,
    /// Name the scene was last opened or saved under.
    pub name: Option<String>,
    pub io: Box<dyn SceneIo>,
    /// Icon files, cache and network (`icon_add`, `icon_search`); the host plugs in its own.
    pub icons: Box<dyn crate::icons::IconHost>,
    /// Tool being run (labels history entries).
    pub current_tool: String,
    /// Bumped on every change to the document (edit, replace, undo, redo, rollback). Hosts watch it to push live previews.
    revision: u64,
}

impl Default for Session {
    fn default() -> Self {
        Session::new(Box::new(NullIo))
    }
}

impl Session {
    pub fn new(io: Box<dyn SceneIo>) -> Session {
        Session {
            doc: Doc::empty(),
            pushes: 0,
            trace: vec![],
            undo: vec![],
            redo: vec![],
            enabled: ["core".to_string()].into_iter().collect(),
            name: None,
            io,
            icons: Box::new(crate::icons::NullIconHost),
            current_tool: String::new(),
            revision: 0,
        }
    }

    /// Change counter of the document; differs after every change to the scene.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }
    pub fn scene(&self) -> &Value {
        &self.doc.scene
    }
    pub fn palette(&self) -> &Palette {
        &self.doc.palette
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The scene parsed and validated.
    pub fn typed(&self) -> Result<Scene> {
        check_scene(&self.doc.scene).map_err(|e| ToolError(format!("scene is invalid:\n- {}", e.join("\n- "))))
    }

    /// Change the scene through `f`. The result must parse, and must not add validation errors;
    /// otherwise nothing changes. A successful edit is one undo step.
    pub fn edit<T>(&mut self, f: impl FnOnce(&mut Doc) -> Result<T>) -> Result<T> {
        let mut work = self.doc.clone();
        let out = f(&mut work)?;
        if work.auto_duration {
            let d = auto_duration_with(&work.scene, work.tail);
            work.scene["duration"] = json!(d);
        }
        if let Err(errs) = check_scene(&work.scene) {
            let before = check_scene(&self.doc.scene).err().unwrap_or_default();
            let new: Vec<&String> = errs.iter().filter(|e| !before.contains(e)).collect();
            if !new.is_empty() {
                let list: Vec<&str> = new.iter().map(|s| s.as_str()).collect();
                return Err(ToolError(format!("edit rejected, the scene would be invalid:\n- {}", list.join("\n- "))));
            }
        }
        self.push_undo();
        self.doc = work;
        self.revision += 1;
        Ok(out)
    }

    /// Swap the whole document (new or opened scene). One undo step.
    pub fn replace(&mut self, doc: Doc) -> Result<()> {
        check_scene(&doc.scene).map_err(|e| ToolError(format!("scene is invalid:\n- {}", e.join("\n- "))))?;
        self.push_undo();
        self.doc = doc;
        self.revision += 1;
        Ok(())
    }

    /// Run several edits as ONE undo step labelled `label`. If `f` fails, every edit it made is rolled back.
    pub fn batch<T>(&mut self, label: &str, f: impl FnOnce(&mut Session) -> Result<T>) -> Result<T> {
        let (saved_doc, saved_redo, before) = (self.doc.clone(), self.redo.clone(), self.pushes);
        match f(self) {
            Ok(v) => {
                let n = self.pushes - before;
                if n >= 1 {
                    let keep = self.undo.len().saturating_sub(n.min(self.undo.len()));
                    let first = self.undo[keep].0.clone();
                    self.undo.truncate(keep);
                    self.undo.push((first, label.to_string()));
                    // the batch is now ONE history entry: an enclosing batch must count it as one
                    self.pushes = before + 1;
                }
                Ok(v)
            }
            Err(e) => {
                let n = (self.pushes - before).min(self.undo.len());
                let keep = self.undo.len() - n;
                self.undo.truncate(keep);
                self.doc = saved_doc;
                self.revision += 1;
                self.redo = saved_redo;
                // the rolled-back edits no longer count, so an enclosing batch that also fails removes only its own
                self.pushes = before;
                Err(e)
            }
        }
    }

    pub fn take_trace(&mut self) -> Vec<NestedCall> {
        std::mem::take(&mut self.trace)
    }

    fn push_undo(&mut self) {
        self.pushes += 1;
        self.undo.push((self.doc.clone(), self.current_tool.clone()));
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Returns the label of the undone step.
    pub fn undo(&mut self) -> Result<String> {
        let (prev, label) = self.undo.pop().ok_or_else(|| ToolError("nothing to undo".into()))?;
        self.redo.push((std::mem::replace(&mut self.doc, prev), label.clone()));
        self.revision += 1;
        Ok(label)
    }

    pub fn redo(&mut self) -> Result<String> {
        let (next, label) = self.redo.pop().ok_or_else(|| ToolError("nothing to redo".into()))?;
        self.undo.push((std::mem::replace(&mut self.doc, next), label.clone()));
        self.revision += 1;
        Ok(label)
    }

    /// Fields in `keys` set on object `id` that this engine version drops when it round-trips the scene.
    pub fn unsupported_fields(&self, id: &str, keys: &[&str]) -> Vec<String> {
        let Ok(typed) = check_scene(&self.doc.scene) else { return vec![] };
        let Ok(rt) = serde_json::to_value(&typed) else { return vec![] };
        let (Some(mine), Some(theirs)) = (find_object(&self.doc.scene, id), find_object(&rt, id)) else { return vec![] };
        keys.iter()
            .filter(|k| mine.get(**k).is_some_and(|v| !v.is_null()) && theirs.get(**k).is_none_or(Value::is_null))
            .map(|k| format!("`{k}` on `{id}` is not supported by this engine version and has no visible effect"))
            .collect()
    }
}
