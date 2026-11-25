//! wasm-bindgen wrapper over lemma-core. Display lists cross the boundary as JSON (v0).
use lemma_core::{Compiled, Scene};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    scene: Compiled,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(scene_json: &str) -> Result<Engine, JsError> {
        let scene = Scene::from_json(scene_json).map_err(|e| JsError::new(&e))?;
        let errs = scene.validate();
        if !errs.is_empty() {
            return Err(JsError::new(&errs.join("\n")));
        }
        Ok(Engine { scene: Compiled::new(scene) })
    }

    pub fn duration(&self) -> f64 {
        self.scene.scene.duration
    }

    /// {title, duration, background, viewport:{w,h}}
    pub fn meta_json(&self) -> String {
        serde_json::json!({
            "title": self.scene.scene.title,
            "duration": self.scene.scene.duration,
            "background": self.scene.scene.background,
            "viewport": { "w": self.scene.scene.viewport.w, "h": self.scene.scene.viewport.h },
        })
        .to_string()
    }

    pub fn frame_json(&self, t: f64) -> String {
        serde_json::to_string(&lemma_core::frame_compiled(&self.scene, t)).unwrap_or_else(|_| "[]".into())
    }
}

/// JSON array of error strings; `[]` means valid.
#[wasm_bindgen]
pub fn validate_json(json: &str) -> String {
    let errs = match Scene::from_json(json) {
        Ok(s) => s.validate(),
        Err(e) => vec![e],
    };
    serde_json::to_string(&errs).unwrap_or_else(|_| "[]".into())
}

/// Field descriptors for every object/action kind (drives the generated editor forms).
#[wasm_bindgen]
pub fn ui_schema_json() -> String {
    lemma_core::ui_schema::schema_json()
}

/// Empty string if `s` is a valid expression, else a readable error.
#[wasm_bindgen]
pub fn validate_expr(s: &str) -> String {
    lemma_core::ui_schema::validate_expr(s)
}

/// JSON object `{id: display name}` for every object; `{}` when the scene does not parse.
#[wasm_bindgen]
pub fn object_names_json(json: &str) -> String {
    match Scene::from_json(json) {
        Ok(s) => serde_json::to_string(&lemma_core::names::display_names(&s)).unwrap_or_else(|_| "{}".into()),
        Err(_) => "{}".into(),
    }
}

/// JSON array of the lines `text` wraps into at `max_width` scene units (the same function the engine and the
/// native rasteriser use, so the browser never decides where a line breaks).
#[wasm_bindgen]
pub fn wrap_lines_json(text: &str, size: f32, max_width: f32) -> String {
    serde_json::to_string(&lemma_core::text::wrap(text, size, max_width)).unwrap_or_else(|_| "[]".into())
}
