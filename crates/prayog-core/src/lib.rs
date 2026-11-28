//! Prayog core: scene IR, tiny CAS, motion engine, display list. No wasm deps.
pub mod audience;
pub mod axes;
pub mod display;
pub mod expr;
pub mod field;
pub mod icon;
pub mod ir;
pub mod math;
pub mod morph;
pub mod motion;
pub mod style;
pub mod ui_schema;

pub use display::{DisplayList, Item};
pub use ir::Scene;
pub use motion::{frame, frame_compiled, frame_compiled_with, math_bbox, morph_variants, Compiled};
pub mod names;
pub mod template;
pub mod rich;
pub mod text;
#[cfg(test)]
mod math_tests;
#[cfg(test)]
mod morph_tests;
