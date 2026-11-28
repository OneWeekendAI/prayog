//! Variables (trackers): var_add, var_set, var_list.
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{action_target, arr, idents, obj_id};
use crate::session::Session;
use crate::tool;
use crate::tools::core::Empty;
use prayog_core::expr::Expr;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VarArgs {
    /// Variable name (letters, digits, _; not a function name).
    pub name: String,
    /// Starting value (animate it later with a tween).
    pub value: f64,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("var_add", "number", 1, "Add a numeric variable that expressions can use (e.g. \"3*cos(t)\") and tweens can animate.", VarArgs, r#"{"name":"t","value":0}"#, var_add),
        tool!("var_set", "number", 1, "Change the starting value of an existing variable.", VarArgs, r#"{"name":"t","value":1.5}"#, var_set),
        tool!("var_list", "number", 1, "List variables with value, the tweens that drive them and where they are used.", Empty, "{}", var_list),
    ]
}

const RESERVED: [&str; 12] = ["sin", "cos", "tan", "exp", "ln", "sqrt", "abs", "pi", "e", "x", "log", "sec"];

fn check_name(n: &str) -> Result<()> {
    let ok = crate::types::valid_id(n) || (n.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    if !ok {
        return Err(ToolError(format!("bad variable name `{n}` (start with a letter; letters, digits, _)")));
    }
    if RESERVED.contains(&n) {
        return Err(ToolError(format!("`{n}` is reserved (function, constant, or the graph variable x); pick another name")));
    }
    // must parse as a single free variable
    let e = Expr::parse(n).map_err(|e| ToolError(format!("bad variable name `{n}`: {e}")))?;
    let mut fv: Vec<String> = Vec::new();
    e.free_vars(&mut fv);
    if fv != [n.to_string()] {
        return Err(ToolError(format!("`{n}` cannot be used as a variable name")));
    }
    Ok(())
}

fn finite(v: f64) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError("value must be a finite number".into())) }
}

fn var_add(s: &mut Session, a: VarArgs) -> Result<Outcome> {
    check_name(&a.name)?;
    let v = finite(a.value)?;
    if s.scene().pointer(&format!("/trackers/{}", a.name)).is_some() {
        return Err(ToolError(format!("variable `{}` already exists (use var_set to change it)", a.name)));
    }
    s.edit(|d| {
        d.trackers_mut().insert(a.name.clone(), json!(v));
        Ok(())
    })?;
    Ok(Outcome::new(format!("added variable {} = {v}", a.name)).created(vec![a.name]))
}

fn var_set(s: &mut Session, a: VarArgs) -> Result<Outcome> {
    let v = finite(a.value)?;
    if s.scene().pointer(&format!("/trackers/{}", a.name)).is_none() {
        let have: Vec<String> = crate::scene::var_names(s.scene());
        return Err(ToolError(format!("no variable `{}` (have: {}; add one with var_add)", a.name, if have.is_empty() { "none".into() } else { have.join(", ") })));
    }
    s.edit(|d| {
        d.trackers_mut().insert(a.name.clone(), json!(v));
        Ok(())
    })?;
    Ok(Outcome::new(format!("set {} = {v}", a.name)).changed(vec![a.name]))
}

fn var_list(s: &mut Session, _: Empty) -> Result<Outcome> {
    let scene = s.scene();
    let mut out = vec![];
    if let Some(m) = scene.get("trackers").and_then(Value::as_object) {
        for (k, v) in m {
            let tweens: Vec<Value> = arr(scene, "timeline").iter().filter(|a| a.get("tracker").and_then(Value::as_str) == Some(k)).map(|a| json!({"from": a["from"], "to": a["to"], "start": a["start"], "duration": a["duration"]})).collect();
            let used_by: Vec<&str> = arr(scene, "objects")
                .iter()
                .filter(|o| o.as_object().is_some_and(|m| m.iter().any(|(f, v)| !matches!(f.as_str(), "id" | "label" | "type" | "text" | "color" | "role" | "align" | "on" | "graph" | "of") && strings_in(v).iter().any(|s| idents(s).contains(k)))))
                .map(obj_id)
                .collect();
            out.push(json!({"name": k, "value": v, "tweens": tweens, "used_by": used_by}));
        }
    }
    let _ = action_target;
    let names: Vec<String> = out.iter().map(|v| format!("{}={}", v["name"].as_str().unwrap_or(""), v["value"])).collect();
    Ok(Outcome::new(if names.is_empty() { "no variables".to_string() } else { names.join(", ") }).data(json!({ "vars": out })))
}

fn strings_in(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().flat_map(strings_in).collect(),
        _ => vec![],
    }
}
