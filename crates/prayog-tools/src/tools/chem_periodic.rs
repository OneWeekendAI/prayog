//! Chemistry toolset: `chem_periodic`. Four modes: `table` (the 18-column periodic table), `trend` (the table as a heat map),
//! `trend_graph` (a property against atomic number) and `element` (one element card). Data and maths live in `crate::chemistry`.
use super::chem_card::*;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::{self as ch, config, Category, Element, Prop, ELEMENTS};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_periodic", "chemistry", 2, "The periodic table from built-in data for all 118 elements (PubChem; IUPAC 2021 layout: group 3 is Sc, Y, Lu, Lr; the f-block rows La-Yb and Ac-No sit below), `mode` table | trend | trend_graph | element. `table` (default): 18 columns, periods 1-7 and the f-block rows, each cell the atomic number and symbol, coloured by `color_by` block (default; s p d f) or category (alkali metals ... noble gases, lanthanides, actinides) with a legend; `highlight` a list of symbols, names or atomic numbers dims the rest. `trend`: the table as a heat map of `property` radius (van der Waals, pm) | ie (first ionisation energy, kJ/mol; default) | en (Pauling electronegativity) | mass (u) with a colour-bar legend; grey where no value exists. `trend_graph`: the property against Z for `z_from` to `z_to` (default 1 to 54), periods marked by dashed lines, noble gases (violet) and alkali metals (red) labelled. `element`: one `element` card (symbol, name or Z; default Fe) with Z, symbol, name, weight, group, period, block, category, electronegativity, radius, ionisation energy and the configuration. Needs a big drawing area (at least 900 by 520 px; the default 16 by 9 m world is too small): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, property, colouring or element, a Z range outside 1 to 118 and an option used in a mode that does not take it. Returns the mode and per mode: elements, color_by, highlighted (table); property, unit, min/max with symbols (trend, trend_graph); the element's z, symbol, name, weight, group, period, block, category, config, shorthand (element).", PeriodicArgs, r#"{"id":"pt","mode":"table","color_by":"block","highlight":["Fe"]}"#, chem_periodic)]
}

/// An element given as a symbol, a name or an atomic number.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ElemArg {
    Z(u32),
    Name(String),
}

impl ElemArg {
    pub fn find(&self) -> Result<&'static Element> {
        let q = match self {
            ElemArg::Z(z) => z.to_string(),
            ElemArg::Name(s) => s.clone(),
        };
        ch::find(&q).ok_or_else(|| ToolError(format!("unknown element `{q}` (a symbol such as Fe, a name such as iron, or an atomic number 1 to 118)")))
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PeriodicArgs {
    /// Id prefix (default `pt`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `table` (default), `trend`, `trend_graph` or `element`.
    pub mode: Option<String>,
    /// `block` (default) or `category` (table only).
    pub color_by: Option<String>,
    /// Elements to emphasise, as symbols, names or atomic numbers; the others are dimmed (table only).
    pub highlight: Option<Vec<ElemArg>>,
    /// `radius` | `ie` | `en` | `mass` (trend and trend_graph; default `ie`).
    pub property: Option<String>,
    /// First atomic number of the graph (trend_graph only; default 1).
    pub z_from: Option<u32>,
    /// Last atomic number of the graph (trend_graph only; default 54).
    pub z_to: Option<u32>,
    /// The element of the card (element only; default Fe).
    pub element: Option<ElemArg>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

pub(super) fn block_color(b: char) -> &'static str {
    match b {
        's' => "#d9534f",
        'p' => "#e0a030",
        'd' => "#3f7fd0",
        _ => "#9d64d0",
    }
}

pub(super) fn category_color(c: Category) -> &'static str {
    match c {
        Category::AlkaliMetal => "#d9534f",
        Category::AlkalineEarth => "#e8923a",
        Category::TransitionMetal => "#3f7fd0",
        Category::PostTransition => "#5f8f9e",
        Category::Metalloid => "#a3a83a",
        Category::Nonmetal => "#3fae6a",
        Category::Halogen => "#27b7c8",
        Category::NobleGas => "#8c64d0",
        Category::Lanthanide => "#d263a8",
        Category::Actinide => "#9a5a3a",
    }
}

