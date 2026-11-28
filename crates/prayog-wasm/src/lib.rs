//! wasm-bindgen wrapper over prayog-core. Display lists cross the boundary as JSON (v0).
use prayog_core::{Compiled, Scene};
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
        serde_json::to_string(&prayog_core::frame_compiled(&self.scene, t)).unwrap_or_else(|_| "[]".into())
    }

    /// Frame at `t` with some trackers pinned: `overrides_json` is an object `{tracker: value}` (the player's
    /// sliders). `{}` gives the same frame as `frame_json`.
    pub fn frame_json_with(&self, t: f64, overrides_json: &str) -> String {
        let ov = parse_overrides(overrides_json);
        serde_json::to_string(&prayog_core::frame_compiled_with(&self.scene, t, &ov)).unwrap_or_else(|_| "[]".into())
    }

    /// JSON array `[{var,min,max,step?,label?,beat?}]` of the scene's interactive variables, plus each one's
    /// timeline value at `t` is left to the caller (`frame_json`).
    pub fn interactive_json(&self) -> String {
        serde_json::to_string(&self.scene.scene.interactive).unwrap_or_else(|_| "[]".into())
    }

    /// Tracker values at `t` from the timeline alone, as `{name: value}`.
    pub fn tracker_values_json(&self, t: f64) -> String {
        let m: std::collections::BTreeMap<String, f64> = prayog_core::motion::tracker_values(&self.scene.scene, t).into_iter().collect();
        serde_json::to_string(&m).unwrap_or_else(|_| "{}".into())
    }
}

/// `{name: number}` -> pairs; anything else gives no overrides.
pub fn parse_overrides(json: &str) -> Vec<(String, f64)> {
    match serde_json::from_str::<std::collections::BTreeMap<String, f64>>(json) {
        Ok(m) => m.into_iter().collect(),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine { scene: Compiled::new(Scene::from_json(SCENE).unwrap()) }
    }

    const SCENE: &str = r#"{"version":"0.1","duration":4,"trackers":{"k":0},
      "objects":[{"id":"frame","type":"axes","x_range":[0,1280,100],"y_range":[0,720,100],"rect":[0,0,1280,720],"show":false},{"id":"p","type":"point","on":"frame","x":"100+50*k","y":"200","radius":5}],
      "timeline":[{"action":"tween","tracker":"k","from":0,"to":2,"start":0,"duration":2},{"action":"fade_in","target":"p","start":0,"duration":0.1}],
      "interactive":[{"var":"k","min":0,"max":4,"step":0.5}]}"#;

    #[test]
    fn override_changes_frame_and_empty_is_identical() {
        let e = engine();
        assert_eq!(e.frame_json(1.0), e.frame_json_with(1.0, "{}"));
        assert_eq!(e.frame_json(1.0), e.frame_json_with(1.0, "garbage"));
        let over = e.frame_json_with(1.0, r#"{"k":4}"#);
        assert_ne!(e.frame_json(1.0), over);
        assert_eq!(e.frame_json_with(0.5, r#"{"k":2}"#), e.frame_json(2.0));
        assert_eq!(e.frame_json_with(1.0, r#"{"nope":9}"#), e.frame_json(1.0));
        let _ = over;
    }

    #[test]
    fn interactive_roundtrips_and_validates() {
        let e = engine();
        assert!(e.interactive_json().contains("\"var\":\"k\""));
        assert_eq!(parse_overrides(r#"{"a":1.5}"#), vec![("a".to_string(), 1.5)]);
        let bad = Scene::from_json(&SCENE.replace("\"var\":\"k\"", "\"var\":\"zz\"")).unwrap();
        assert!(bad.validate().iter().any(|e| e.contains("interactive")));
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
    prayog_core::ui_schema::schema_json()
}

/// Empty string if `s` is a valid expression, else a readable error.
#[wasm_bindgen]
pub fn validate_expr(s: &str) -> String {
    prayog_core::ui_schema::validate_expr(s)
}

/// JSON object `{id: display name}` for every object; `{}` when the scene does not parse.
#[wasm_bindgen]
pub fn object_names_json(json: &str) -> String {
    match Scene::from_json(json) {
        Ok(s) => serde_json::to_string(&prayog_core::names::display_names(&s)).unwrap_or_else(|_| "{}".into()),
        Err(_) => "{}".into(),
    }
}

/// JSON array of the lines `text` wraps into at `max_width` scene units (the same function the engine and the
/// native rasteriser use, so the browser never decides where a line breaks).
#[wasm_bindgen]
pub fn wrap_lines_json(text: &str, size: f32, max_width: f32) -> String {
    serde_json::to_string(&prayog_core::text::wrap(text, size, max_width)).unwrap_or_else(|_| "[]".into())
}

/// Import SVG text as an icon: `{"ok":true,"paths":[..],"view_box":[..],"warnings":[..],"multicolour":bool}` or
/// `{"ok":false,"error":"..."}`. Pure parsing (no network, files or fonts).
#[wasm_bindgen]
pub fn import_svg(text: &str) -> String {
    match prayog_icons::parse_svg(text) {
        Ok(d) => {
            let mut cols = std::collections::BTreeSet::new();
            for p in &d.paths {
                for c in [&p.fill, &p.stroke].into_iter().flatten() {
                    if c != "currentColor" {
                        cols.insert(c.clone());
                    }
                }
            }
            let mut v = serde_json::to_value(&d).unwrap_or_default();
            v["ok"] = true.into();
            v["multicolour"] = (!cols.is_empty()).into();
            v.to_string()
        }
        Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
    }
}
