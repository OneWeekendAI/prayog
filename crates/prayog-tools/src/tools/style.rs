//! Style tools: style_set, style_copy, palette_set.
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{kind_of, require_object, find_object, find_object_mut, obj_id};
use crate::session::Session;
use crate::tool;
use crate::types::{default_palette, parse_hex, StyleArgs, STYLE_KEYS};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleSetArgs {
    pub ids: Vec<String>,
    /// color/fill: a palette role or hex; width, opacity, fill_opacity, dash; and the 2.5D look: a preset name
    /// ("flat", "soft", "raised", "extruded", "glass"; "none" removes it) or fields preset, border, gradient, shadow,
    /// extrude, corner_radius, highlight (objects merge into the existing look; null clears one).
    pub style: StyleArgs,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleCopyArgs {
    pub from: String,
    pub to: Vec<String>,
    /// Which style fields to copy (default: all the source has). A listed field the source lacks is removed from the targets.
    pub fields: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaletteSetArgs {
    /// Role name -> hex colour, e.g. {"accent": "#ffcc00"}.
    pub roles: Option<Map<String, Value>>,
    /// Scene background hex.
    pub background: Option<String>,
    /// Start from the default palette before applying roles.
    pub reset: Option<bool>,
    /// Recolour objects that used a changed role's old colour (default true).
    pub recolor_existing: Option<bool>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("style_set", "style", 1, "Set colour, width, opacity, fill, fill_opacity, dash and the 2.5D look (style: \"raised\", or {preset, border, gradient, shadow, extrude, corner_radius, highlight}; null clears) on many objects. Colours take a palette role or hex.", StyleSetArgs, r##"{"ids":["sq1"],"style":{"preset":"raised","shadow":{"dy":10},"extrude":null}}"##, style_set),
        tool!("style_copy", "style", 1, "Copy style fields from one object to others.", StyleCopyArgs, r#"{"from":"seg1","to":["seg2","seg3"]}"#, style_copy),
        tool!("palette_set", "style", 1, "Set theme colour roles (and the background). Existing objects using the old colour follow.", PaletteSetArgs, r##"{"roles":{"accent":"#ffcc00"}}"##, palette_set),
    ]
}

fn check_ids(s: &Session, ids: &[String]) -> Result<()> {
    if ids.is_empty() {
        return Err("ids is empty".into());
    }
    for id in ids {
        require_object(s.scene(), id)?;
    }
    Ok(())
}

fn style_set(s: &mut Session, a: StyleSetArgs) -> Result<Outcome> {
    check_ids(s, &a.ids)?;
    if a.style.is_empty() {
        return Err("style is empty: give at least one of color, width, opacity, fill, fill_opacity, dash, or a 2.5D look (a preset name, border, gradient, shadow, extrude, corner_radius, highlight)".into());
    }
    let pal = s.palette().clone();
    let mut keys = vec![];
    s.edit(|d| {
        for id in &a.ids {
            let o = find_object_mut(&mut d.scene, id).and_then(Value::as_object_mut).ok_or("object vanished")?;
            keys = a.style.apply(o, &pal)?;
        }
        Ok(())
    })?;
    let mut warnings = vec![];
    for id in &a.ids {
        warnings.extend(s.unsupported_fields(id, &keys));
        let kind = kind_of(require_object(s.scene(), id)?).to_string();
        warnings.extend(crate::look::relevance_warnings(&kind, id, &a.style.look));
    }
    Ok(Outcome::new(format!("styled {} object(s): {}", a.ids.len(), keys.join(", "))).changed(a.ids.clone()).warnings(warnings))
}

fn style_copy(s: &mut Session, a: StyleCopyArgs) -> Result<Outcome> {
    check_ids(s, std::slice::from_ref(&a.from))?;
    check_ids(s, &a.to)?;
    let fields: Vec<String> = match &a.fields {
        Some(f) => {
            for k in f {
                if !STYLE_KEYS.contains(&k.as_str()) {
                    return Err(ToolError(format!("`{k}` is not a style field ({})", STYLE_KEYS.join(", "))));
                }
            }
            f.clone()
        }
        None => {
            let src = find_object(s.scene(), &a.from).ok_or("source vanished")?;
            STYLE_KEYS.iter().filter(|k| src.get(**k).is_some_and(|v| !v.is_null())).map(|k| k.to_string()).collect()
        }
    };
    if fields.is_empty() {
        return Err(ToolError(format!("`{}` has no style fields set, nothing to copy", a.from)));
    }
    s.edit(|d| {
        let src = find_object(&d.scene, &a.from).cloned().ok_or("source vanished")?;
        for id in &a.to {
            let o = find_object_mut(&mut d.scene, id).and_then(Value::as_object_mut).ok_or("object vanished")?;
            for k in &fields {
                match src.get(k).filter(|v| !v.is_null()) {
                    Some(v) => {
                        o.insert(k.clone(), v.clone());
                    }
                    None => {
                        o.shift_remove(k);
                    }
                }
            }
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("copied {} from `{}` to {} object(s)", fields.join(", "), a.from, a.to.len())).changed(a.to.clone()))
}

fn palette_set(s: &mut Session, a: PaletteSetArgs) -> Result<Outcome> {
    if a.roles.is_none() && a.background.is_none() && a.reset != Some(true) {
        let roles: Vec<String> = s.palette().iter().map(|(k, v)| format!("{k}={v}")).collect();
        return Ok(Outcome::new(format!("palette: {}", roles.join(" "))).data(json!({ "palette": s.palette(), "background": s.scene().get("background") })));
    }
    let mut new_roles: Vec<(String, String)> = vec![];
    for (k, v) in a.roles.iter().flatten() {
        if !crate::types::valid_id(k) {
            return Err(ToolError(format!("bad role name `{k}` (letters, digits, _)")));
        }
        let hex = v.as_str().and_then(parse_hex).ok_or_else(|| ToolError(format!("role `{k}`: expected a hex colour like #58c4dd, got {v}")))?;
        new_roles.push((k.clone(), hex));
    }
    let bg = a.background.as_deref().map(|b| parse_hex(b).ok_or_else(|| ToolError(format!("bad background `{b}`")))).transpose()?;
    let mut recolored = 0;
    s.edit(|d| {
        let old = d.palette.clone();
        if a.reset == Some(true) {
            d.palette = default_palette();
        }
        for (k, v) in &new_roles {
            d.palette.insert(k.clone(), v.clone());
        }
        // the scene carries only a customised palette; the default stays implicit
        if d.palette == default_palette() {
            if let Some(o) = d.scene.as_object_mut() {
                o.remove("palette");
            }
        } else {
            d.scene["palette"] = json!(d.palette);
        }
        if let Some(b) = &bg {
            d.scene["background"] = json!(b);
        }
        if a.recolor_existing != Some(false) {
            let map: Vec<(String, String)> = d.palette.iter().filter_map(|(k, v)| old.get(k).filter(|o| *o != v).map(|o| (o.clone(), v.clone()))).collect();
            for o in d.objects_mut() {
                for key in ["color", "fill"] {
                    if let Some(cur) = o.get(key).and_then(Value::as_str).map(str::to_lowercase) {
                        if let Some((_, to)) = map.iter().find(|(from, _)| *from == cur) {
                            o[key] = json!(to);
                            recolored += 1;
                        }
                    }
                }
            }
        }
        Ok(())
    })?;
    let _ = obj_id;
    Ok(Outcome::new(format!("palette updated ({} role(s)), {recolored} colour(s) followed", new_roles.len())))
}
