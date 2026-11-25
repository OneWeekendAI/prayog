//! Lemma core: scene IR, tiny CAS, motion engine, display list. No wasm deps.
pub mod display;
pub mod expr;
pub mod ir;
pub mod motion;
pub mod ui_schema;

pub use display::{DisplayList, Item};
pub use ir::Scene;
pub use motion::{frame, frame_compiled, Compiled};
pub mod names;
pub mod template;
pub mod text;
