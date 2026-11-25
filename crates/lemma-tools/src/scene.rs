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

// ---------------------------------------------------------------- actions: readable ids and tags

pub fn action_id(a: &Value) -> Option<&str> {
    a.get("id").and_then(Value::as_str)
}

pub fn action_tags(a: &Value) -> Vec<&str> {
    a.get("tags").and_then(Value::as_array).map(|t| t.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// Indices of the actions an id refers to: the action with that id, else every action tagged with it
/// (a move, a beat, a sequence ...).
pub fn actions_named(scene: &Value, id: &str) -> Vec<usize> {
    let tl = arr(scene, "timeline");
    let one: Vec<usize> = (0..tl.len()).filter(|&i| action_id(&tl[i]) == Some(id)).collect();
    if !one.is_empty() {
        return one;
    }
    (0..tl.len()).filter(|&i| action_tags(&tl[i]).contains(&id)).collect()
}

/// `base`, `base2`, `base3` ... the first that no action id or tag uses.
pub fn fresh_action_id(scene: &Value, base: &str) -> String {
    let used = |c: &str| arr(scene, "timeline").iter().any(|a| action_id(a) == Some(c) || action_tags(a).contains(&c));
    if !used(base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}_{n}")).find(|c| !used(c)).unwrap_or_default()
}

/// The id an action without one would get: `<kind>_<target or tracker>`.
pub fn default_action_base(a: &Value) -> String {
    let who = action_target(a).or_else(|| a.get("tracker").and_then(Value::as_str)).unwrap_or("x");
    format!("{}_{}", action_kind(a), who.replace('.', "_"))
}

/// Give every action a readable unique id (and rename later duplicates, which `object_duplicate` can make).
pub fn ensure_action_ids(scene: &mut Value) {
    let n = arr(scene, "timeline").len();
    let mut seen: std::collections::HashSet<String> = Default::default();
    for i in 0..n {
        let cur = action_id(&arr(scene, "timeline")[i]).map(String::from);
        let id = match cur {
            Some(c) if !seen.contains(&c) => c,
            _ => {
                let base = default_action_base(&arr(scene, "timeline")[i]);
                let mut cand = base.clone();
                let mut k = 2;
                while seen.contains(&cand) || arr(scene, "timeline").iter().any(|a| action_id(a) == Some(cand.as_str())) {
                    cand = format!("{base}_{k}");
                    k += 1;
                }
                if let Some(a) = scene.get_mut("timeline").and_then(Value::as_array_mut).and_then(|t| t.get_mut(i)).and_then(Value::as_object_mut) {
                    a.insert("id".into(), Value::String(cand.clone()));
                }
                cand
            }
        };
        seen.insert(id);
    }
}

/// Replace every whole identifier `name` in expression text `src` with `repl` (parenthesised).
pub fn subst_ident(src: &str, name: &str, repl: &str) -> String {
    let mut out = String::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut String| {
        if cur == name {
            out.push('(');
            out.push_str(repl);
            out.push(')');
        } else {
            out.push_str(cur);
        }
        cur.clear();
    };
    for c in src.chars() {
        if c.is_alphanumeric() || c == '_' || (c == '.' && cur.chars().next().is_some_and(|f| f.is_ascii_digit())) {
            cur.push(c);
        } else {
            flush(&mut cur, &mut out);
            out.push(c);
        }
    }
    flush(&mut cur, &mut out);
    out
}
