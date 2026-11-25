use serde::{Deserialize, Serialize};

/// One drawable primitive in scene pixel space (viewport units, y down).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    Path {
        points: Vec<[f32; 2]>,
        stroke: String,
        width: f32,
        opacity: f32,
        closed: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
    },
    Circle {
        c: [f32; 2],
        r: f32,
        fill: String,
        opacity: f32,
    },
    Text {
        pos: [f32; 2],
        text: String,
        size: f32,
        color: String,
        align: String,
        opacity: f32,
    },
}

pub type DisplayList = Vec<Item>;
