//! Icons: `icon_add` imports an SVG (text, file, or an Iconify name fetched once and cached) as an `icon` object that
//! stores its own path data, so the scene renders offline. `icon_search` finds Iconify names.
use super::build::*;
use crate::icons::{fetch_icon, search, split_name};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use crate::types::{Color, Coord, Point};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

shape_args!(
    /// Add an icon from exactly one source.
    IconAddArgs {
        /// SVG text.
        svg: Option<String>,
        /// Path of a `.svg` file: absolute, or relative to the workspace root (PRAYOG_ROOT).
        file: Option<String>,
        /// Iconify name `prefix:icon`, e.g. `lucide:heart`, `tabler:rocket`, `mdi:atom`. Fetched once from api.iconify.design, then cached under PRAYOG_ROOT/.cache/icons.
        name: Option<String>,
        /// Centre of the icon on the canvas (default: the middle). Numbers or expressions over variables, so it can move.
        at: Option<Point>,
        /// Length of the longest side in canvas units (default 96). A number or an expression over variables, so it can grow.
        size: Option<Coord>,
        /// Turn in degrees, counter-clockwise, about the centre (default 0).
        rotation: Option<f64>,
        /// Colour of outline (stroke) parts when it should differ from `style.color`: a palette role or hex.
        stroke_color: Option<Color>,
        /// Multiplies every outline width (default 1).
        stroke_scale: Option<f32>,
    }
);

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IconSearchArgs {
    /// What the icon shows, e.g. "rocket" or "heart".
    pub query: String,
    /// How many names to return (default 12, at most 50).
    pub limit: Option<u32>,
    /// Restrict to one collection, e.g. `lucide`.
    pub prefix: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("icon_add", "icon", 1, "Add an icon (SVG import) as one object: from `svg` text, a `.svg` `file`, or an Iconify `name` like \"lucide:heart\" (fetched once, cached, stored in the scene so it renders offline). Colour via style.color; outline icons keep their stroke width, round caps and joins. Takes the 2.5D look (style: border, gradient, shadow, extrude). Hidden until animated; reveal:true draws the outline, then fades the fill in.", IconAddArgs, r##"{"name":"lucide:heart","at":[640,360],"size":120,"style":{"color":"bad","preset":"raised"},"reveal":true}"##, icon_add),
        tool!("icon_search", "icon", 1, "Search Iconify for icon names (needs the network): returns names like lucide:rocket to pass to icon_add.", IconSearchArgs, r#"{"query":"rocket","limit":10}"#, icon_search),
    ]
}

fn icon_add(s: &mut Session, a: IconAddArgs) -> Result<Outcome> {
    let given = [a.svg.is_some(), a.file.is_some(), a.name.is_some()].iter().filter(|b| **b).count();
    if given != 1 {
        return Err(ToolError(format!("give exactly one of `svg` (SVG text), `file` (a .svg path) or `name` (Iconify, e.g. lucide:heart); got {given}")));
    }
    let (svg, source, licence) = if let Some(t) = &a.svg {
        (t.clone(), None, None)
    } else if let Some(f) = &a.file {
        if !f.to_ascii_lowercase().ends_with(".svg") {
            return Err(ToolError(format!("file `{f}` must be a .svg file")));
        }
        let text = s.icons.read_file(f)?;
        let base = f.rsplit(['/', '\\']).next().unwrap_or(f);
        (text, Some(format!("file:{base}")), None)
    } else {
        let name = a.name.clone().unwrap_or_default();
        split_name(&name)?;
        let (t, l) = fetch_icon(&mut *s.icons, &name)?;
        (t, Some(name), l)
    };
    let data = prayog_icons::parse_svg(&svg).map_err(|e| ToolError(format!("icon{}: {e}", source.as_deref().map(|x| format!(" `{x}`")).unwrap_or_default())))?;
    if let Some(Coord::Num(v)) = &a.size {
        if !(v.is_finite() && *v > 0.0) {
            return Err(ToolError(format!("size {v} must be a positive number")));
        }
    }
    if a.stroke_scale.is_some_and(|k| !(k.is_finite() && k > 0.0)) {
        return Err("stroke_scale must be > 0".into());
    }
    if a.rotation.is_some_and(|r| !r.is_finite()) {
        return Err("rotation must be a finite number of degrees".into());
    }
    let (pal, mut w) = (s.palette().clone(), data.warnings.iter().map(|x| format!("icon: {x}")).collect::<Vec<_>>());
    let c = a.common();
    let stroke_color = a.stroke_color.as_ref().map(|c| c.resolve(&pal)).transpose()?;
    let n_paths = data.paths.len();
    let id = s.edit(|d| {
        let (vw, vh) = super::text::canvas_size(d);
        let v = vars(d);
        let at: [String; 2] = match &a.at {
            Some(p) => [p[0].to_expr(&v)?, p[1].to_expr(&v)?],
            None => [n(vw / 2.0), n(vh / 2.0)],
        };
        let size = match &a.size {
            Some(c) => c.to_expr(&v)?,
            None => "96".to_string(),
        };
        let mut f = json!({
            "type": "icon",
            "paths": serde_json::to_value(&data.paths).map_err(|e| ToolError(e.to_string()))?,
            "view_box": data.view_box,
            "pos": at,
            "size": size,
        });
        if let Some(r) = a.rotation.filter(|r| *r != 0.0) {
            f["rotate"] = json!(n(r.to_radians()));
        }
        if let Some(sc) = &stroke_color {
            f["stroke_color"] = json!(sc);
        }
        if let Some(k) = a.stroke_scale.filter(|k| (*k - 1.0).abs() > 1e-6) {
            f["stroke_scale"] = json!(k);
        }
        if let Some(src) = &source {
            f["source"] = json!(src);
        }
        if let Some(l) = &licence {
            f["licence"] = json!(l);
        }
        add_object(d, &pal, &c, "icon", f, &mut w, false)
    })?;
    let from = source.map(|x| format!(" from {x}")).unwrap_or_default();
    let lic = licence.map(|l| format!(" (licence {l})")).unwrap_or_default();
    Ok(done(format!("icon `{id}`{from}{lic}: {n_paths} path(s), {} px", a.size.as_ref().map(|c| match c { Coord::Num(v) => n(*v), Coord::Expr(e) => e.clone() }).unwrap_or_else(|| "96".into())), vec![id], w))
}

fn icon_search(s: &mut Session, a: IconSearchArgs) -> Result<Outcome> {
    let q = a.query.trim();
    if q.is_empty() {
        return Err("query is empty".into());
    }
    let limit = a.limit.unwrap_or(12).clamp(1, 50) as usize;
    if let Some(p) = &a.prefix {
        split_name(&format!("{p}:x"))?;
    }
    let names = search(&*s.icons, q, limit, a.prefix.as_deref())?;
    if names.is_empty() {
        return Ok(Outcome::new(format!("no icons match `{q}`; try a simpler or more general word")).data(json!({"icons": names})));
    }
    Ok(Outcome::new(format!("{} icon(s) for `{q}`: {}. Use icon_add with name.", names.len(), names.join(", "))).data(json!({"icons": names})))
}
