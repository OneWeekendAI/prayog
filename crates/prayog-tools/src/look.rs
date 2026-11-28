//! The 2.5D "look" of an object (`style` in the scene JSON: preset, border, gradient, shadow, extrude,
//! corner_radius, highlight). Parsing, validation with near-match hints, and merging into an object.
use crate::outcome::{Result, ToolError};
use crate::scene::edit_distance;
use crate::types::{Color, Palette};
use prayog_core::style::PRESETS;
use serde_json::{Map, Value};

/// Top-level look keys.
pub const LOOK_KEYS: [&str; 7] = ["preset", "border", "gradient", "shadow", "extrude", "corner_radius", "highlight"];

fn sub_keys(part: &str) -> &'static [&'static str] {
    match part {
        "border" => &["color", "width"],
        "gradient" => &["kind", "angle", "stops"],
        "shadow" => &["dx", "dy", "blur", "color", "opacity"],
        "extrude" => &["depth", "angle", "side_shade"],
        "highlight" => &["color", "opacity", "width"],
        _ => &[],
    }
}

/// `unknown x `k`; did you mean y? valid: a, b`.
pub fn bad_key(what: &str, key: &str, valid: &[&str]) -> ToolError {
    let lk = key.to_lowercase();
    let near = valid.iter().min_by_key(|v| edit_distance(&lk, v)).filter(|v| edit_distance(&lk, v) <= 2.max(lk.len() / 3));
    let hint = near.map(|n| format!(" did you mean `{n}`?")).unwrap_or_default();
    ToolError(format!("unknown {what} `{key}`;{hint} valid: {}", valid.join(", ")))
}

fn bad_preset(p: &str) -> ToolError {
    let mut all = PRESETS.to_vec();
    all.push("none");
    let lp = p.to_lowercase();
    let near = all.iter().min_by_key(|v| edit_distance(&lp, v)).filter(|v| edit_distance(&lp, v) <= 2);
    let hint = near.map(|n| format!(" did you mean `{n}`?")).unwrap_or_default();
    ToolError(format!("unknown style preset `{p}`;{hint} presets: {} (or `none` to remove the style)", PRESETS.join(", ")))
}

/// Check a look map's shape (keys, value types) without touching a scene. `null` values mean "clear".
pub fn check_look(m: &Map<String, Value>) -> Result<()> {
    for (k, v) in m {
        if !LOOK_KEYS.contains(&k.as_str()) {
            return Err(bad_key("style field", k, &LOOK_KEYS));
        }
        match (k.as_str(), v) {
            (_, Value::Null) => {}
            ("preset", Value::String(p)) => {
                if p != "none" && !PRESETS.contains(&p.as_str()) {
                    return Err(bad_preset(p));
                }
            }
            ("preset", _) => return Err(ToolError("style.preset must be a name (flat, soft, raised, extruded, glass) or null".into())),
            ("corner_radius", Value::Number(n)) if n.as_f64().is_some_and(|x| x >= 0.0) => {}
            ("corner_radius", _) => return Err(ToolError("style.corner_radius must be a number >= 0 (px) or null".into())),
            (part, Value::Object(o)) => {
                for (sk, sv) in o {
                    if !sub_keys(part).contains(&sk.as_str()) {
                        return Err(bad_key(&format!("style.{part} field"), sk, sub_keys(part)));
                    }
                    let ok = match (part, sk.as_str(), sv) {
                        (_, _, Value::Null) => true,
                        (_, "color", Value::String(_)) | (_, "kind", Value::String(_)) => true,
                        ("gradient", "stops", Value::Array(a)) => (2..=3).contains(&a.len()) && a.iter().all(Value::is_string),
                        (_, "stops" | "color" | "kind", _) => false,
                        (_, _, Value::Number(n)) => n.as_f64().is_some_and(f64::is_finite),
                        _ => false,
                    };
                    if !ok {
                        let want = match sk.as_str() {
                            "stops" => "a list of 2 or 3 colours",
                            "color" => "a colour (palette role, hex, lighter:0.3 or darker:0.3)",
                            "kind" => "\"linear\" or \"radial\"",
                            _ => "a number",
                        };
                        return Err(ToolError(format!("style.{part}.{sk} must be {want}")));
                    }
                    if sk == "kind" && !matches!(sv.as_str(), Some("linear" | "radial") | None) {
                        return Err(ToolError("style.gradient.kind must be \"linear\" or \"radial\"".into()));
                    }
                    if matches!(sk.as_str(), "opacity" | "side_shade") && sv.as_f64().is_some_and(|x| !(0.0..=1.0).contains(&x)) {
                        return Err(ToolError(format!("style.{part}.{sk} must be between 0 and 1")));
                    }
                    if matches!(sk.as_str(), "width" | "depth" | "blur") && sv.as_f64().is_some_and(|x| x < 0.0) {
                        return Err(ToolError(format!("style.{part}.{sk} must be >= 0")));
                    }
                }
            }
            (part, _) => return Err(ToolError(format!("style.{part} must be an object (fields: {}) or null to remove it", sub_keys(part).join(", ")))),
        }
    }
    Ok(())
}

