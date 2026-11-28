//! The `math` object: typeset TeX (via `prayog-typeset`) turned into `Item::Shape`s.
use crate::display::{write_path, Item, PathSeg};
use prayog_typeset::{Layout, NodeId, PathCmd, ShapeKind};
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
        let r = prayog_typeset::typeset(tex, display).map(Rc::new).map_err(|e| e.to_string());
        c.insert((tex.to_string(), display), r.clone());
        r
    })
}

/// Validation message for a `math` object's `tex`: `Err` explains what failed and where.
pub fn check(tex: &str) -> Result<(), String> {
    layout(tex, true).map(|_| ())
}

/// Node ids (with all descendants) named by `parts`: `\id` labels or numeric node ids. Unknown names are skipped.
pub fn resolve_parts(lay: &Layout, parts: &[String]) -> Vec<NodeId> {
    let mut out = Vec::new();
    for key in parts {
        let id = key.parse::<u32>().ok().map(NodeId).filter(|id| lay.ast.contains(*id)).or_else(|| lay.ast.find_label(key));
        if let Some(id) = id {
            out.push(id);
            out.extend(lay.ast.descendants(id));
        }
    }
    out
}

/// Every `\id{label}` label in the layout, in reading order.
pub fn labels(lay: &Layout) -> Vec<String> {
    lay.ast.nodes.iter().filter_map(|n| n.label.clone()).collect()
}

/// Does `key` name a node (label or numeric id)?
pub fn has_part(lay: &Layout, key: &str) -> bool {
    key.parse::<u32>().ok().is_some_and(|n| lay.ast.contains(NodeId(n))) || lay.ast.find_label(key).is_some()
}

/// Horizontal position (em, from the layout origin) of the first glyph `ch` that sits at the
/// top level of the formula (not inside a fraction, script, root or delimiters). Used to line
/// up several equations on `=`.
pub fn top_level_x(lay: &Layout, ch: char) -> Option<f32> {
    top_level_shape(lay, ch).map(|i| lay.shapes[i].bbox[0])
}

/// Index (in reading order, the same as the emitted `Item::Shape`s) of the first top-level glyph `ch`.
pub fn top_level_shape(lay: &Layout, ch: char) -> Option<usize> {
    use prayog_typeset::NodeKind;
    lay.shapes.iter().position(|sh| {
        matches!(&sh.kind, ShapeKind::Glyph { ch: c, .. } if *c == ch)
            && lay.ast.ancestors(sh.node).iter().all(|a| matches!(lay.ast.node(*a).kind, NodeKind::Row | NodeKind::Group))
    })
}

/// Left edge (em) of whatever follows the first top-level glyph `ch` (the column a continuation line aligns to).
pub fn top_level_after_x(lay: &Layout, ch: char) -> Option<f32> {
    let i = top_level_shape(lay, ch)?;
    Some(match lay.shapes.get(i + 1) {
        Some(next) => next.bbox[0],
        None => lay.shapes[i].bbox[2] + 5.0 / 18.0,
    })
}

