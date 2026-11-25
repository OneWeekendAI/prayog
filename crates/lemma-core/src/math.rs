//! The `math` object: typeset TeX (via `lemma-typeset`) turned into `Item::Shape`s.
use crate::display::{write_path, Item, PathSeg};
use lemma_typeset::{Layout, NodeId, PathCmd, ShapeKind};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

type Cache = HashMap<(String, bool), Result<Rc<Layout>, String>>;

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(HashMap::new());
}

/// Typeset `tex`, cached by `(tex, display)` so frames do not re-typeset. The error carries
/// the position of the problem.
pub fn layout(tex: &str, display: bool) -> Result<Rc<Layout>, String> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(hit) = c.get(&(tex.to_string(), display)) {
            return hit.clone();
        }
        if c.len() > 512 {
            c.clear();
        }
        let r = lemma_typeset::typeset(tex, display).map(Rc::new).map_err(|e| e.to_string());
        c.insert((tex.to_string(), display), r.clone());
        r
    })
}

/// Validation message for a `math` object's `tex`: `Err` explains what failed and where.
pub fn check(tex: &str) -> Result<(), String> {
    layout(tex, true).map(|_| ())
}

/// Colour per node from `node_colors`: keys are `\id{label}` labels or numeric node ids; the
/// colour applies to the node and all its descendants.
fn node_colour_map(lay: &Layout, node_colors: &BTreeMap<String, String>) -> HashMap<NodeId, String> {
    let mut m = HashMap::new();
    for (key, col) in node_colors {
        let id = key
            .parse::<u32>()
            .ok()
            .map(NodeId)
            .filter(|id| lay.ast.contains(*id))
            .or_else(|| lay.ast.find_label(key));
        let Some(id) = id else { continue };
        m.insert(id, col.clone());
        for d in lay.ast.descendants(id) {
            m.insert(d, col.clone());
        }
    }
    m
}

/// Left x of the layout for an anchor and alignment (scene px).
fn left_x(anchor_x: f32, width: f32, align: &str) -> f32 {
    match align {
        "center" => anchor_x - width / 2.0,
        "right" => anchor_x - width,
        _ => anchor_x,
    }
}

/// Placement of a math object: `anchor` is the baseline point selected by `align`.
pub struct Place<'a> {
    pub anchor: [f32; 2],
    pub size: f32,
    pub align: &'a str,
}

fn shape_path(kind: &ShapeKind, x0: f32, y0: f32, s: f32) -> String {
    let mp = |p: [f32; 2]| [x0 + p[0] * s, y0 + p[1] * s];
    let segs: Vec<PathSeg> = match kind {
        ShapeKind::Rule { x, y, w, h } => vec![
            PathSeg::Move(mp([*x, *y])),
            PathSeg::Line(mp([x + w, *y])),
            PathSeg::Line(mp([x + w, y + h])),
            PathSeg::Line(mp([*x, y + h])),
            PathSeg::Close,
        ],
        ShapeKind::Glyph { path, .. } => path
            .iter()
            .map(|c| match *c {
                PathCmd::Move(p) => PathSeg::Move(mp(p)),
                PathCmd::Line(p) => PathSeg::Line(mp(p)),
                PathCmd::Quad(a, b) => PathSeg::Quad(mp(a), mp(b)),
                PathCmd::Cubic(a, b, c) => PathSeg::Cubic(mp(a), mp(b), mp(c)),
                PathCmd::Close => PathSeg::Close,
            })
            .collect(),
    };
    write_path(&segs)
}

/// Shape items for a layout, in layout (reading) order. `reveal` in 0..=1 shows the first
/// `ceil(n * reveal)` shapes. Colour: `node_colors`, then the TeX `\color`, then `base`.
pub fn items(lay: &Layout, place: &Place, base: &str, node_colors: &BTreeMap<String, String>, opacity: f32, reveal: f64) -> Vec<Item> {
    let n = lay.shapes.len();
    let k = if reveal >= 1.0 { n } else { ((n as f64 * reveal.max(0.0)).ceil() as usize).min(n) };
    let x0 = left_x(place.anchor[0], lay.width * place.size, place.align);
    let colours = node_colour_map(lay, node_colors);
    lay.shapes
        .iter()
        .take(k)
        .map(|sh| Item::Shape {
            id: String::new(),
            node: sh.node.0,
            d: shape_path(&sh.kind, x0, place.anchor[1], place.size),
            fill: colours.get(&sh.node).cloned().or_else(|| sh.color.clone()).unwrap_or_else(|| base.to_string()),
            opacity,
        })
        .collect()
}

/// Ink bounding box `[x0, y0, x1, y1]` (scene px) of a laid-out math string.
pub fn layout_bbox(lay: &Layout, place: &Place) -> Option<[f32; 4]> {
    let x0 = left_x(place.anchor[0], lay.width * place.size, place.align);
    let mut b: Option<[f32; 4]> = None;
    for sh in &lay.shapes {
        let bb = sh.bbox;
        let (ax, ay, bx, by) = (x0 + bb[0] * place.size, place.anchor[1] + bb[1] * place.size, x0 + bb[2] * place.size, place.anchor[1] + bb[3] * place.size);
        b = Some(match b {
            None => [ax, ay, bx, by],
            Some(v) => [v[0].min(ax), v[1].min(ay), v[2].max(bx), v[3].max(by)],
        });
    }
    b
}