/// A colour in a look: palette role or hex (resolved), or a relative `lighter:k` / `darker:k` (kept).
fn resolve(c: &str, pal: &Palette) -> Result<String> {
    if c.starts_with("lighter:") || c.starts_with("darker:") {
        return Ok(c.to_string());
    }
    Color(c.to_string()).resolve(pal)
}

/// Merge a look map into `obj["style"]`: `preset: "none"` first clears everything, `null` removes a field or part,
/// objects merge field by field. Returns whether the object has a style afterwards.
pub fn apply_look(obj: &mut Map<String, Value>, look: &Map<String, Value>, pal: &Palette) -> Result<bool> {
    check_look(look)?;
    let mut st = match obj.get("style") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    if look.get("preset").and_then(Value::as_str) == Some("none") {
        st.clear();
    }
    for (k, v) in look {
        match (k.as_str(), v) {
            ("preset", Value::String(p)) if p == "none" => {}
            (_, Value::Null) => {
                st.shift_remove(k);
            }
            (part, Value::Object(o)) => {
                let mut cur = match st.get(part) {
                    Some(Value::Object(m)) => m.clone(),
                    _ => Map::new(),
                };
                for (sk, sv) in o {
                    let sv = match (sk.as_str(), sv) {
                        (_, Value::Null) => {
                            cur.shift_remove(sk);
                            continue;
                        }
                        ("color", Value::String(c)) => Value::from(resolve(c, pal)?),
                        ("stops", Value::Array(a)) => Value::Array(a.iter().map(|c| resolve(c.as_str().unwrap_or(""), pal).map(Value::from)).collect::<Result<_>>()?),
                        _ => sv.clone(),
                    };
                    cur.insert(sk.clone(), sv);
                }
                if cur.is_empty() {
                    st.shift_remove(part);
                } else {
                    st.insert(part.to_string(), Value::Object(cur));
                }
            }
            _ => {
                st.insert(k.clone(), v.clone());
            }
        }
    }
    // the typed spec is the last judge
    serde_json::from_value::<prayog_core::style::StyleSpec>(Value::Object(st.clone())).map_err(|e| ToolError(format!("invalid style: {e}")))?;
    if st.is_empty() {
        obj.shift_remove("style");
        Ok(false)
    } else {
        obj.insert("style".into(), Value::Object(st));
        Ok(true)
    }
}

/// Warnings for look fields the object kind cannot show (e.g. an extrusion on a segment, any look on text).
pub fn relevance_warnings(kind: &str, id: &str, look: &Map<String, Value>) -> Vec<String> {
    let support = prayog_core::ui_schema::style_support(kind);
    let mut out = vec![];
    for (k, v) in look {
        if v.is_null() || (k == "preset" && support != Some("shadow")) && support.is_some() {
            continue;
        }
        let useless = match support {
            None => true,
            Some("shadow") => k != "shadow" && k != "preset",
            Some("full") if kind == "point" => k == "corner_radius",
            Some("icon") => matches!(k.as_str(), "corner_radius" | "highlight"),
            _ => false,
        };
        if useless {
            let what = if support.is_none() { format!("a {kind} takes no 2.5D style") } else { format!("a {kind} only shows a drop shadow") };
            out.push(format!("style.{k} on `{id}` has no visible effect: {what}"));
        }
    }
    out
}
