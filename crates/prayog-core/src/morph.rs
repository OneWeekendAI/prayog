//! Equation morph: which shape of one typeset formula becomes which shape of another.
//!
//! The correspondence is computed once (at compile time of the scene), as shape index pairs; the
//! per-frame work in `motion` only interpolates positions. Matching, in priority order:
//! 1. `map` overrides (`src` -> `dst`, an `\id` label or TeX; leftovers of a mapped pair are forced together);
//! 2. `\id{k}{..}` labels present in both formulas: the labelled groups move as units
//!    (when their content differs the group is matched inside itself);
//! 3. identical sub-trees of the typeset AST, largest first, in reading order, each used once;
//! 4. remaining identical glyphs, nearest first;
//! 5. whatever is left fades out (source) or in (target).
use crate::ir::{ActionKind, Ease, Kind, Scene};
use prayog_typeset::{Layout, MathAst, NodeKind, Shape, ShapeKind};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Everything that decides how a math object looks: its TeX and placement.
#[derive(Debug, Clone, PartialEq)]
pub struct MathState {
    pub tex: String,
    pub display: bool,
    pub pos: [f64; 2],
    pub size: f32,
    pub align: Option<String>,
    pub on: Option<String>,
    pub at: Option<[String; 2]>,
    pub node_colors: Option<BTreeMap<String, String>>,
}

impl MathState {
    pub fn of(kind: &Kind) -> Option<MathState> {
        match kind {
            Kind::Math { tex, pos, size, align, on, at, display, node_colors } => Some(MathState {
                tex: tex.clone(),
                display: *display,
                pos: *pos,
                size: *size,
                align: align.clone(),
                on: on.clone(),
                at: at.clone(),
                node_colors: node_colors.clone(),
            }),
            _ => None,
        }
    }

    /// Left offset of the layout from its anchor, in em.
    fn left_em(&self, lay: &Layout) -> f32 {
        match self.align.as_deref() {
            Some("center") => -lay.width / 2.0,
            Some("right") => -lay.width,
            _ => 0.0,
        }
    }
}

/// Shape-index correspondence between two layouts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// (source shape, target shape), ascending by source.
    pub pairs: Vec<(usize, usize)>,
    /// Source shapes that fade out.
    pub outs: Vec<usize>,
    /// Target shapes that fade in.
    pub ins: Vec<usize>,
}

/// One morph action, resolved: the state before, the state after and the correspondence.
#[derive(Debug, Clone)]
pub struct Seg {
    pub start: f64,
    pub duration: f64,
    pub ease: Ease,
    pub arc: bool,
    /// Staged (fade out, travel, fade in) rather than simultaneous.
    pub stage: bool,
    pub from: MathState,
    pub to: MathState,
    pub plan: Plan,
    /// Both ends look the same: nothing moves.
    pub noop: bool,
}

// ------------------------------------------------------------------ matching

struct Side<'a> {
    lay: &'a Layout,
    keys: Vec<String>,
    /// Shape indices (ascending) under each node.
    shapes: Vec<Vec<usize>>,
    /// Shape centres in em, from the anchor.
    centre: Vec<[f32; 2]>,
}

/// Structural key of every node; rows and groups with one child are transparent. Labels and colours are not part of it.
fn keys_of(ast: &MathAst) -> Vec<String> {
    let mut k = vec![String::new(); ast.nodes.len()];
    for i in (0..ast.nodes.len()).rev() {
        let n = &ast.nodes[i];
        k[i] = match n.kind {
            NodeKind::Row | NodeKind::Group if n.children.len() == 1 => k[n.children[0].0 as usize].clone(),
            _ => {
                let kids: Vec<&str> = n.children.iter().map(|c| k[c.0 as usize].as_str()).collect();
                format!("{:?}[{}]", n.kind, kids.join(","))
            }
        };
    }
    k
}

impl<'a> Side<'a> {
    fn new(lay: &'a Layout, left_em: f32) -> Side<'a> {
        let ast = &lay.ast;
        let mut shapes = vec![Vec::new(); ast.nodes.len()];
        for (i, s) in lay.shapes.iter().enumerate() {
            let mut cur = Some(s.node);
            while let Some(c) = cur {
                shapes[c.0 as usize].push(i);
                cur = ast.parent(c);
            }
        }
        let centre = lay.shapes.iter().map(|s| [left_em + (s.bbox[0] + s.bbox[2]) / 2.0, (s.bbox[1] + s.bbox[3]) / 2.0]).collect();
        Side { lay, keys: keys_of(ast), shapes, centre }
    }
}

fn class(s: &Shape) -> char {
    match &s.kind {
        ShapeKind::Glyph { ch, .. } => *ch,
        ShapeKind::Rule { .. } => '\0',
    }
}

fn mask(n: usize, idx: &[usize]) -> Vec<bool> {
    let mut m = vec![false; n];
    for &i in idx {
        m[i] = true;
    }
    m
}

fn avail(shapes: &[usize], mask: &[bool], used: &[bool]) -> bool {
    !shapes.is_empty() && shapes.iter().all(|&i| mask[i] && !used[i])
}

struct Matcher<'a> {
    s: Side<'a>,
    d: Side<'a>,
    su: Vec<bool>,
    du: Vec<bool>,
    pairs: Vec<(usize, usize)>,
    labels: BTreeSet<String>,
}

