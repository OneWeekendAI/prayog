//! wasm-bindgen wrapper over lemma-core. Display lists cross the boundary as JSON (v0).
use lemma_core::Scene;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    scene: Scene,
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
        Ok(Engine { scene })
    }

    pub fn duration(&self) -> f64 {
        self.scene.duration
    }

    /// {title, duration, background, viewport:{w,h}}
    pub fn meta_json(&self) -> String {
        serde_json::json!({
            "title": self.scene.title,
            "duration": self.scene.duration,
            "background": self.scene.background,
            "viewport": { "w": self.scene.viewport.w, "h": self.scene.viewport.h },
        })
        .to_string()
    }

    pub fn frame_json(&self, t: f64) -> String {
        serde_json::to_string(&lemma_core::frame(&self.scene, t)).unwrap_or_else(|_| "[]".into())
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
