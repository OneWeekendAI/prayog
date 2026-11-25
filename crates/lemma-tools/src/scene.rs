//! Small helpers over the scene as `serde_json::Value` (key order is kept by serde_json's preserve_order).
use serde_json::Value;

/// Fields whose string (or list of strings) values name other objects.
pub const REF_FIELDS: [&str; 6] = ["on", "graph", "of", "children", "group", "space"];

pub fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[])
}

pub fn obj_id(o: &Value) -> &str {
    o.get("id").and_then(Value::as_str).unwrap_or("")
}

pub fn kind_of(o: &Value) -> &str {
    o.get("type").and_then(Value::as_str).unwrap_or("")
}

pub fn find_object<'a>(scene: &'a Value, id: &str) -> Option<&'a Value> {
    arr(scene, "objects").iter().find(|o| obj_id(o) == id)
}

pub fn find_object_mut<'a>(scene: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    scene.get_mut("objects")?.as_array_mut()?.iter_mut().find(|o| obj_id(o) == id)
}

pub fn object_ids(scene: &Value) -> Vec<String> {
    arr(scene, "objects").iter().map(|o| obj_id(o).to_string()).collect()
}

pub fn action_target(a: &Value) -> Option<&str> {
    a.get("target").and_then(Value::as_str)
}

pub fn action_kind(a: &Value) -> &str {
    a.get("action").and_then(Value::as_str).unwrap_or("")
}

/// (start, end) seconds.
pub fn action_span(a: &Value) -> (f64, f64) {
    let s = a.get("start").and_then(Value::as_f64).unwrap_or(0.0);
    (s, s + a.get("duration").and_then(Value::as_f64).unwrap_or(0.0))
}

pub fn is_reveal(a: &Value) -> bool {
    matches!(action_kind(a), "create" | "fade_in")
}

pub fn var_names(scene: &Value) -> Vec<String> {
    scene.get("trackers").and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

/// Ids this object refers to through `REF_FIELDS`.
pub fn refs_of(o: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(m) = o.as_object() {
        for k in REF_FIELDS {
            match m.get(k) {
                Some(Value::String(s)) => out.push(s.clone()),
                Some(Value::Array(a)) => out.extend(a.iter().filter_map(|x| x.as_str().map(String::from))),
                _ => {}
            }
        }
    }
    out
}

/// Id prefix for an object kind: `point` -> `pt`, `segment` -> `seg` ...
pub fn prefix_for(kind: &str) -> &'static str {
    match kind {
        "axes" => "ax",
        "graph" => "gr",
        "derivative_graph" => "dg",
        "point" => "pt",
        "tangent" => "tan",
        "trace" => "tr",
        "text" => "txt",
        "polygon" => "poly",
        "segment" => "seg",
        "right_angle" => "ra",
        "polyline" => "pl",
        "parametric" => "par",
        "group" => "grp",
        _ => "obj",
    }
}

/// `prefix` + the smallest number >= 1 that no object uses.
pub fn fresh_id(scene: &Value, prefix: &str) -> String {
    let used: std::collections::HashSet<&str> = arr(scene, "objects").iter().map(obj_id).collect();
    (1..).map(|n| format!("{prefix}{n}")).find(|c| !used.contains(c.as_str())).unwrap_or_default()
}

/// Strip trailing digits and `_`: `pt12` -> `pt`.
pub fn base_of(id: &str) -> &str {
    let b = id.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
    if b.is_empty() { "obj" } else { b }
}

/// Identifiers appearing in an expression-like string.
pub fn idents(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            cur.push(c);
        } else {
            if cur.chars().next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_') {
                out.push(cur.clone());
            }
            cur.clear();
        }
    }
    out
}
