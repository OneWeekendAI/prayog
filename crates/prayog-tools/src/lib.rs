//! Prayog tool layer: `(Session, args) -> Outcome`. Pure Rust, no IO beyond the `SceneIo` trait,
//! so it compiles for wasm32 as well as native.
pub mod geom3d;
pub mod solids;
pub mod nets;
pub mod riemann;
pub mod surfaces;
pub mod vec3ops;
pub mod geometry;
pub mod icons;
pub mod io;
pub mod look;
pub mod outcome;
pub mod registry;
pub mod scene;
pub mod session;
pub mod tools;
pub mod types;

pub use io::{safe_name, MemIo, NullIo, SceneIo};
pub use outcome::{Outcome, Result, ToolError};
pub use registry::{call, find_tool, registry, toolsets, ToolDef};
pub use session::{Doc, Session};
pub mod chemistry;
pub mod physics;