/// The glyph a user-written alignment symbol (`=`, `\\le`, `&lt;`) typesets to.
pub fn glyph_of(tex: &str) -> Option<char> {
    let lay = layout(tex, true).ok()?;
    lay.shapes.iter().find_map(|s| if let ShapeKind::Glyph { ch, .. } = &s.kind { Some(*ch) } else { None })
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

/// Theme colour roles (the default palette), usable as `\color{accent}` inside TeX.
pub const ROLES: [(&str, &str); 12] = [
    ("primary", "#e8eaed"),
    ("accent", "#ffd166"),
    ("warn", "#ff8a65"),
    ("muted", "#c9ced6"),
    ("good", "#81c784"),
    ("bad", "#ef5350"),
    ("a", "#58c4dd"),
    ("b", "#81c784"),
    ("c", "#ffb74d"),
    ("d", "#ba68c8"),
    ("e", "#4fc3f7"),
    ("f", "#f06292"),
];

const NAMED: [(&str, &str); 16] = [
    ("white", "#ffffff"),
    ("black", "#000000"),
    ("red", "#ff0000"),
    ("green", "#00ff00"),
    ("blue", "#0000ff"),
    ("yellow", "#ffff00"),
    ("cyan", "#00ffff"),
    ("magenta", "#ff00ff"),
    ("orange", "#ffa500"),
    ("purple", "#800080"),
    ("pink", "#ffc0cb"),
    ("brown", "#a52a2a"),
    ("gray", "#808080"),
    ("grey", "#808080"),
    ("teal", "#008080"),
    ("lime", "#00ff00"),
];

/// A `\color` argument as a hex colour: theme role, named colour, or hex (`#rgb`, `#rrggbb`, `rrggbb`); anything else is kept as is.
pub fn resolve_colour(name: &str, palette: &BTreeMap<String, String>) -> String {
    let n = name.trim();
    let l = n.to_lowercase();
    if let Some(h) = palette.get(&l) {
        return h.clone();
    }
    if let Some((_, h)) = ROLES.iter().chain(NAMED.iter()).find(|(k, _)| *k == l) {
        return h.to_string();
    }
    if matches!(l.len(), 3 | 6 | 8) && l.chars().all(|c| c.is_ascii_hexdigit()) && !n.starts_with('#') {
        return format!("#{l}");
    }
    n.to_string()
}

/// Left x of the layout for an anchor and alignment (scene px).
pub fn left_x(anchor_x: f32, width: f32, align: &str) -> f32 {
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
    shape_path_aff(kind, [x0, y0], [s, s])
}

/// Path data of a shape mapped by `p -> [o.0 + p.x * k.0, o.1 + p.y * k.1]` (layout em to scene px).
pub fn shape_path_aff(kind: &ShapeKind, o: [f32; 2], k: [f32; 2]) -> String {
    let mp = |p: [f32; 2]| [o[0] + p[0] * k[0], o[1] + p[1] * k[1]];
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

/// How a partial reveal shows a math object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reveal {
    /// Shape by shape in reading order.
    Glyph,
    /// Whole top-level terms (an atom, a whole fraction, a word of `\text`) in reading order.
    Term,
    /// Terms fade in one after another.
    Fade,
    /// Short TeX (up to [`AUTO_GLYPHS`] shapes): as `Glyph`. Wider TeX: chunks of whole terms (at least
    /// [`AUTO_CHUNK`] shapes each, so no lone delimiter or glyph) that fade in with overlap.
    Auto,
}

/// Auto reveal keeps the glyph-by-glyph write up to this many shapes.
pub const AUTO_GLYPHS: usize = 6;
/// Smallest chunk (shapes) of an auto reveal on wide TeX.
pub const AUTO_CHUNK: usize = 3;

/// Chunk index per shape for the auto reveal: consecutive terms are merged until a chunk holds [`AUTO_CHUNK`] shapes;
/// a short tail joins the previous chunk.
pub fn auto_chunks(lay: &Layout) -> Vec<usize> {
    let g = term_groups(lay);
    let mut out = Vec::with_capacity(g.len());
    let (mut chunk, mut size, mut last) = (0usize, 0usize, None);
    for &j in &g {
        if size >= AUTO_CHUNK && last.is_some_and(|l| l != j) {
            chunk += 1;
            size = 0;
        }
        size += 1;
        last = Some(j);
        out.push(chunk);
    }
    if chunk > 0 && size < AUTO_CHUNK {
        for c in out.iter_mut().filter(|c| **c == chunk) {
            *c -= 1;
        }
    }
    out
}

/// Term index per shape (reading order): consecutive shapes of one top-level atom share an index.
/// Rows, groups and `\left..\right` are looked through; a `\text` run splits at its spaces.
pub fn term_groups(lay: &Layout) -> Vec<usize> {
    use prayog_typeset::NodeKind;
    let ast = &lay.ast;
    let key = |node: NodeId| -> (u32, usize) {
        let mut path = ast.ancestors(node);
        path.reverse();
        path.push(node);
        // path[0] is the root; descend while the node is a transparent wrapper
        let mut k = 0;
        while k + 1 < path.len() && matches!(ast.node(path[k]).kind, NodeKind::Row | NodeKind::Group | NodeKind::Delimited { .. }) {
            k += 1;
        }
        let atom = path[k];
        let mut word = 0;
        if matches!(ast.node(atom).kind, NodeKind::Text) {
            if let Some(&child) = path.get(k + 1) {
                word = ast.node(atom).children.iter().take_while(|c| **c != child).filter(|c| matches!(ast.node(**c).kind, NodeKind::Space(_))).count();
            }
        }
        (atom.0, word)
    };
    let mut out = Vec::with_capacity(lay.shapes.len());
    let mut last: Option<(u32, usize)> = None;
    let mut g = 0usize;
    for sh in &lay.shapes {
        let k = key(sh.node);
        if last.is_some_and(|l| l != k) {
            g += 1;
        }
        last = Some(k);
        out.push(g);
    }
    out
}

/// Shape items for a layout, in layout (reading) order. `reveal` in 0..=1 shows part of it (see [`Reveal`]).
/// Colour: `over` (timed part recolours), `node_colors`, then the TeX `\color`, then `base`.
#[allow(clippy::too_many_arguments)]
pub fn items(lay: &Layout, place: &Place, base: &str, node_colors: &BTreeMap<String, String>, over: &HashMap<NodeId, String>, palette: &BTreeMap<String, String>, opacity: f32, reveal: f64, mode: Reveal) -> Vec<Item> {
    let n = lay.shapes.len();
    // per shape opacity multiplier (None = hidden)
    let mult: Vec<Option<f32>> = if reveal >= 1.0 {
        vec![Some(1.0); n]
    } else {
        let r = reveal.max(0.0);
        let mode = if mode == Reveal::Auto && n <= AUTO_GLYPHS { Reveal::Glyph } else { mode };
        match mode {
            Reveal::Auto => {
                let c = auto_chunks(lay);
                let count = c.last().map_or(0, |l| l + 1);
                // chunks fade in half a chunk apart, so one is never alone for long
                let u = r * ((count as f64 - 1.0) * 0.5 + 1.0);
                c.iter()
                    .map(|&j| {
                        let v = (u - 0.5 * j as f64).clamp(0.0, 1.0) as f32;
                        (v > 0.0).then_some(v)
                    })
                    .collect()
            }
            Reveal::Glyph => {
                let k = ((n as f64 * r).ceil() as usize).min(n);
                (0..n).map(|i| (i < k).then_some(1.0)).collect()
            }
            Reveal::Term | Reveal::Fade => {
                // on wide TeX the terms are merged into chunks, so no frame shows a lone delimiter or glyph
                let g = if n > AUTO_GLYPHS { auto_chunks(lay) } else { term_groups(lay) };
                let count = g.last().map_or(0, |l| l + 1);
                let x = count as f64 * r;
                g.iter()
                    .map(|&j| match mode {
                        Reveal::Term => ((j as f64) < x.ceil()).then_some(1.0),
                        _ => {
                            let v = (x - j as f64).clamp(0.0, 1.0) as f32;
                            (v > 0.0).then_some(v)
                        }
                    })
                    .collect()
            }
        }
    };
    let x0 = left_x(place.anchor[0], lay.width * place.size, place.align);
    let fills = fills(lay, base, node_colors, over, palette);
    lay.shapes
        .iter()
        .zip(mult)
        .zip(fills)
        .filter_map(|((sh, m), f)| m.map(|m| (sh, m, f)))
        .map(|(sh, m, fill)| Item::Shape { id: String::new(), node: sh.node.0, d: shape_path(&sh.kind, x0, place.anchor[1], place.size), fill, opacity: opacity * m, stroke: None, evenodd: false, fx: None })
        .collect()
}

/// Fill colour of every shape of a layout, in shape order (same rules as [`items`]).
pub fn fills(lay: &Layout, base: &str, node_colors: &BTreeMap<String, String>, over: &HashMap<NodeId, String>, palette: &BTreeMap<String, String>) -> Vec<String> {
    let colours = node_colour_map(lay, node_colors);
    lay.shapes
        .iter()
        .map(|sh| over.get(&sh.node).cloned().or_else(|| colours.get(&sh.node).cloned()).or_else(|| sh.color.as_deref().map(|c| resolve_colour(c, palette))).unwrap_or_else(|| base.to_string()))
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