const HEAT: [&str; 5] = ["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"];

/// Geometry of the 18-column grid inside a card.
struct Grid {
    x0: f64,
    top: f64,
    px: f64,
    py: f64,
}
impl Grid {
    fn new(cd: &Card) -> Grid {
        let (x0, top) = (14.0 + 8.0 + 26.0, cd.h() - 14.0 - 10.0 - 24.0);
        let px = (cd.w() - x0 - 14.0 - 8.0) / 18.0;
        let py = (top - 14.0 - 8.0) / 9.45;
        Grid { x0, top, px, py }
    }
    /// Bottom-left corner of the cell in column `col`, row `row` (1-based); the f-block rows sit a gap lower.
    fn cell(&self, col: u8, row: u8) -> (f64, f64) {
        let gap = if row >= 8 { 0.45 } else { 0.0 };
        (self.x0 + (col as f64 - 1.0) * self.px, self.top - (row as f64 + gap) * self.py)
    }
}

fn chem_periodic(s: &mut Session, a: PeriodicArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "pt".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "table".into()).to_lowercase();
    if !["table", "trend", "trend_graph", "element"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`table`, `trend`, `trend_graph` or `element`)")));
    }
    let only = |given: bool, name: &str, modes: &[&str]| -> Result<()> {
        if given && !modes.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", modes.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.color_by.is_some(), "color_by", &["table"])?;
    only(a.highlight.is_some(), "highlight", &["table"])?;
    only(a.property.is_some(), "property", &["trend", "trend_graph"])?;
    only(a.z_from.is_some(), "z_from", &["trend_graph"])?;
    only(a.z_to.is_some(), "z_to", &["trend_graph"])?;
    only(a.element.is_some(), "element", &["element"])?;
    let color_by = a.color_by.clone().unwrap_or_else(|| "block".into()).to_lowercase();
    if !["block", "category"].contains(&color_by.as_str()) {
        return Err(ToolError(format!("unknown color_by `{color_by}` (`block` or `category`)")));
    }
    let pname = a.property.clone().unwrap_or_else(|| "ie".into());
    let prop = Prop::parse(&pname).ok_or_else(|| ToolError(format!("unknown property `{pname}` (`radius`, `ie`, `en` or `mass`)")))?;
    let (z0, z1) = (a.z_from.unwrap_or(1), a.z_to.unwrap_or(54));
    if z0 < 1 || z1 > 118 || z1 < z0 + 4 {
        return Err(ToolError("the graph needs 1 <= z_from and z_to <= 118 with at least 5 elements between them".into()));
    }
    let hl: Vec<&'static Element> = match &a.highlight {
        Some(v) => v.iter().map(|e| e.find()).collect::<Result<_>>()?,
        None => vec![],
    };
    let el = match &a.element {
        Some(e) => e.find()?,
        None => ch::find("Fe").unwrap(),
    };
    let mut data = json!({"mode": mode});
    match mode.as_str() {
        "table" => {
            data["elements"] = json!(ELEMENTS.len());
            data["color_by"] = json!(color_by);
            data["highlighted"] = json!(hl.iter().map(|e| e.symbol).collect::<Vec<_>>());
            data["positions"] = json!(hl.iter().map(|e| (e.symbol.to_string(), json!(ch::table_pos(e)))).collect::<serde_json::Map<_, _>>());
        }
        "trend" | "trend_graph" => {
            let rng: Vec<&Element> = if mode == "trend" { ELEMENTS.iter().collect() } else { ELEMENTS[(z0 as usize - 1)..z1 as usize].iter().collect() };
            let vals: Vec<(&Element, f64)> = rng.iter().filter_map(|e| prop.value(e).map(|v| (*e, v))).collect();
            if vals.len() < 3 {
                return Err(ToolError(format!("there is no {} data for most of Z = {z0} to {z1} (none is known above Z = 99)", prop.name())));
            }
            let hi = vals.iter().fold(vals[0], |m, &x| if x.1 > m.1 { x } else { m });
            let lo = vals.iter().fold(vals[0], |m, &x| if x.1 < m.1 { x } else { m });
            data["property"] = json!(pname.to_lowercase());
            data["unit"] = json!(prop.unit());
            data["max"] = json!({"symbol": hi.0.symbol, "z": hi.0.z, "value": hi.1});
            data["min"] = json!({"symbol": lo.0.symbol, "z": lo.0.z, "value": lo.1});
            data["with_data"] = json!(vals.len());
            if mode == "trend_graph" {
                data["z_from"] = json!(z0);
                data["z_to"] = json!(z1);
            }
        }
        _ => {
            let sh = config::ground(el.z as u32).unwrap();
            data["z"] = json!(el.z);
            data["symbol"] = json!(el.symbol);
            data["name"] = json!(el.name);
            data["weight"] = json!(el.weight);
            data["group"] = json!(el.group);
            data["period"] = json!(el.period);
            data["block"] = json!(el.block.to_string());
            data["category"] = json!(el.category.label());
            data["config"] = json!(config::full_string(&sh));
            data["shorthand"] = json!(config::shorthand_string(&sh));
            data["en"] = json!(el.en);
            data["radius_pm"] = json!(el.radius_pm);
            data["ie_kj_per_mol"] = json!(el.ie_kj);
        }
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let min = match mode.as_str() {
            "trend_graph" => (800.0, 480.0),
            _ => (900.0, 520.0),
        };
        let su = setup(d, &cm, min)?;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let t = su.start;
        match mode.as_str() {
            "table" | "trend" => {
                let cd = su.one();
                card(&mut c, d, &su, "main", &cd)?;
                table(&mut c, d, &cd, &su, &mode, &color_by, prop, &hl)?;
            }
            "trend_graph" => {
                let cd = su.one();
                card(&mut c, d, &su, "main", &cd)?;
                graph(&mut c, d, &cd, t, prop, z0, z1)?;
            }
            _ => {
                let (l, r) = su.cards(0.62);
                card(&mut c, d, &su, "tile", &l)?;
                card(&mut c, d, &su, "info", &r)?;
                element_card(&mut c, d, &l, &r, t, el)?;
            }
        }
        created = finish(d, &c, &su, a.fade_out.unwrap_or(false), &mut data);
        Ok(())
    })?;
    let summary = match mode.as_str() {
        "table" => format!("Periodic table `{id}`: 118 elements coloured by {color_by}"),
        "trend" => format!("Periodic trend `{id}`: {} heat map", prop.name()),
        "trend_graph" => format!("Trend graph `{id}`: {} for Z = {z0} to {z1}", prop.name()),
        _ => format!("Element card `{id}`: {} ({})", el.name, el.symbol),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}

