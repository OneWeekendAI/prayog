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
        /// Dash pattern `[on, off]` in scene px along the stroke.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dash: Option<[f32; 2]>,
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
        /// Rotation in radians (clockwise on screen) about `pos`.
        #[serde(default, skip_serializing_if = "is_zero")]
        rotate: f32,
        /// Typewriter reveal: draw only the first `shown` characters, aligned as the full text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shown: Option<u32>,
    },
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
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