impl Matcher<'_> {
    fn pair(&mut self, a: usize, b: usize) {
        self.su[a] = true;
        self.du[b] = true;
        self.pairs.push((a, b));
    }

    /// A pair of nodes (a labelled group or a mapped selection) moving as a unit.
    fn group(&mut self, ss: &[usize], ds: &[usize], same_key: bool, forced: bool) {
        if same_key && ss.len() == ds.len() {
            for (&a, &b) in ss.iter().zip(ds) {
                self.pair(a, b);
            }
        } else {
            let (sm, dm) = (mask(self.su.len(), ss), mask(self.du.len(), ds));
            self.match_sets(&sm, &dm, forced);
        }
    }

    fn match_sets(&mut self, sm: &[bool], dm: &[bool], forced: bool) {
        // labels
        let slabels: Vec<(String, usize)> = self.s.lay.ast.nodes.iter().filter_map(|n| n.label.clone().map(|l| (l, n.id.0 as usize))).collect();
        for (l, sn) in slabels {
            if self.labels.contains(&l) {
                continue;
            }
            let Some(dn) = self.d.lay.ast.nodes.iter().position(|n| n.label.as_deref() == Some(l.as_str())) else { continue };
            if !avail(&self.s.shapes[sn], sm, &self.su) || !avail(&self.d.shapes[dn], dm, &self.du) {
                continue;
            }
            self.labels.insert(l);
            let (ss, ds) = (self.s.shapes[sn].clone(), self.d.shapes[dn].clone());
            let same = self.s.keys[sn] == self.d.keys[dn];
            self.group(&ss, &ds, same, false);
        }
        // identical sub-trees, largest first, reading order
        let mut cand: Vec<usize> = (0..self.s.shapes.len()).filter(|&n| !self.s.shapes[n].is_empty()).collect();
        cand.sort_by(|a, b| self.s.shapes[*b].len().cmp(&self.s.shapes[*a].len()).then(a.cmp(b)));
        let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
        for n in 0..self.d.shapes.len() {
            if !self.d.shapes[n].is_empty() {
                by_key.entry(self.d.keys[n].clone()).or_default().push(n);
            }
        }
        for sn in cand {
            if !avail(&self.s.shapes[sn], sm, &self.su) {
                continue;
            }
            let Some(list) = by_key.get(&self.s.keys[sn]) else { continue };
            let hit = list.iter().copied().find(|&dn| self.d.shapes[dn].len() == self.s.shapes[sn].len() && avail(&self.d.shapes[dn], dm, &self.du));
            if let Some(dn) = hit {
                let (ss, ds) = (self.s.shapes[sn].clone(), self.d.shapes[dn].clone());
                for (a, b) in ss.into_iter().zip(ds) {
                    self.pair(a, b);
                }
            }
        }
        // remaining identical glyphs, nearest first
        let mut near: Vec<(f32, usize, usize)> = Vec::new();
        for (si, _) in sm.iter().enumerate().filter(|(i, m)| **m && !self.su[*i]) {
            for (di, _) in dm.iter().enumerate().filter(|(i, m)| **m && !self.du[*i]) {
                if class(&self.s.lay.shapes[si]) != class(&self.d.lay.shapes[di]) {
                    continue;
                }
                let (a, b) = (self.s.centre[si], self.d.centre[di]);
                near.push(((a[0] - b[0]).hypot(a[1] - b[1]), si, di));
            }
        }
        near.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        for (_, si, di) in near {
            if !self.su[si] && !self.du[di] {
                self.pair(si, di);
            }
        }
        if forced {
            let sl: Vec<usize> = (0..self.su.len()).filter(|&i| sm[i] && !self.su[i]).collect();
            let dl: Vec<usize> = (0..self.du.len()).filter(|&i| dm[i] && !self.du[i]).collect();
            for (a, b) in sl.into_iter().zip(dl) {
                self.pair(a, b);
            }
        }
    }

    /// Shapes named by `sel` (a label, or TeX that appears as a sub-tree or a run of terms) in one side; `None` if absent.
    fn select(side: &Side, used: &[bool], sel: &str) -> Option<(Vec<usize>, String)> {
        let all = vec![true; used.len()];
        let ast = &side.lay.ast;
        if let Some(id) = ast.find_label(sel) {
            let n = id.0 as usize;
            return avail(&side.shapes[n], &all, used).then(|| (side.shapes[n].clone(), side.keys[n].clone()));
        }
        let probe = prayog_typeset::typeset(sel, true).ok()?;
        let pk = keys_of(&probe.ast);
        let mut root = 0usize;
        while matches!(probe.ast.nodes[root].kind, NodeKind::Row | NodeKind::Group) && probe.ast.nodes[root].children.len() == 1 {
            root = probe.ast.nodes[root].children[0].0 as usize;
        }
        if let Some(n) = (0..side.keys.len()).find(|&n| side.keys[n] == pk[root] && avail(&side.shapes[n], &all, used)) {
            return Some((side.shapes[n].clone(), side.keys[n].clone()));
        }
        // a run of terms inside a row
        if matches!(probe.ast.nodes[root].kind, NodeKind::Row) {
            let want: Vec<&String> = probe.ast.nodes[root].children.iter().map(|c| &pk[c.0 as usize]).collect();
            let m = want.len();
            for node in &ast.nodes {
                if !matches!(node.kind, NodeKind::Row) || node.children.len() < m {
                    continue;
                }
                for w in 0..=(node.children.len() - m) {
                    let win = &node.children[w..w + m];
                    if win.iter().zip(&want).all(|(c, k)| &side.keys[c.0 as usize] == *k) {
                        let mut shapes: Vec<usize> = win.iter().flat_map(|c| side.shapes[c.0 as usize].iter().copied()).collect();
                        shapes.sort_unstable();
                        if avail(&shapes, &all, used) {
                            let key = format!("run[{}]", want.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(","));
                            return Some((shapes, key));
                        }
                    }
                }
            }
        }
        None
    }
}