#[allow(clippy::too_many_arguments)]
fn table(c: &mut Ctx, d: &mut Doc, cd: &Card, su: &Setup, mode: &str, color_by: &str, prop: Prop, hl: &[&'static Element]) -> Result<()> {
    let t = su.start;
    let g = Grid::new(cd);
    let (cw, chh) = (g.px - 3.0, g.py - 3.0);
    let heat = mode == "trend";
    let (vmin, vmax) = prop.range();
    let dim = !hl.is_empty();
    let fills: Vec<String> = ELEMENTS
        .iter()
        .map(|e| {
            if heat {
                match prop.value(e) {
                    Some(v) => ramp(&HEAT, (v - vmin) / (vmax - vmin)),
                    None => "#2a3550".into(),
                }
            } else if color_by == "block" {
                block_color(e.block).into()
            } else {
                category_color(e.category).into()
            }
        })
        .collect();
    let on = |e: &Element| !dim || hl.iter().any(|h| h.z == e.z);
    // tiles first (so a shadow never lands on a neighbour's text), then the text
    for (e, fill) in ELEMENTS.iter().zip(&fills) {
        let (col, row) = ch::table_pos(e);
        let (x, y) = g.cell(col, row);
        let pid = poly(c, d, cd, &format!("c{}", e.z), x + 1.5, y + 1.5, x + 1.5 + cw, y + 1.5 + chh, fill, if on(e) { 0.95 } else { 0.2 }, if dim && on(e) { "#ffffff" } else { "#0b1224" }, if dim && on(e) { 4.0 } else { 1.0 }, t)?;
        if su.look && on(e) {
            raise(d, &pid, fill);
        }
    }
    for (e, fill) in ELEMENTS.iter().zip(&fills) {
        let (col, row) = ch::table_pos(e);
        let (x, y) = g.cell(col, row);
        let (cx, ink_c) = (x + 1.5 + cw / 2.0, if on(e) { ink(fill) } else { C_DIM });
        if heat {
            txt(c, d, cd, &format!("s{}", e.z), e.symbol, cx, y + 1.5 + chh * 0.70, 21.0, ink_c, "center", t)?;
            let val = prop.value(e).map(|v| prop.show(v)).unwrap_or_else(|| "–".into());
            txt(c, d, cd, &format!("v{}", e.z), &val, cx, y + 1.5 + chh * 0.28, 20.0, ink_c, "center", t)?;
        } else {
            txt(c, d, cd, &format!("z{}", e.z), &e.z.to_string(), x + 6.0, y + 1.5 + chh - 13.0, 20.0, ink_c, "left", t)?;
            txt(c, d, cd, &format!("s{}", e.z), e.symbol, cx, y + 1.5 + chh * 0.34, 28.0, ink_c, "center", t)?;
        }
    }
    // group numbers above the columns, period numbers beside the rows
    for col in 1..=18u8 {
        let (x, _) = g.cell(col, 1);
        txt(c, d, cd, &format!("g{col}"), &col.to_string(), x + g.px / 2.0, g.top + 14.0, 20.0, C_DIM, "center", t)?;
    }
    for row in 1..=7u8 {
        let (_, y) = g.cell(1, row);
        txt(c, d, cd, &format!("p{row}"), &row.to_string(), g.x0 - 14.0, y + g.py / 2.0, 20.0, C_DIM, "center", t)?;
    }
    for (row, text) in [(8u8, "La–Yb"), (9, "Ac–No")] {
        let (x, y) = g.cell(1, row);
        txt(c, d, cd, &format!("f{row}"), text, x + g.px, y + g.py / 2.0, 20.0, C_DIM, "center", t)?;
    }
    // title and legend sit in the empty block above groups 3 to 12
    let (lx, ly) = g.cell(3, 1);
    let head = if heat { format!("Periodic trend: {}", prop.name()) } else { "The periodic table".to_string() };
    txt(c, d, cd, "title", &head, lx + 4.0, ly + g.py * 0.66, 28.0, "#e8eaed", "left", t)?;
    let sub = if heat { if prop.unit().is_empty() { "colour: the value in each cell".to_string() } else { format!("colour and number: {}", prop.unit()) } } else if color_by == "block" { "coloured by block".to_string() } else { "coloured by category".to_string() };
    if heat {
        txt(c, d, cd, "sub", &sub, lx + 4.0, ly + g.py * 0.18, 20.0, C_DIM, "left", t)?;
    } else {
        txt(c, d, cd, "sub", &sub, lx + 4.0, ly + g.py * 0.2, 20.0, C_DIM, "left", t)?;
    }
    let ytop = if heat { ly } else { ly - 10.0 };
    if heat {
        let (bx, bw, by) = (lx + 6.0, 5.0 * g.px, ytop - 30.0);
        let steps = 40;
        for i in 0..steps {
            let f = i as f64 / steps as f64;
            poly(c, d, cd, &format!("bar{i}"), bx + bw * f, by, bx + bw * (f + 1.0 / steps as f64) + 0.6, by + 22.0, &ramp(&HEAT, f + 0.5 / steps as f64), 1.0, "#00000000", 0.0, t)?;
        }
        txt(c, d, cd, "lo", &prop.show(vmin), bx, by - 18.0, 20.0, "#e8eaed", "left", t)?;
        txt(c, d, cd, "hi", &prop.show(vmax), bx + bw, by - 18.0, 20.0, "#e8eaed", "right", t)?;
        poly(c, d, cd, "nodata", bx + bw + 30.0, by, bx + bw + 52.0, by + 22.0, "#2a3550", 1.0, "#0b1224", 1.0, t)?;
        txt(c, d, cd, "nodata_l", "no data", bx + bw + 60.0, by + 11.0, 20.0, "#e8eaed", "left", t)?;
    } else if color_by == "block" {
        for (i, (b, name)) in [('s', "s-block"), ('p', "p-block"), ('d', "d-block"), ('f', "f-block")].into_iter().enumerate() {
            let (x, y) = (lx + 6.0 + (i % 2) as f64 * 5.0 * g.px / 1.0, ytop - 26.0 - (i / 2) as f64 * 30.0);
            poly(c, d, cd, &format!("lg{i}"), x, y - 11.0, x + 28.0, y + 11.0, block_color(b), 1.0, "#0b1224", 1.0, t)?;
            txt(c, d, cd, &format!("lgl{i}"), name, x + 38.0, y, 20.0, "#e8eaed", "left", t)?;
        }
    } else {
        for (i, k) in Category::ALL.iter().enumerate() {
            let (x, y) = (lx + 6.0 + (i / 5) as f64 * 5.0 * g.px, ytop - 10.0 - (i % 5) as f64 * 22.0);
            poly(c, d, cd, &format!("lg{i}"), x, y - 9.0, x + 24.0, y + 9.0, category_color(*k), 1.0, "#0b1224", 1.0, t)?;
            txt(c, d, cd, &format!("lgl{i}"), k.label(), x + 34.0, y, 20.0, "#e8eaed", "left", t)?;
        }
    }
    Ok(())
}

fn tick(v: f64, step: f64) -> String {
    if step >= 1.0 || v == 0.0 {
        format!("{v:.0}")
    } else if step >= 0.1 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

fn nice_ceiling(v: f64) -> (f64, f64) {
    let step = nice_step(v / 5.0);
    ((v / step).ceil() * step, step)
}

#[allow(clippy::too_many_arguments)]
fn graph(c: &mut Ctx, d: &mut Doc, cd: &Card, t: f64, prop: Prop, z0: u32, z1: u32) -> Result<()> {
    let rng = &ELEMENTS[(z0 as usize - 1)..z1 as usize];
    let vals: Vec<(&Element, f64)> = rng.iter().filter_map(|e| prop.value(e).map(|v| (e, v))).collect();
    let vmax = vals.iter().map(|x| x.1).fold(0.0, f64::max);
    let (ymax, step) = nice_ceiling(vmax * 1.12);
    let (px0, px1, py0, py1) = (112.0, cd.w() - 40.0, 100.0, cd.h() - 124.0);
    let (xa, xb) = (z0 as f64 - 1.0, z1 as f64 + 1.0);
    let fx = |z: f64| px0 + (px1 - px0) * (z - xa) / (xb - xa);
    let fy = |v: f64| py0 + (py1 - py0) * v / ymax;
    let unit = if prop.unit().is_empty() { String::new() } else { format!(" ({})", prop.unit()) };
    title(c, d, cd, "title", &format!("Trend in {}", prop.name()), t)?;
    txt(c, d, cd, "sub", &format!("{}{}, Z = {z0} to {z1}", prop.name(), unit), 28.0, cd.h() - 74.0, 20.0, C_DIM, "left", t)?;
    // axes, ticks
    line(c, d, cd, "ax_x", &[(px0, py0), (px1 + 8.0, py0)], "#9fb0c8", 3.0, false, t)?;
    line(c, d, cd, "ax_y", &[(px0, py0), (px0, py1 + 4.0)], "#9fb0c8", 3.0, false, t)?;
    let mut k = 0;
    while k as f64 * step <= ymax + 1e-9 {
        let v = k as f64 * step;
        line(c, d, cd, &format!("yt{k}"), &[(px0 - 7.0, fy(v)), (px0, fy(v))], "#9fb0c8", 2.0, false, t)?;
        if k > 0 {
            line(c, d, cd, &format!("yg{k}"), &[(px0, fy(v)), (px1, fy(v))], "#26324d", 1.0, false, t)?;
        }
        txt(c, d, cd, &format!("yl{k}"), &tick(v, step), px0 - 14.0, fy(v), 20.0, C_DIM, "right", t)?;
        k += 1;
    }
    let xs = if z1 - z0 > 70 { 20 } else if z1 - z0 > 30 { 10 } else { 5 };
    let mut zt = z0.div_ceil(xs) * xs;
    while zt <= z1 {
        line(c, d, cd, &format!("xt{zt}"), &[(fx(zt as f64), py0 - 7.0), (fx(zt as f64), py0)], "#9fb0c8", 2.0, false, t)?;
        txt(c, d, cd, &format!("xl{zt}"), &zt.to_string(), fx(zt as f64), py0 - 24.0, 20.0, C_DIM, "center", t)?;
        zt += xs;
    }
    txt(c, d, cd, "xn", "atomic number Z", (px0 + px1) / 2.0, py0 - 60.0, 20.0, "#e8eaed", "center", t)?;
    // period boundaries after each noble gas, with the period names between
    let ends = [0u32, 2, 10, 18, 36, 54, 86, 118];
    let band = |p: usize| (ends[p - 1].max(z0 - 1) as f64 + 0.5, (ends[p] as f64 + 0.5).min(z1 as f64 + 0.5));
    let long_ok = (1..=7).filter(|&p| ends[p] >= z0 && ends[p - 1] < z1).all(|p| {
        let (a, b) = band(p);
        fx(b) - fx(a) > tw("Period 7", 20.0) + 10.0
    });
    for p in 1..=7usize {
        if ends[p] < z0 || ends[p - 1] >= z1 {
            continue;
        }
        let (a, b) = band(p);
        if ends[p] < z1 {
            line(c, d, cd, &format!("pd{p}"), &[(fx(ends[p] as f64 + 0.5), py0), (fx(ends[p] as f64 + 0.5), py1)], "#4a5a7e", 1.5, true, t)?;
        }
        let name = if long_ok { format!("Period {p}") } else { p.to_string() };
        txt(c, d, cd, &format!("pn{p}"), &name, (fx(a) + fx(b)) / 2.0, py1 - 4.0, 20.0, "#9fb0c8", "center", t)?;
    }
    // the curve, broken at gaps and between periods
    let mut run: Vec<(f64, f64)> = vec![];
    let mut seg_i = 0;
    for z in z0..=z1 {
        let e = &ELEMENTS[z as usize - 1];
        let brk = ends.contains(&(z - 1)) && z > z0;
        let v = prop.value(e);
        if (brk || v.is_none()) && run.len() >= 2 {
            line(c, d, cd, &format!("cv{seg_i}"), &run, "#9fb0c8", 3.0, false, t)?;
            seg_i += 1;
        }
        if brk || v.is_none() {
            run.clear();
        }
        if let Some(v) = v {
            run.push((fx(z as f64), fy(v)));
        }
    }
    if run.len() >= 2 {
        line(c, d, cd, &format!("cv{seg_i}"), &run, "#9fb0c8", 3.0, false, t)?;
    }
    for (e, v) in &vals {
        let special = e.category == Category::NobleGas || e.category == Category::AlkaliMetal;
        dot(c, d, cd, &format!("pt{}", e.z), fx(e.z as f64), fy(*v), if special { 7.0 } else { 4.5 }, category_color(e.category), t)?;
    }
    // labels for the noble gases and alkali metals, on the empty side of the curve
    let at = |z: i64| -> Option<f64> { if z >= z0 as i64 && z <= z1 as i64 { prop.value(&ELEMENTS[z as usize - 1]) } else { None } };
    for (e, v) in vals.iter().filter(|x| x.0.category == Category::NobleGas || x.0.category == Category::AlkaliMetal) {
        let (pv, nv) = (at(e.z as i64 - 1), at(e.z as i64 + 1));
        let (dx, dy) = match (pv, nv) {
            (Some(p), Some(n)) if p < *v && n < *v => (0.0, 24.0),
            (Some(p), Some(n)) if p > *v && n > *v => (0.0, -24.0),
            // along a slope the noble gas takes the side of the element before it and the alkali metal the side after it
            (Some(p), Some(n)) if p < *v && n > *v => if e.category == Category::NobleGas { (-24.0, 24.0) } else { (24.0, -24.0) },
            (Some(p), Some(n)) if p > *v && n < *v => if e.category == Category::NobleGas { (-24.0, -24.0) } else { (24.0, 24.0) },
            (_, Some(n)) if n < *v => (0.0, 24.0),
            (_, Some(_)) => (0.0, -24.0),
            _ => (0.0, 24.0),
        };
        let col = category_color(e.category);
        let w = tw(e.symbol, 20.0) + 12.0;
        let (lx, mut ly) = (fx(e.z as f64) + dx, fy(*v) + dy);
        // never sit on the x axis: flip above the point
        if ly - 15.0 < py0 + 4.0 {
            ly = fy(*v) + 24.0;
        }
        poly(c, d, cd, &format!("lb{}", e.z), lx - w / 2.0, ly - 13.0, lx + w / 2.0, ly + 13.0, C_BG, 0.95, col, 1.5, t)?;
        txt(c, d, cd, &format!("lt{}", e.z), e.symbol, lx, ly, 20.0, col, "center", t)?;
    }
    // key and extremes
    let (hi, lo) = (vals.iter().fold(vals[0], |m, &x| if x.1 > m.1 { x } else { m }), vals.iter().fold(vals[0], |m, &x| if x.1 < m.1 { x } else { m }));
    let u = if prop.unit().is_empty() { String::new() } else { format!(" {}", prop.unit()) };
    txt(c, d, cd, "ext", &format!("highest {} {}{u}, lowest {} {}{u}", hi.0.symbol, prop.show(hi.1), lo.0.symbol, prop.show(lo.1)), px1, cd.h() - 74.0, 20.0, "#e8eaed", "right", t)?;
    let kx = px1 - tw("alkali metals", 20.0) - 34.0;
    dot(c, d, cd, "key_a", kx, cd.h() - 40.0, 7.0, category_color(Category::AlkaliMetal), t)?;
    txt(c, d, cd, "key_at", "alkali metals", kx + 16.0, cd.h() - 40.0, 20.0, category_color(Category::AlkaliMetal), "left", t)?;
    let kx2 = kx - tw("noble gases", 20.0) - 52.0;
    dot(c, d, cd, "key_n", kx2, cd.h() - 40.0, 7.0, category_color(Category::NobleGas), t)?;
    txt(c, d, cd, "key_nt", "noble gases", kx2 + 16.0, cd.h() - 40.0, 20.0, category_color(Category::NobleGas), "left", t)?;
    Ok(())
}

fn element_card(c: &mut Ctx, d: &mut Doc, l: &Card, r: &Card, t: f64, e: &'static Element) -> Result<()> {
    let fill = category_color(e.category);
    let ic = ink(fill);
    let side = (l.w() - 80.0).min(l.h() - 120.0).min(360.0);
    let (x0, y0) = ((l.w() - side) / 2.0, (l.h() - side) / 2.0 - 8.0);
    let pid = poly(c, d, l, "big", x0, y0, x0 + side, y0 + side, fill, 0.95, "#ffffff", 2.0, t)?;
    raise(d, &pid, fill);
    txt(c, d, l, "z", &e.z.to_string(), x0 + 18.0, y0 + side - 28.0, 30.0, ic, "left", t)?;
    txt(c, d, l, "sym", e.symbol, x0 + side / 2.0, y0 + side * 0.56, (side * 0.38).min(140.0), ic, "center", t)?;
    txt(c, d, l, "name", e.name, x0 + side / 2.0, y0 + side * 0.24, 32.0, ic, "center", t)?;
    txt(c, d, l, "wt", &trim_w(e.weight), x0 + side / 2.0, y0 + side * 0.10, 24.0, ic, "center", t)?;
    title(c, d, l, "title", "Element card", t)?;
    title(c, d, r, "rtitle", "Properties", t)?;
    let sh = config::ground(e.z as u32).unwrap();
    let ev = |v: Option<f64>, f: &dyn Fn(f64) -> String| v.map(f).unwrap_or_else(|| "not defined".into());
    let rows: Vec<(&str, String)> = vec![
        ("atomic number", e.z.to_string()),
        ("atomic weight", format!("{} u", trim_w(e.weight))),
        ("group", e.group.map(|g| g.to_string()).unwrap_or_else(|| "f-block (no group)".into())),
        ("period", e.period.to_string()),
        ("block", format!("{}-block", e.block)),
        ("category", e.category.label().to_lowercase()),
        ("electronegativity", ev(e.en, &|v| format!("{v:.2} (Pauling)"))),
        ("radius", ev(e.radius_pm, &|v| format!("{v:.0} pm (van der Waals)"))),
        ("1st ionisation", ev(e.ie_kj, &|v| format!("{v:.0} kJ/mol"))),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = r.h() - 96.0 - 38.0 * i as f64;
        txt(c, d, r, &format!("k{i}"), k, 28.0, y, 22.0, C_DIM, "left", t)?;
        txt(c, d, r, &format!("v{i}"), v, r.w() - 28.0, y, 22.0, "#e8eaed", "right", t)?;
    }
    let ygap = r.h() - 96.0 - 38.0 * rows.len() as f64 - 14.0;
    txt(c, d, r, "cfg_k", "ground-state configuration", 28.0, ygap, 22.0, C_DIM, "left", t)?;
    let tex = shorthand_tex(&sh);
    let size = (34.0f64).min((r.w() - 56.0) / math_width(&tex, 1.0));
    math(c, d, r, "cfg", &tex, 28.0, ygap - 44.0, size, "#ffd166", "left", t)?;
    Ok(())
}

fn trim_w(w: f64) -> String {
    let s = format!("{w:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// TeX of a configuration with superscript counts, `[Ar]` core first.
pub(super) fn shorthand_tex(sh: &[config::Shell]) -> String {
    let (core, rest) = config::shorthand(sh);
    let body = |v: &[config::Shell]| v.iter().map(|s| format!("{}\\mathrm{{{}}}^{{{}}}", s.n, config::letter(s.l), s.occ)).collect::<Vec<_>>().join("\\,");
    match core {
        Some(c) if rest.is_empty() => format!("[\\mathrm{{{c}}}]"),
        Some(c) => format!("[\\mathrm{{{c}}}]\\,{}", body(&rest)),
        None => body(sh),
    }
}

pub(super) fn full_tex(sh: &[config::Shell]) -> String {
    sh.iter().map(|s| format!("{}\\mathrm{{{}}}^{{{}}}", s.n, config::letter(s.l), s.occ)).collect::<Vec<_>>().join("\\,")
}
