//! The eight original host tools. Their arguments are declared here (so help and schemas are uniform);
//! the host (prayog-mcp) runs them. Without `scene_json`/`scene_name` they use the session scene.
use crate::host_tool;
use crate::registry::ToolDef;
use crate::tools::core::Empty;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, JsonSchema)]
pub struct SceneRef {
    /// Scene IR as a JSON string. Omit both fields to use the session scene.
    pub scene_json: Option<String>,
    /// Name of a saved scene in web/src/scenes (without .json); used if scene_json is absent.
    pub scene_name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct FrameArgs {
    /// Scene IR as a JSON string.
    pub scene_json: Option<String>,
    /// Saved scene name (alternative to scene_json).
    pub scene_name: Option<String>,
    /// Time in seconds (clamped to 0..duration).
    pub t: f64,
    /// Output width in pixels (default 640).
    pub width: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
pub struct SheetArgs {
    pub scene_json: Option<String>,
    pub scene_name: Option<String>,
    /// Number of evenly spaced frames, 1..=24 (default 6).
    pub frames: Option<u32>,
    /// Total sheet width in pixels (default 960).
    pub width: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
pub struct DlArgs {
    pub scene_json: Option<String>,
    pub scene_name: Option<String>,
    /// Time in seconds.
    pub t: f64,
}

#[derive(Deserialize, JsonSchema)]
pub struct CasArgs {
    /// derivative | simplify | evaluate | equivalent | expand | solve
    pub op: String,
    /// Expression, e.g. "sin(x)^2". Functions: sin cos tan asin acos atan atan2 exp ln sqrt abs erf re im conj arg
    /// (and sign step floor ceil sinc min max clamp mod); `i` is the imaginary unit; `7!` is a factorial;
    /// operators + - * / ^. For op=solve, an equation "lhs = rhs" (or an expression meaning "= 0").
    pub expr: String,
    /// Variable name. Default: the expression's only symbol (error if several), else "x".
    pub var: Option<String>,
    /// Second expression for op=equivalent.
    pub other: Option<String>,
    /// Variable bindings for op=evaluate, e.g. {"x": 1.5}. Not needed for a constant expression.
    pub vars: Option<BTreeMap<String, f64>>,
    /// op=solve: lower end of the interval searched numerically (default -10).
    pub lo: Option<f64>,
    /// op=solve: upper end of the interval searched numerically (default 10).
    pub hi: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct SaveArgs {
    /// File name without extension (letters, digits, - and _).
    pub name: String,
    /// Scene IR as a JSON string; omit to save the session scene.
    pub scene_json: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        host_tool!("scene_schema", "core", 0, "Describe the Prayog scene IR (object kinds, actions, easing, fields) and where the demo example lives.", Empty, "{}"),
        host_tool!("validate_scene", "core", 0, "Validate a scene. Returns 'ok (duration Ns)' or a list of errors. Accepts scene_json or scene_name; defaults to the session scene.", SceneRef, "{}"),
        host_tool!("render_frame", "core", 0, "Render one frame at time t as a PNG image. Defaults to the session scene.", FrameArgs, r#"{"t":3,"width":640}"#),
        host_tool!("render_contact_sheet", "core", 0, "Render N evenly spaced frames (first at t=0, last at the end) as one labelled PNG grid, to check the whole animation in one call. Defaults to the session scene.", SheetArgs, r#"{"frames":6}"#),
        host_tool!("display_list", "core", 0, "The JSON display list (paths, circles, text in scene pixel space) at time t, for precise checks. Defaults to the session scene.", DlArgs, r#"{"t":6}"#),
        host_tool!("cas", "core", 0, "Tiny CAS. op=derivative (variable inferred when the expression has one symbol; repeated derivatives fold constants)|simplify|evaluate (constants need no vars; supports complex numbers with i, re, im, abs, arg, conj)|equivalent (numeric spot-check of expr vs other at ~20 points, real or complex; data.equivalent is a bool)|expand (polynomials, e.g. (a+b)^3)|solve (equation in one variable: exact roots for linear/quadratic, numeric roots on [lo, hi] otherwise; returns data.roots). Functions include asin acos atan atan2 erf; `n!` factorial.", CasArgs, r#"{"op":"derivative","expr":"sin(x)"}"#),
        host_tool!("save_scene", "core", 0, "Validate a scene and write it to web/src/scenes/<name>.json so the web player lists it. Without scene_json it saves the session scene.", SaveArgs, r#"{"name":"my-lesson"}"#),
        host_tool!("list_scenes", "core", 0, "List saved scene names in web/src/scenes.", Empty, "{}"),
    ]
}
