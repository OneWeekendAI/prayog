use serde::{Deserialize, Serialize};

/// One drawable primitive in scene pixel space (viewport units, y down).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    Path {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        points: Vec<[f32; 2]>,
        stroke: String,
        width: f32,
        opacity: f32,
        closed: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        /// Opacity of the fill; falls back to `opacity` when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_opacity: Option<f32>,
    },
    Circle {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        c: [f32; 2],
        r: f32,
        fill: String,
        opacity: f32,
    },
    Text {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        pos: [f32; 2],
        text: String,
        size: f32,
        color: String,
        align: String,
        opacity: f32,
    },
}

pub type DisplayList = Vec<Item>;

impl Item {
    /// Tag this item with the id of the scene object that produced it.
    pub fn set_id(&mut self, new_id: &str) {
        match self {
            Item::Path { id, .. } | Item::Circle { id, .. } | Item::Text { id, .. } => *id = new_id.to_string(),
        }
    }
}