/// The correspondence between two layouts. `left_*` are the em offsets of each layout's left edge from its anchor (alignment).
/// Errors name a `map` entry that matches nothing.
pub fn plan(src: &Layout, dst: &Layout, left_s: f32, left_d: f32, map: &BTreeMap<String, String>) -> Result<Plan, String> {
    let mut m = Matcher {
        s: Side::new(src, left_s),
        d: Side::new(dst, left_d),
        su: vec![false; src.shapes.len()],
        du: vec![false; dst.shapes.len()],
        pairs: Vec::new(),
        labels: BTreeSet::new(),
    };
    for (k, v) in map {
        let (ss, sk) = Matcher::select(&m.s, &m.su, k).ok_or_else(|| format!("map key `{k}` matches nothing (unused) in the source formula"))?;
        let (ds, dk) = Matcher::select(&m.d, &m.du, v).ok_or_else(|| format!("map value `{v}` matches nothing (unused) in the target formula"))?;
        m.group(&ss, &ds, sk == dk, true);
    }
    let (sm, dm) = (vec![true; src.shapes.len()], vec![true; dst.shapes.len()]);
    m.match_sets(&sm, &dm, false);
    let mut pairs = m.pairs;
    pairs.sort_unstable();
    let outs = (0..m.su.len()).filter(|&i| !m.su[i]).collect();
    let ins = (0..m.du.len()).filter(|&i| !m.du[i]).collect();
    Ok(Plan { pairs, outs, ins })
}

// ------------------------------------------------------------------ scene

/// Resolve every `morph` action of the scene into per-object segments (sorted by start). Each segment starts from the state the
/// previous one ended in. Errors are per action (`timeline[i]: ...`); objects whose own TeX is invalid are skipped (validation reports them).
pub fn segments(scene: &Scene) -> (HashMap<String, Vec<Seg>>, Vec<String>) {
    let mut out: HashMap<String, Vec<Seg>> = HashMap::new();
    let mut errs = Vec::new();
    let mut by_target: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, a) in scene.timeline.iter().enumerate() {
        if let ActionKind::Morph { target, .. } = &a.kind {
            by_target.entry(target.as_str()).or_default().push(i);
        }
    }
    for (target, mut idx) in by_target {
        let Some(base) = scene.object(target).and_then(|o| MathState::of(&o.kind)) else { continue };
        idx.sort_by(|&a, &b| scene.timeline[a].start.total_cmp(&scene.timeline[b].start).then(a.cmp(&b)));
        let mut cur = base;
        let mut segs = Vec::new();
        for i in idx {
            let a = &scene.timeline[i];
            let ActionKind::Morph { to_tex, to, path, map, stage, .. } = &a.kind else { continue };
            let next = match (to_tex, to) {
                (Some(t), None) => Some(MathState { tex: t.clone(), ..cur.clone() }),
                (None, Some(b)) => scene.object(b).and_then(|o| MathState::of(&o.kind)),
                _ => None,
            };
            let Some(next) = next else { continue };
            let (Ok(ls), Ok(ld)) = (crate::math::layout(&cur.tex, cur.display), crate::math::layout(&next.tex, next.display)) else { continue };
            let noop = cur == next;
            let plan = match plan(&ls, &ld, cur.left_em(&ls), next.left_em(&ld), map.as_ref().unwrap_or(&BTreeMap::new())) {
                Ok(p) => p,
                Err(e) => {
                    errs.push(format!("timeline[{i}]: morph: {e}"));
                    continue;
                }
            };
            segs.push(Seg { start: a.start, duration: a.duration, ease: a.ease, arc: path.as_deref() != Some("line"), stage: stage.unwrap_or(true), from: cur.clone(), to: next.clone(), plan, noop });
            cur = next;
        }
        if !segs.is_empty() {
            out.insert(target.to_string(), segs);
        }
    }
    (out, errs)
}
