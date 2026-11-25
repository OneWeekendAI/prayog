//! Generic object tools: delete, duplicate, rename, set, find, inspect.
use crate::geometry::{placed_at, Rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{action_kind, action_span, action_target, arr, base_of, find_object, find_object_mut, kind_of, obj_id, refs_of, REF_FIELDS};
use crate::session::Session;
use crate::tool;
use crate::types::check_id;
use lemma_core::names::display_name;
use lemma_core::ui_schema::object_fields;
use lemma_core::Compiled;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteArgs {
    pub ids: Vec<String>,
    /// Also delete objects that depend on these (default false: refuse instead).
    pub cascade: Option<bool>,
    /// Deleting a group (text_list, text_equation, recipe groups ...) also deletes its children, recursively. Default false; pass true to delete only the group and leave the children in the scene.
    pub keep_children: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DuplicateArgs {
    pub id: String,
    /// Number of copies, 1..=20 (default 1).
    pub copies: Option<u32>,
    /// Id for the copy (only with one copy); generated otherwise.
    pub new_id: Option<String>,
    /// Shift each copy by this much per copy, in canvas units (text and axes only).
    pub offset: Option<[f64; 2]>,
    /// Copy the object's reveal/hide animations too (default true).
    pub with_actions: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameArgs {
    pub id: String,
    pub new_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetArgs {
    pub id: String,
    /// Fields to write, e.g. {"text": "Hello", "size": 28}. null removes a field. `id` and `type` cannot be set.
    pub fields: Map<String, Value>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindArgs {
    /// Object type, e.g. "text", "point", "axes".
    pub kind: Option<String>,
    /// Case-insensitive part of the label.
    pub label: Option<String>,
    /// Case-insensitive part of a text object's text.
    pub text: Option<String>,
    /// Objects placed on this axes id.
    pub on: Option<String>,
    /// [x0, y0, x1, y1] in canvas units: objects drawn inside or touching it.
    pub region: Option<[f64; 4]>,
    /// Time used for `region` (default: scene end).
    pub t: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InspectArgs {
    pub id: String,
    /// Time for the drawn bounding box (default: scene end).
    pub t: Option<f64>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("object_delete", "object", 1, "Delete objects and their animations. A group takes all its children (recursively) with it unless keep_children is true; the result lists every deleted id (`data.deleted`). Refuses when other objects depend on them, unless cascade is true. One undo step.", DeleteArgs, r#"{"ids":["pt1"]}"#, object_delete),
        tool!("object_duplicate", "object", 1, "Copy an object (and its reveal animations) under a new readable id.", DuplicateArgs, r#"{"id":"txt1","copies":2,"offset":[0,40]}"#, object_duplicate),
        tool!("object_rename", "object", 1, "Change an object's id; every reference to it is updated.", RenameArgs, r#"{"id":"pt1","new_id":"tip"}"#, object_rename),
        tool!("object_set", "object", 1, "Set any fields on an object (text, size, pos, expr, label ...). The result must stay a valid scene.", SetArgs, r#"{"id":"txt1","fields":{"text":"Hello","size":28}}"#, object_set),
        tool!("object_find", "object", 1, "Find object ids by kind, label, text, axes or canvas region.", FindArgs, r#"{"kind":"text","text":"slope"}"#, object_find),
        tool!("object_inspect", "object", 1, "Everything about one object: fields, name, animations, dependents, drawn box.", InspectArgs, r#"{"id":"pt1"}"#, object_inspect),
    ]
}

fn must_exist(s: &Session, id: &str) -> Result<()> {
    if find_object(s.scene(), id).is_some() {
        return Ok(());
    }
    let near: Vec<&str> = arr(s.scene(), "objects").iter().map(obj_id).filter(|o| o.starts_with(base_of(id)) || id.starts_with(base_of(o))).take(5).collect();
    let hint = if near.is_empty() { "see object_find".to_string() } else { format!("similar: {}", near.join(", ")) };
    Err(ToolError(format!("no object with id `{id}` ({hint})")))
}

fn dependents(scene: &Value, id: &str) -> Vec<String> {
    arr(scene, "objects").iter().filter(|o| obj_id(o) != id && refs_of(o).iter().any(|r| r == id)).map(|o| obj_id(o).to_string()).collect()
}

fn object_delete(s: &mut Session, a: DeleteArgs) -> Result<Outcome> {
    if a.ids.is_empty() {
        return Err("ids is empty".into());
    }
    for id in &a.ids {
        must_exist(s, id)?;
    }
    let mut gone: BTreeSet<String> = a.ids.iter().cloned().collect();
    if a.keep_children != Some(true) {
        for id in &a.ids {
            gone.extend(crate::tools::group::descendants(s.scene(), id));
        }
    }
    loop {
        let more: Vec<String> = gone.iter().flat_map(|g| dependents(s.scene(), g)).filter(|d| !gone.contains(d)).collect::<BTreeSet<_>>().into_iter().collect();
        if more.is_empty() {
            break;
        }
        if a.cascade != Some(true) {
            return Err(ToolError(format!("cannot delete: {} depend(s) on it. Delete them too or pass cascade=true", more.join(", "))));
        }
        gone.extend(more);
    }
    let mut n_actions = 0;
    s.edit(|d| {
        d.objects_mut().retain(|o| !gone.contains(obj_id(o)));
        let tl = d.timeline_mut();
        let before = tl.len();
        tl.retain(|x| !action_target(x).is_some_and(|t| gone.contains(t)));
        n_actions = before - tl.len();
        Ok(())
    })?;
    let list: Vec<String> = gone.into_iter().collect();
    Ok(Outcome::new(format!("deleted {} object(s) ({}) and {n_actions} action(s)", list.len(), list.join(", "))).data(json!({"deleted": list, "actions_removed": n_actions})).changed(list))
}

fn shift(o: &mut Value, off: [f64; 2]) -> bool {
    match kind_of(o).to_string().as_str() {
        "text" if o.get("on").is_none_or(Value::is_null) => {
            if let Some(p) = o.get_mut("pos").and_then(Value::as_array_mut) {
                if p.len() == 2 {
                    p[0] = json!(p[0].as_f64().unwrap_or(0.0) + off[0]);
                    p[1] = json!(p[1].as_f64().unwrap_or(0.0) + off[1]);
                    return true;
                }
            }
            false
        }
        "axes" => {
            if let Some(r) = o.get_mut("rect").and_then(Value::as_array_mut) {
                if r.len() == 4 {
                    r[0] = json!(r[0].as_f64().unwrap_or(0.0) + off[0]);
                    r[1] = json!(r[1].as_f64().unwrap_or(0.0) + off[1]);
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

/// Copy `id` under a fresh id. A group is copied deeply: its children are copied too and the copy owns them.
fn clone_tree(d: &mut crate::session::Doc, id: &str, new_id: Option<String>, with_actions: bool, top: bool) -> Result<String> {
    let src = find_object(&d.scene, id).cloned().ok_or_else(|| ToolError(format!("no object `{id}`")))?;
    let nid = new_id.unwrap_or_else(|| d.fresh_id(base_of(id)));
    let mut o = src.clone();
    o["id"] = json!(nid);
    if top {
        if let Some(l) = src.get("label").and_then(Value::as_str) {
            o["label"] = json!(format!("{l} (copy)"));
        }
    }
    if kind_of(&src) == "group" {
        let kids: Vec<String> = src.get("children").and_then(Value::as_array).map(|c| c.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let mut new_kids = vec![];
        for c in &kids {
            new_kids.push(clone_tree(d, c, None, with_actions, false)?);
        }
        o["children"] = json!(new_kids);
    }
    d.objects_mut().push(o);
    if with_actions {
        let acts: Vec<Value> = arr(&d.scene, "timeline").iter().filter(|x| action_target(x) == Some(id) && action_kind(x) != "tween").cloned().collect();
        for mut x in acts {
            x["target"] = json!(nid);
            d.timeline_mut().push(x);
        }
    }
    Ok(nid)
}

fn object_duplicate(s: &mut Session, a: DuplicateArgs) -> Result<Outcome> {
    must_exist(s, &a.id)?;
    let copies = a.copies.unwrap_or(1);
    if !(1..=20).contains(&copies) {
        return Err("copies must be between 1 and 20".into());
    }
    if a.new_id.is_some() && copies != 1 {
        return Err("new_id only works with one copy".into());
    }
    if let Some(n) = &a.new_id {
        check_id(n)?;
        if find_object(s.scene(), n).is_some() {
            return Err(ToolError(format!("id `{n}` already exists")));
        }
    }
    let with_actions = a.with_actions.unwrap_or(true);
    let mut created = vec![];
    let mut warnings = vec![];
    s.edit(|d| {
        let src = find_object(&d.scene, &a.id).cloned().ok_or("object vanished")?;
        for k in 1..=copies {
            let id = clone_tree(d, &a.id, a.new_id.clone(), with_actions, true)?;
            if let Some(off) = a.offset {
                let o = find_object_mut(&mut d.scene, &id).ok_or("copy vanished")?;
                if !shift(o, [off[0] * k as f64, off[1] * k as f64]) {
                    warnings = vec![format!("offset ignored: `{}` is a {} (only canvas text and axes can be shifted)", a.id, kind_of(&src))];
                }
            }
            created.push(id);
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("duplicated `{}` as {}", a.id, created.join(", "))).created(created).warnings(warnings))
}

fn rename_refs(v: &mut Value, old: &str, new: &str) {
    for k in REF_FIELDS {
        match v.get_mut(k) {
            Some(Value::String(s)) if s == old => *s = new.to_string(),
            Some(Value::Array(a)) => a.iter_mut().for_each(|x| {
                if x.as_str() == Some(old) {
                    *x = json!(new);
                }
            }),
            _ => {}
        }
    }
}

fn object_rename(s: &mut Session, a: RenameArgs) -> Result<Outcome> {
    must_exist(s, &a.id)?;
    check_id(&a.new_id)?;
    if find_object(s.scene(), &a.new_id).is_some() {
        return Err(ToolError(format!("id `{}` already exists", a.new_id)));
    }
    let deps = dependents(s.scene(), &a.id);
    s.edit(|d| {
        for o in d.objects_mut() {
            if obj_id(o) == a.id {
                o["id"] = json!(a.new_id);
            }
            rename_refs(o, &a.id, &a.new_id);
        }
        for x in d.timeline_mut() {
            if action_target(x) == Some(a.id.as_str()) {
                x["target"] = json!(a.new_id);
            }
        }
        Ok(())
    })?;
    let mut changed = vec![a.new_id.clone()];
    changed.extend(deps);
    Ok(Outcome::new(format!("renamed `{}` to `{}`", a.id, a.new_id)).changed(changed))
}

fn object_set(s: &mut Session, a: SetArgs) -> Result<Outcome> {
    must_exist(s, &a.id)?;
    if a.fields.is_empty() {
        return Err("fields is empty".into());
    }
    for k in ["id", "type"] {
        if a.fields.contains_key(k) {
            return Err(ToolError(format!("`{k}` cannot be set here{}", if k == "id" { " (use object_rename)" } else { " (delete and create a new object)" })));
        }
    }
    s.edit(|d| {
        let o = find_object_mut(&mut d.scene, &a.id).and_then(Value::as_object_mut).ok_or("object vanished")?;
        for (k, v) in &a.fields {
            if v.is_null() {
                o.shift_remove(k);
            } else {
                o.insert(k.clone(), v.clone());
            }
        }
        Ok(())
    })?;
    let keys: Vec<&str> = a.fields.iter().filter(|(_, v)| !v.is_null()).map(|(k, _)| k.as_str()).collect();
    let warnings = s.unsupported_fields(&a.id, &keys);
    let names: Vec<&str> = a.fields.keys().map(|k| k.as_str()).collect();
    Ok(Outcome::new(format!("set {} on `{}`", names.join(", "), a.id)).changed(vec![a.id.clone()]).warnings(warnings))
}

fn contains_ci(hay: Option<&str>, needle: &str) -> bool {
    hay.is_some_and(|h| h.to_lowercase().contains(&needle.to_lowercase()))
}

fn object_find(s: &mut Session, a: FindArgs) -> Result<Outcome> {
    let scene = s.scene();
    let typed = s.typed().ok();
    let in_region: Option<BTreeSet<String>> = match (a.region, &typed) {
        (Some(r), Some(t)) => {
            let t0 = a.t.unwrap_or(t.duration).clamp(0.0, t.duration);
            let reg = Rect { x0: r[0].min(r[2]), y0: r[1].min(r[3]), x1: r[0].max(r[2]), y1: r[1].max(r[3]) };
            let cp = Compiled::new(t.clone());
            Some(placed_at(&cp, t0).into_iter().filter(|p| p.opacity > 0.05 && !p.id.is_empty()).filter(|p| p.rect.x1 >= reg.x0 && p.rect.x0 <= reg.x1 && p.rect.y1 >= reg.y0 && p.rect.y0 <= reg.y1).map(|p| p.id).collect())
        }
        (Some(_), None) => return Err("region needs a valid scene (run validate_scene)".into()),
        _ => None,
    };
    let hits: Vec<Value> = arr(scene, "objects")
        .iter()
        .filter(|o| a.kind.as_deref().is_none_or(|k| kind_of(o) == k))
        .filter(|o| a.label.as_deref().is_none_or(|l| contains_ci(o.get("label").and_then(Value::as_str), l)))
        .filter(|o| a.text.as_deref().is_none_or(|t| contains_ci(o.get("text").and_then(Value::as_str), t)))
        .filter(|o| a.on.as_deref().is_none_or(|on| o.get("on").and_then(Value::as_str) == Some(on)))
        .filter(|o| in_region.as_ref().is_none_or(|r| r.contains(obj_id(o))))
        .map(|o| json!({"id": obj_id(o), "kind": kind_of(o), "name": typed.as_ref().map(|t| display_name(t, obj_id(o))).unwrap_or_default()}))
        .collect();
    let ids: Vec<&str> = hits.iter().filter_map(|h| h["id"].as_str()).collect();
    Ok(Outcome::new(format!("{} match(es){}", ids.len(), if ids.is_empty() { String::new() } else { format!(": {}", ids.join(", ")) })).data(json!({ "matches": hits })))
}

fn object_inspect(s: &mut Session, a: InspectArgs) -> Result<Outcome> {
    must_exist(s, &a.id)?;
    let scene = s.scene();
    let o = find_object(scene, &a.id).cloned().unwrap_or(Value::Null);
    let kind = kind_of(&o).to_string();
    let typed = s.typed().ok();
    let name = typed.as_ref().map(|t| display_name(t, &a.id)).unwrap_or_default();
    let actions: Vec<Value> = arr(scene, "timeline").iter().filter(|x| action_target(x) == Some(a.id.as_str())).cloned().collect();
    let drawn = typed.as_ref().map(|t| {
        let t0 = a.t.unwrap_or(t.duration).clamp(0.0, t.duration);
        let cp = Compiled::new(t.clone());
        let items: Vec<_> = placed_at(&cp, t0).into_iter().filter(|p| p.id == a.id && p.opacity > 0.05).collect();
        match items.split_first() {
            Some((f, rest)) => {
                let r = rest.iter().fold(f.rect, |acc, p| acc.union(&p.rect));
                json!({"t": t0, "visible": true, "bbox": [r.x0.round(), r.y0.round(), r.x1.round(), r.y1.round()]})
            }
            None => json!({"t": t0, "visible": false}),
        }
    });
    let fields: Vec<Value> = object_fields(&kind)
        .map(|fs| fs.iter().filter_map(|f| serde_json::to_value(f).ok()).map(|f| json!({"key": f["key"], "kind": f["kind"], "label": f["label"]})).collect())
        .unwrap_or_default();
    let _ = action_span;
    Ok(Outcome::new(format!("`{}` is a {kind}: {name}", a.id)).data(json!({
        "object": o, "name": name, "kind": kind, "fields": fields, "actions": actions,
        "depends_on": refs_of(&o), "dependents": dependents(scene, &a.id), "drawn": drawn,
    })))
}
