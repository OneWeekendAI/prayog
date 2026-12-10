//! TeXbook Appendix G style layout driven by the OpenType MATH table.
//! Boxes work in em with y up from the baseline; the final pass flips to y down.

use crate::ast::{ArrowKind, Class, MathAst, MatrixEnv, NodeId, NodeKind};
use crate::font::{font, MathFont};
use crate::{Layout, Shape, ShapeKind};
use ttf_parser::GlyphId;

#[derive(Clone, Copy, PartialEq)]
struct Style {
    /// 0 display, 1 text, 2 script, 3 scriptscript
    level: u8,
    cramped: bool,
}

impl Style {
    fn sup(self) -> Style {
        Style { level: (self.level.max(1) + 1).min(3), cramped: self.cramped }
    }
    fn sub(self) -> Style {
        Style { level: (self.level.max(1) + 1).min(3), cramped: true }
    }
    fn num(self) -> Style {
        Style { level: (self.level + 1).min(3), cramped: self.cramped }
    }
    fn den(self) -> Style {
        Style { level: (self.level + 1).min(3), cramped: true }
    }
    fn cramp(self) -> Style {
        Style { level: self.level, cramped: true }
    }
}

#[derive(Clone)]
enum Item {
    Glyph { node: NodeId, ch: char, gid: GlyphId, size: f32, x: f32, y: f32 },
    Rule { node: NodeId, x: f32, y: f32, w: f32, h: f32 },
}

#[derive(Clone, Default)]
struct LBox {
    w: f32,
    h: f32,
    d: f32,
    /// Italic correction of a single glyph nucleus.
    ic: f32,
    /// Top accent attachment x for a single glyph nucleus.
    attach: Option<f32>,
    /// Single glyph nucleus: (glyph, size, vertical raise), for MathKern lookups.
    kern: Option<(GlyphId, f32, f32)>,
    items: Vec<Item>,
}

impl LBox {
    fn push(&mut self, mut other: LBox, dx: f32, dy: f32) {
        for it in other.items.iter_mut() {
            match it {
                Item::Glyph { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Item::Rule { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
            }
        }
        self.items.append(&mut other.items);
    }
}

struct Lay<'a> {
    ast: &'a MathAst,
    f: &'static MathFont,
}

pub(crate) fn layout(ast: MathAst, display: bool) -> Layout {
    let f = font();
    let style = Style { level: if display { 0 } else { 1 }, cramped: false };
    let lay = Lay { ast: &ast, f };
    let b = lay.node(ast.root, style, None);
    let mut shapes = Vec::new();
    let (mut asc, mut desc, mut width) = (b.h, b.d, b.w);
    for it in &b.items {
        let (node, kind, bbox) = match *it {
            Item::Glyph { node, ch, gid, size, x, y } => {
                let path = f.outline(gid, size, x, -y);
                if path.is_empty() {
                    continue;
                }
                let g = f.bbox(gid);
                let bbox = [x + g[0] * size, -y - g[3] * size, x + g[2] * size, -y - g[1] * size];
                (node, ShapeKind::Glyph { ch, path }, bbox)
            }
            Item::Rule { node, x, y, w, h } => (node, ShapeKind::Rule { x, y: -(y + h), w, h }, [x, -(y + h), x + w, -y]),
        };
        asc = asc.max(-bbox[1]);
        desc = desc.max(bbox[3]);
        width = width.max(bbox[2]);
        let color = ast.effective_color(node).map(|c| c.to_string());
        shapes.push(Shape { node, color, kind, bbox });
    }
    Layout { width, ascent: asc, descent: desc, shapes, ast }
}

/// TeX inter-atom spacing in 1/18 em; negative = only outside script styles; 9 = impossible.
const SPACING: [[i8; 8]; 8] = [
    // Ord Op Bin Rel Open Close Punct Inner
    [0, 1, -2, -3, 0, 0, 0, -1],
    [1, 1, 9, -3, 0, 0, 0, -1],
    [-2, -2, 9, 9, -2, 9, 9, -2],
    [-3, -3, 9, 0, -3, 0, 0, -3],
    [0, 0, 9, 0, 0, 0, 0, 0],
    [0, 1, -2, -3, 0, 0, 0, -1],
    [-1, -1, 9, -1, -1, -1, -1, -1],
    [-1, 1, -2, -3, -1, 0, -1, -1],
];

fn cidx(c: Class) -> usize {
    match c {
        Class::Ord => 0,
        Class::Op => 1,
        Class::Bin => 2,
        Class::Rel => 3,
        Class::Open => 4,
        Class::Close => 5,
        Class::Punct => 6,
        Class::Inner => 7,
    }
}

fn spacing(a: Class, b: Class, level: u8) -> f32 {
    let v = SPACING[cidx(a)][cidx(b)];
    if v < 0 && level >= 2 {
        return 0.0;
    }
    match v.abs() {
        1 => 3.0 / 18.0,
        2 => 4.0 / 18.0,
        3 => 5.0 / 18.0,
        _ => 0.0,
    }
}

impl Lay<'_> {
    fn size(&self, st: Style) -> f32 {
        match st.level {
            0 | 1 => 1.0,
            2 => self.f.c.script_scale,
            _ => self.f.c.script_script_scale,
        }
    }

    fn class_of(&self, id: NodeId) -> Option<Class> {
        let n = self.ast.node(id);
        match &n.kind {
            NodeKind::Symbol { class, .. } => Some(*class),
            NodeKind::BigOp { .. } | NodeKind::OpName { .. } => Some(Class::Op),
            NodeKind::Script { .. } => n.children.first().and_then(|&b| self.class_of(b)).or(Some(Class::Ord)),
            NodeKind::Delimited { .. } => Some(Class::Inner),
            NodeKind::Middle { .. } => Some(Class::Rel),
            NodeKind::BigDelim { class, .. } => Some(*class),
            NodeKind::XArrow { .. } => Some(Class::Rel),
            NodeKind::Phantom { .. } => Some(Class::Ord),
            NodeKind::Space(_) => None,
            NodeKind::Row if n.children.len() == 1 => self.class_of(n.children[0]),
            _ => Some(Class::Ord),
        }
    }

    fn char_box(&self, node: NodeId, ch: char, size: f32) -> LBox {
        let gid = self.f.glyph(ch).unwrap_or(GlyphId(0));
        self.glyph_box(node, ch, gid, size, 0.0)
    }

    /// Box for one glyph; `dy` raises it (used to centre big operators on the axis).
    fn glyph_box(&self, node: NodeId, ch: char, gid: GlyphId, size: f32, dy: f32) -> LBox {
        let b = self.f.bbox(gid);
        LBox {
            w: self.f.advance(gid) * size,
            h: (b[3] * size + dy).max(0.0),
            d: (-(b[1] * size) - dy).max(0.0),
            ic: self.f.italic(gid) * size,
            attach: self.f.top_accent(gid).map(|a| a * size),
            kern: Some((gid, size, dy)),
            items: vec![Item::Glyph { node, ch, gid, size, x: 0.0, y: dy }],
        }
    }

    fn node(&self, id: NodeId, st: Style, mid: Option<f32>) -> LBox {
        let n = self.ast.node(id);
        let s = self.size(st);
        match &n.kind {
            NodeKind::Row => self.row(&n.children, st, mid),
            NodeKind::Group | NodeKind::Text | NodeKind::OpName { .. } => self.row(&n.children, st, None),
            NodeKind::Symbol { ch, .. } => self.char_box(id, *ch, s),
            NodeKind::BigOp { ch, .. } => self.bigop(id, *ch, st),
            NodeKind::Script { has_sub, has_sup } => self.script(id, *has_sub, *has_sup, st),
            NodeKind::Frac { rule, style } => self.frac(id, *rule, *style, st),
            NodeKind::Sqrt { has_index } => self.sqrt(id, *has_index, st),
            NodeKind::Delimited { open, close } => self.delimited(id, *open, *close, st),
            NodeKind::Middle { ch } => match mid {
                Some(t) => self.delim_box(id, *ch, t, st),
                None => LBox::default(),
            },
            NodeKind::BigDelim { ch, level, .. } => self.delim_box(id, *ch, [1.2, 1.8, 2.4, 3.0][(*level as usize - 1).min(3)] * s, st),
            NodeKind::Phantom { h, v } => {
                let b = self.node(n.children[0], st, None);
                LBox { w: if *h { b.w } else { 0.0 }, h: if *v { b.h } else { 0.0 }, d: if *v { b.d } else { 0.0 }, ..Default::default() }
            }
            NodeKind::Accent { ch, wide } => self.accent(id, *ch, *wide, st),
            NodeKind::Overline => self.bar(id, true, st),
            NodeKind::Underline => self.bar(id, false, st),
            NodeKind::Space(e) => LBox { w: e * s, ..Default::default() },
            NodeKind::XArrow { kind, has_below } => self.xarrow(id, *kind, *has_below, st),
            NodeKind::Matrix { env, rows, cols } => self.matrix(id, *env, *rows, *cols, st),
        }
    }

    fn row(&self, kids: &[NodeId], st: Style, mid: Option<f32>) -> LBox {
        let s = self.size(st);
        let mut cls: Vec<Option<Class>> = kids.iter().map(|&k| self.class_of(k)).collect();
        // Bin demotion (TeXbook rules 5 and 6).
        let mut prev: Option<usize> = None;
        for i in 0..cls.len() {
            let Some(c) = cls[i] else { continue };
            match c {
                Class::Bin => {
                    let demote = match prev.and_then(|p| cls[p]) {
                        None => true,
                        Some(p) => matches!(p, Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct),
                    };
                    if demote {
                        cls[i] = Some(Class::Ord);
                    }
                }
                Class::Rel | Class::Close | Class::Punct => {
                    if let Some(p) = prev {
                        if cls[p] == Some(Class::Bin) {
                            cls[p] = Some(Class::Ord);
                        }
                    }
                }
                _ => {}
            }
            prev = Some(i);
        }
        if let Some(p) = prev {
            if cls[p] == Some(Class::Bin) {
                cls[p] = Some(Class::Ord);
            }
        }
        let mut out = LBox::default();
        let mut x = 0.0;
        let mut last: Option<Class> = None;
        let mut last_kern = None;
        for (i, &k) in kids.iter().enumerate() {
            if let (Some(a), Some(b)) = (last, cls[i]) {
                x += spacing(a, b, st.level) * s;
            }
            let b = self.node(k, st, mid);
            out.h = out.h.max(b.h);
            out.d = out.d.max(b.d);
            let w = b.w;
            out.ic = b.ic;
            last_kern = b.kern;
            out.push(b, x, 0.0);
            x += w;
            if cls[i].is_some() {
                last = cls[i];
            }
        }
        out.w = x;
        if kids.len() != 1 {
            out.ic = 0.0;
        } else {
            out.kern = last_kern;
        }
        out
    }

    fn bigop(&self, id: NodeId, ch: char, st: Style) -> LBox {
        let s = self.size(st);
        let f = self.f;
        let base = f.glyph(ch).unwrap_or(GlyphId(0));
        let mut gid = base;
        if st.level == 0 {
            let con = f.construction(base, true);
            let want = f.c.display_op_min_height * s;
            if let Some(v) = con.variants.iter().find(|v| v.size * s >= want) {
                gid = v.gid;
            } else if let Some(v) = con.variants.last() {
                gid = v.gid;
            }
        }
        let b = f.bbox(gid);
        let dy = f.c.axis_height * s - (b[1] + b[3]) / 2.0 * s;
        self.glyph_box(id, ch, gid, s, dy)
    }

    fn is_prime_run(&self, id: NodeId) -> bool {
        let n = self.ast.node(id);
        let is_prime = |i: NodeId| matches!(self.ast.node(i).kind, NodeKind::Symbol { ch: '\u{2032}'..='\u{2034}' | '\u{2057}', .. });
        match n.kind {
            NodeKind::Symbol { .. } => is_prime(id),
            NodeKind::Row => !n.children.is_empty() && n.children.iter().all(|&c| is_prime(c)),
            _ => false,
        }
    }

    fn script(&self, id: NodeId, has_sub: bool, has_sup: bool, st: Style) -> LBox {
        let n = self.ast.node(id);
        let base_id = n.children[0];
        let sub_id = if has_sub { Some(n.children[1]) } else { None };
        let sup_id = if has_sup { Some(n.children[if has_sub { 2 } else { 1 }]) } else { None };
        let limits = match &self.ast.node(base_id).kind {
            NodeKind::BigOp { limits, default_limits, .. } | NodeKind::OpName { limits, default_limits } => Some(limits.unwrap_or(*default_limits && st.level == 0)),
            _ => None,
        };
        let s = self.size(st);
        let c = &self.f.c;
        let base = self.node(base_id, st, None);
        let sub = sub_id.map(|i| self.node(i, st.sub(), None));
        // Primes (from `'`) are full-size marks that sit tight against the base.
        let prime_only = sup_id.is_some_and(|i| self.is_prime_run(i)) && !has_sub;
        let sup = sup_id.map(|i| self.node(i, if prime_only { st } else { st.sup() }, None));

        if limits == Some(true) {
            let w = base.w.max(sub.as_ref().map_or(0.0, |b| b.w)).max(sup.as_ref().map_or(0.0, |b| b.w));
            let (mut h, mut d) = (base.h, base.d);
            let ic = base.ic;
            let mut out = LBox { w, ..Default::default() };
            let bw = base.w;
            let (bh, bd) = (base.h, base.d);
            out.push(base, (w - bw) / 2.0, 0.0);
            if let Some(b) = sub {
                let drop = bd + (c.lower_limit_gap_min * s + b.h).max(c.lower_limit_drop_min * s);
                d = drop + b.d;
                let bw = b.w;
                out.push(b, (w - bw) / 2.0 - ic / 2.0, -drop);
            }
            if let Some(b) = sup {
                let rise = bh + (c.upper_limit_gap_min * s + b.d).max(c.upper_limit_rise_min * s);
                h = rise + b.h;
                let bw = b.w;
                out.push(b, (w - bw) / 2.0 + ic / 2.0, rise);
            }
            out.h = h;
            out.d = d;
            return out;
        }

        let s_sup = self.size(st.sup());
        let simple = base.items.len() == 1 && matches!(base.items[0], Item::Glyph { .. }) && !matches!(self.ast.node(base_id).kind, NodeKind::BigOp { .. });
        let u0 = if simple { 0.0 } else { (base.h - c.sup_baseline_drop_max * s_sup).max(0.0) };
        let v0 = if simple { 0.0 } else { base.d + c.sub_baseline_drop_min * self.size(st.sub()) };
        let up_min = if st.cramped { c.sup_shift_up_cramped } else { c.sup_shift_up } * s;
        let (mut u, mut v) = (0.0f32, 0.0f32);
        match (&sub, &sup) {
            (None, Some(p)) => {
                u = u0.max(up_min).max(p.d + c.sup_bottom_min * s);
            }
            (Some(q), None) => {
                v = v0.max(c.sub_shift_down * s).max(q.h - c.sub_top_max * s);
            }
            (Some(q), Some(p)) => {
                u = u0.max(up_min).max(p.d + c.sup_bottom_min * s);
                v = v0.max(c.sub_shift_down * s).max(q.h - c.sub_top_max * s);
                let gap = (u - p.d) - (q.h - v);
                let min_gap = c.sub_sup_gap_min * s;
                if gap < min_gap {
                    v += min_gap - gap;
                    let psi = c.sup_bottom_max_with_sub * s - (u - p.d);
                    if psi > 0.0 {
                        u += psi;
                        v -= psi;
                    }
                }
            }
            (None, None) => {}
        }
        let mut out = LBox { h: base.h, d: base.d, ..Default::default() };
        let bw = base.w;
        // STIX large operators (integrals) follow the TeX convention: the advance already
        // includes the italic correction, so the subscript tucks back by it.
        let is_op = matches!(self.ast.node(base_id).kind, NodeKind::BigOp { .. });
        let (ic_sup, ic_sub) = if is_op { (0.0, -base.ic) } else { (base.ic, 0.0) };
        let kern = base.kern;
        out.push(base, 0.0, 0.0);
        let mut right = bw;
        // Stacked scripts on an empty base (`{}^{14}_{6}C`) are right-aligned.
        let stacked = bw == 0.0 && sub.is_some() && sup.is_some() && !prime_only;
        let wmax = sub.as_ref().map_or(0.0, |b| b.w).max(sup.as_ref().map_or(0.0, |b| b.w));
        if let Some(q) = sub {
            let k = kern.map_or(0.0, |(g, sz, dy)| self.f.math_kern(g, false, (q.h - v - dy) / sz) * sz);
            out.d = out.d.max(v + q.d);
            let x = if stacked { wmax - q.w } else { bw + ic_sub + k };
            right = right.max(x + q.w);
            out.push(q, x, -v);
        }
        if let (Some(p), true) = (sup.as_ref(), prime_only) {
            out.h = out.h.max(p.h);
            // Tuck slightly into the base's side bearing so the prime hugs it.
            let tuck = 0.04 * s;
            right = right.max(bw - tuck + p.w);
            out.push(sup.unwrap_or_default(), bw - tuck, 0.0);
        } else if let Some(p) = sup {
            let k = kern.map_or(0.0, |(g, sz, dy)| self.f.math_kern(g, true, (u - p.d - dy) / sz) * sz);
            out.h = out.h.max(u + p.h);
            let x = if stacked { wmax - p.w } else { bw + ic_sup + k };
            right = right.max(x + p.w);
            out.push(p, x, u);
        }
        out.w = right + c.space_after_script * s;
        out
    }

    fn frac(&self, id: NodeId, rule: bool, over: Option<bool>, outer: Style) -> LBox {
        let n = self.ast.node(id);
        let st = match over {
            Some(true) => Style { level: 0, cramped: outer.cramped },
            Some(false) => Style { level: 1, cramped: outer.cramped },
            None => outer,
        };
        let s = self.size(st);
        let c = &self.f.c;
        let display = st.level == 0;
        let num = self.node(n.children[0], st.num(), None);
        let den = self.node(n.children[1], st.den(), None);
        let axis = c.axis_height * s;
        let theta = if rule { c.frac_rule * s } else { 0.0 };
        let (mut u, mut v);
        if rule {
            u = if display { c.frac_num_display_shift_up } else { c.frac_num_shift_up } * s;
            v = if display { c.frac_den_display_shift_down } else { c.frac_den_shift_down } * s;
            let gn = if display { c.frac_num_display_gap_min } else { c.frac_num_gap_min } * s;
            let gd = if display { c.frac_den_display_gap_min } else { c.frac_den_gap_min } * s;
            let clr = (u - num.d) - (axis + theta / 2.0);
            if clr < gn {
                u += gn - clr;
            }
            let clr = (axis - theta / 2.0) - (den.h - v);
            if clr < gd {
                v += gd - clr;
            }
        } else {
            u = if display { c.stack_top_display_shift_up } else { c.stack_top_shift_up } * s;
            v = if display { c.stack_bottom_display_shift_down } else { c.stack_bottom_shift_down } * s;
            let gap = if display { c.stack_display_gap_min } else { c.stack_gap_min } * s;
            let clr = (u - num.d) - (den.h - v);
            if clr < gap {
                let e = (gap - clr) / 2.0;
                u += e;
                v += e;
            }
        }
        let nds = 0.12 * s;
        let inner = num.w.max(den.w);
        let w = inner + 2.0 * nds;
        let mut out = LBox { w, h: u + num.h, d: v + den.d, ..Default::default() };
        let (nw, dw) = (num.w, den.w);
        out.push(num, nds + (inner - nw) / 2.0, u);
        if rule {
            out.items.push(Item::Rule { node: id, x: nds, y: axis - theta / 2.0, w: inner, h: theta });
        }
        out.push(den, nds + (inner - dw) / 2.0, -v);
        out
    }

    /// Delimiter (or the null-delimiter gap) stretched to `target` total height, centred on the axis.
    fn delim_box(&self, node: NodeId, ch: char, target: f32, st: Style) -> LBox {
        let s = self.size(st);
        let f = self.f;
        let axis = f.c.axis_height * s;
        let Some(base) = f.glyph(ch) else { return LBox { w: 0.12 * s, ..Default::default() } };
        let t1 = target / s;
        let con = f.construction(base, true);
        let height_of = |g: GlyphId| {
            let b = f.bbox(g);
            b[3] - b[1]
        };
        let mut cands: Vec<(GlyphId, f32)> = vec![(base, height_of(base))];
        cands.extend(con.variants.iter().filter(|v| v.gid != base).map(|v| (v.gid, v.size)));
        if let Some(&(g, _)) = cands.iter().find(|c| c.1 >= t1) {
            return self.centred_glyph(node, ch, g, s, axis);
        }
        if con.parts.is_empty() {
            let g = cands.last().map(|c| c.0).unwrap_or(base);
            return self.centred_glyph(node, ch, g, s, axis);
        }
        // Assemble from parts (bottom to top).
        let parts = &con.parts;
        let mo = f.min_overlap();
        let mut seq: Vec<usize> = Vec::new();
        let mut reps = 1;
        loop {
            seq.clear();
            for (i, p) in parts.iter().enumerate() {
                let n = if p.extender { reps } else { 1 };
                for _ in 0..n {
                    seq.push(i);
                }
            }
            let sum: f32 = seq.iter().map(|&i| parts[i].full).sum();
            let max_total = sum - (seq.len() as f32 - 1.0) * mo;
            if max_total >= t1 || reps >= 64 || !parts.iter().any(|p| p.extender) {
                break;
            }
            reps += 1;
        }
        let sum: f32 = seq.iter().map(|&i| parts[i].full).sum();
        let mut o = mo;
        if seq.len() > 1 {
            let max_o = seq.windows(2).map(|w| parts[w[0]].end_conn.min(parts[w[1]].start_conn)).fold(f32::MAX, f32::min).max(mo);
            let want = (sum - t1) / (seq.len() as f32 - 1.0);
            o = want.clamp(mo, max_o);
        }
        let total = sum - (seq.len() as f32 - 1.0) * o;
        let y_bot = axis - total * s / 2.0;
        let mut out = LBox::default();
        let mut pos = 0.0;
        let mut wmax: f32 = 0.0;
        for &i in &seq {
            let p = parts[i];
            let b = f.bbox(p.gid);
            out.items.push(Item::Glyph { node, ch, gid: p.gid, size: s, x: 0.0, y: y_bot + (pos - b[1]) * s });
            wmax = wmax.max(f.advance(p.gid));
            pos += p.full - o;
        }
        out.w = wmax * s;
        out.h = (y_bot + total * s).max(0.0);
        out.d = (-y_bot).max(0.0);
        out
    }

    fn centred_glyph(&self, node: NodeId, ch: char, g: GlyphId, s: f32, axis: f32) -> LBox {
        let b = self.f.bbox(g);
        let dy = axis - (b[1] + b[3]) / 2.0 * s;
        self.glyph_box(node, ch, g, s, dy)
    }

    fn delimited(&self, id: NodeId, open: Option<char>, close: Option<char>, st: Style) -> LBox {
        let s = self.size(st);
        let axis = self.f.c.axis_height * s;
        let content_id = self.ast.node(id).children[0];
        let content = self.node(content_id, st, None);
        let has_mid = self.ast.node(content_id).children.iter().any(|&c| matches!(self.ast.node(c).kind, NodeKind::Middle { .. }));
        let target = self.delim_target(content.h, content.d, axis, s);
        let content = if has_mid { self.node(content_id, st, Some(target)) } else { content };
        let mut out = LBox::default();
        let mut x = 0.0;
        for (side, d) in [(0, open), (1, close)] {
            if side == 1 {
                let w = content.w;
                out.h = out.h.max(content.h);
                out.d = out.d.max(content.d);
                out.push(content.clone(), x, 0.0);
                x += w;
            }
            let b = match d {
                Some(ch) => self.delim_box(id, ch, target, st),
                None => LBox { w: 0.12 * s, ..Default::default() },
            };
            out.h = out.h.max(b.h);
            out.d = out.d.max(b.d);
            let w = b.w;
            out.push(b, x, 0.0);
            x += w;
        }
        out.w = x;
        out
    }

    /// TeX's \delimiterfactor / \delimitershortfall rule: total height the delimiter must reach.
    fn delim_target(&self, h: f32, d: f32, axis: f32, s: f32) -> f32 {
        let delta = (h - axis).max(d + axis).max(0.0);
        (delta * 2.0 * 0.901).max(2.0 * delta - 0.5 * s)
    }

    fn sqrt(&self, id: NodeId, has_index: bool, st: Style) -> LBox {
        let n = self.ast.node(id);
        let s = self.size(st);
        let c = &self.f.c;
        let f = self.f;
        let rad_id = *n.children.last().unwrap_or(&id);
        let rad = self.node(rad_id, st.cramp(), None);
        let theta = c.radical_rule * s;
        let gap = if st.level == 0 { c.radical_display_gap } else { c.radical_gap } * s;
        let need = rad.h + rad.d + gap + theta;
        let base = f.glyph('\u{221A}').unwrap_or(GlyphId(0));
        let con = f.construction(base, true);
        let height_of = |g: GlyphId| {
            let b = f.bbox(g);
            b[3] - b[1]
        };
        let mut cands: Vec<(GlyphId, f32)> = vec![(base, height_of(base))];
        cands.extend(con.variants.iter().filter(|v| v.gid != base).map(|v| (v.gid, v.size)));
        let t1 = need / s;
        // The radical is drawn as one glyph (assemblies are used when no variant is tall enough).
        let mut surd_items: Vec<Item> = Vec::new();
        let (surd_w, surd_h, surd_xmax);
        if let Some(&(g, _)) = cands.iter().find(|c| c.1 >= t1) {
            let b = f.bbox(g);
            surd_h = (b[3] - b[1]) * s;
            surd_w = f.advance(g) * s;
            surd_xmax = b[2] * s;
            surd_items.push(Item::Glyph { node: id, ch: '\u{221A}', gid: g, size: s, x: 0.0, y: -b[3] * s }); // y fixed below
        } else if con.parts.is_empty() {
            let g = cands.last().map(|c| c.0).unwrap_or(base);
            let b = f.bbox(g);
            surd_h = (b[3] - b[1]) * s;
            surd_w = f.advance(g) * s;
            surd_xmax = b[2] * s;
            surd_items.push(Item::Glyph { node: id, ch: '\u{221A}', gid: g, size: s, x: 0.0, y: -b[3] * s });
        } else {
            // Assembly: parts bottom to top; the top part carries the bar start.
            let parts = &con.parts;
            let mo = f.min_overlap();
            let mut seq: Vec<usize> = Vec::new();
            let mut reps = 1;
            loop {
                seq.clear();
                for (i, p) in parts.iter().enumerate() {
                    for _ in 0..(if p.extender { reps } else { 1 }) {
                        seq.push(i);
                    }
                }
                let sum: f32 = seq.iter().map(|&i| parts[i].full).sum();
                if sum - (seq.len() as f32 - 1.0) * mo >= t1 || reps >= 64 || !parts.iter().any(|p| p.extender) {
                    break;
                }
                reps += 1;
            }
            let sum: f32 = seq.iter().map(|&i| parts[i].full).sum();
            let mut o = mo;
            if seq.len() > 1 {
                let max_o = seq.windows(2).map(|w| parts[w[0]].end_conn.min(parts[w[1]].start_conn)).fold(f32::MAX, f32::min).max(mo);
                o = ((sum - t1) / (seq.len() as f32 - 1.0)).clamp(mo, max_o);
            }
            let total = sum - (seq.len() as f32 - 1.0) * o;
            let mut pos = 0.0;
            let (mut w, mut xmax) = (0.0f32, 0.0f32);
            for &i in &seq {
                let p = parts[i];
                let b = f.bbox(p.gid);
                // y is relative to the assembly bottom for now.
                surd_items.push(Item::Glyph { node: id, ch: '\u{221A}', gid: p.gid, size: s, x: 0.0, y: (pos - b[1]) * s });
                w = w.max(f.advance(p.gid) * s);
                xmax = xmax.max(b[2] * s);
                pos += p.full - o;
            }
            surd_h = total * s;
            surd_w = w;
            surd_xmax = xmax;
            // convert "relative to bottom" to "relative to top" by subtracting the height
            for it in surd_items.iter_mut() {
                if let Item::Glyph { y, .. } = it {
                    *y -= surd_h;
                }
            }
        }
        // For single glyphs `y` currently holds -ymax*s (origin relative to ink top); assemblies hold origin relative to ink top as well.
        let space = surd_h - rad.h - rad.d - theta;
        let gap2 = if space > gap { (gap + space) / 2.0 } else { gap };
        let y_top = rad.h + gap2 + theta;
        let ink_bottom = y_top - surd_h;

        let (mut x0, mut index) = (0.0, None);
        let mut idx_x = 0.0;
        let mut idx_y = 0.0;
        if has_index {
            let ib = self.node(n.children[0], Style { level: 3, cramped: false }, None);
            let kb = c.radical_kern_before * s;
            let ka = c.radical_kern_after * s;
            idx_x = kb.max(0.0);
            x0 = idx_x + ib.w + ka;
            if x0 < 0.0 {
                idx_x -= x0;
                x0 = 0.0;
            }
            idx_y = ink_bottom + c.radical_degree_raise * surd_h + ib.d;
            index = Some(ib);
        }
        let mut out = LBox { w: x0 + surd_w + rad.w, h: y_top + c.radical_extra * s, d: rad.d.max(-ink_bottom), ..Default::default() };
        if let Some(ib) = index {
            out.h = out.h.max(idx_y + ib.h);
            out.push(ib, idx_x, idx_y);
        }
        for it in surd_items {
            let mut it = it;
            if let Item::Glyph { x, y, .. } = &mut it {
                *x += x0;
                *y += y_top;
            }
            out.items.push(it);
        }
        let rule_x = x0 + (surd_xmax - theta * 0.5).min(surd_w);
        out.items.push(Item::Rule { node: id, x: rule_x, y: y_top - theta, w: x0 + surd_w + rad.w - rule_x, h: theta });
        out.push(rad, x0 + surd_w, 0.0);
        out
    }

    fn accent(&self, id: NodeId, ch: char, wide: bool, st: Style) -> LBox {
        let s = self.size(st);
        let f = self.f;
        let base = self.node(self.ast.node(id).children[0], st.cramp(), None);
        let Some(mut g) = f.glyph(ch) else { return base };
        if wide {
            let con = f.construction(g, false);
            let adv = |g: GlyphId| {
                let b = f.bbox(g);
                b[2] - b[0]
            };
            let want = base.w / s;
            if let Some(v) = con.variants.iter().find(|v| v.size >= want) {
                g = v.gid;
            } else if let Some(v) = con.variants.last() {
                g = v.gid;
            }
            let _ = adv;
        }
        let ab = f.bbox(g);
        let acc_attach = match f.top_accent(g) {
            Some(a) => a * s,
            None => (ab[0] + ab[2]) / 2.0 * s,
        };
        let base_attach = base.attach.unwrap_or(base.w / 2.0);
        let ay = (base.h - f.c.accent_base_height * s).max(0.0);
        let ax = if wide { (base.w - (ab[0] + ab[2]) * s) / 2.0 } else { base_attach - acc_attach };
        let mut out = LBox { w: base.w, h: base.h.max(ay + ab[3] * s), d: base.d, ..Default::default() };
        out.push(base, 0.0, 0.0);
        out.items.push(Item::Glyph { node: id, ch, gid: g, size: s, x: ax, y: ay });
        out
    }

    fn bar(&self, id: NodeId, over: bool, st: Style) -> LBox {
        let s = self.size(st);
        let c = &self.f.c;
        let base = self.node(self.ast.node(id).children[0], if over { st.cramp() } else { st }, None);
        let mut out = LBox { w: base.w, h: base.h, d: base.d, ..Default::default() };
        let w = base.w;
        if over {
            let gap = c.overbar_gap * s;
            let th = c.overbar_rule * s;
            let y = base.h + gap;
            out.h = base.h + gap + th + c.overbar_extra * s;
            out.push(base, 0.0, 0.0);
            out.items.push(Item::Rule { node: id, x: 0.0, y, w, h: th });
        } else {
            let gap = c.underbar_gap * s;
            let th = c.underbar_rule * s;
            out.d = base.d + gap + th + c.underbar_extra * s;
            let y = -(base.d + gap + th);
            out.push(base, 0.0, 0.0);
            out.items.push(Item::Rule { node: id, x: 0.0, y, w, h: th });
        }
        out
    }

    /// Horizontally stretched glyph of width about `target` em (unscaled): the smallest size
    /// variant that is long enough, else an assembly from parts. Returns items at origin x=0, y=`dy`, and the width.
    fn stretch_h(&self, node: NodeId, ch: char, target: f32, s: f32, dy: f32) -> (Vec<Item>, f32) {
        let f = self.f;
        let Some(base) = f.glyph(ch) else { return (Vec::new(), 0.0) };
        let con = f.construction(base, false);
        let mut cands: Vec<(GlyphId, f32)> = vec![(base, f.advance(base))];
        cands.extend(con.variants.iter().filter(|v| v.gid != base).map(|v| (v.gid, v.size)));
        let one = |g: GlyphId| (vec![Item::Glyph { node, ch, gid: g, size: s, x: 0.0, y: dy }], f.advance(g) * s);
        if let Some(&(g, _)) = cands.iter().find(|c| c.1 >= target) {
            return one(g);
        }
        let parts = &con.parts;
        if parts.is_empty() {
            return one(cands.last().map(|c| c.0).unwrap_or(base));
        }
        let mo = f.min_overlap();
        let mut seq: Vec<usize> = Vec::new();
        let mut reps = 1;
        loop {
            seq.clear();
            for (i, p) in parts.iter().enumerate() {
                for _ in 0..(if p.extender { reps } else { 1 }) {
                    seq.push(i);
                }
            }
            let sum: f32 = seq.iter().map(|&i| parts[i].full).sum();
            if sum - (seq.len() as f32 - 1.0) * mo >= target || reps >= 64 || !parts.iter().any(|p| p.extender) {
                break;
            }
            reps += 1;
        }
        let sum: f32 = seq.iter().map(|&i| parts[i].full).sum();
        let mut o = mo;
        if seq.len() > 1 {
            let max_o = seq.windows(2).map(|w| parts[w[0]].end_conn.min(parts[w[1]].start_conn)).fold(f32::MAX, f32::min).max(mo);
            o = ((sum - target) / (seq.len() as f32 - 1.0)).clamp(mo, max_o);
        }
        let total = sum - (seq.len() as f32 - 1.0) * o;
        let mut items = Vec::new();
        let mut pos = 0.0;
        for &i in &seq {
            let p = parts[i];
            items.push(Item::Glyph { node, ch, gid: p.gid, size: s, x: pos * s, y: dy });
            pos += p.full - o;
        }
        (items, total * s)
    }

    fn xarrow(&self, id: NodeId, kind: ArrowKind, has_below: bool, st: Style) -> LBox {
        let n = self.ast.node(id);
        let s = self.size(st);
        let above = self.node(n.children[0], st.sup(), None);
        let below = if has_below { Some(self.node(n.children[1], st.sub(), None)) } else { None };
        let label_w = above.w.max(below.as_ref().map_or(0.0, |b| b.w));
        let width = (label_w + 0.8 * s).max(1.5 * s);
        let shafts: Vec<(char, f32)> = match kind {
            ArrowKind::Right => vec![('\u{2192}', 0.0)],
            ArrowKind::Left => vec![('\u{2190}', 0.0)],
            ArrowKind::Both => vec![('\u{2194}', 0.0)],
            ArrowKind::Harpoons => vec![('\u{21C0}', 0.075 * s), ('\u{21BD}', -0.075 * s)],
        };
        let mut out = LBox::default();
        let (mut top, mut bot) = (0.0f32, 0.0f32);
        let mut width = width;
        let mut built = Vec::new();
        for (ch, dy) in shafts {
            let (items, w) = self.stretch_h(id, ch, width / s, s, dy);
            // An assembly cannot be shorter than its parts allow: the box follows the real length.
            width = width.max(w);
            built.push(items);
        }
        out.w = width;
        for items in built {
            for it in &items {
                if let Item::Glyph { gid, x, y, .. } = *it {
                    let b = self.f.bbox(gid);
                    top = top.max(b[3] * s + y);
                    bot = bot.max(-(b[1] * s) - y);
                    let _ = x;
                }
            }
            out.items.extend(items);
        }
        out.h = top;
        out.d = bot;
        let gap = 0.12 * s;
        let aw = above.w;
        let (ad, ah) = (above.d, above.h);
        if ah + ad > 0.0 {
            out.h = top + gap + ad + ah;
            out.push(above, (width - aw) / 2.0, top + gap + ad);
        }
        if let Some(b) = below {
            let bw = b.w;
            let (bh, bd) = (b.h, b.d);
            out.d = bot + gap + bh + bd;
            out.push(b, (width - bw) / 2.0, -(bot + gap + bh));
        }
        out
    }

    fn matrix(&self, id: NodeId, env: MatrixEnv, rows: usize, cols: usize, st: Style) -> LBox {
        let n = self.ast.node(id);
        let cell_style = Style { level: st.level.max(1), cramped: false };
        let s = self.size(cell_style);
        let axis = self.f.c.axis_height * s;
        let mut cells: Vec<LBox> = n.children.iter().map(|&c| self.node(c, cell_style, None)).collect();
        let (strut_h, strut_d) = (0.84 * s, 0.36 * s);
        let mut row_h = vec![strut_h; rows];
        let mut row_d = vec![strut_d; rows];
        let mut col_w = vec![0.0f32; cols];
        for (i, b) in cells.iter().enumerate() {
            let (r, c) = (i / cols, i % cols);
            row_h[r] = row_h[r].max(b.h);
            row_d[r] = row_d[r].max(b.d);
            col_w[c] = col_w[c].max(b.w);
        }
        let colsep = 1.0 * s;
        let grid_w: f32 = col_w.iter().sum::<f32>() + colsep * (cols as f32 - 1.0);
        let total: f32 = row_h.iter().sum::<f32>() + row_d.iter().sum::<f32>();
        let top = axis + total / 2.0;
        let mut col_x = vec![0.0f32; cols];
        for c in 1..cols {
            col_x[c] = col_x[c - 1] + col_w[c - 1] + colsep;
        }
        let mut row_base = vec![0.0f32; rows];
        let mut y = top;
        for r in 0..rows {
            y -= row_h[r];
            row_base[r] = y;
            y -= row_d[r];
        }
        let (open, close) = match env {
            MatrixEnv::Plain => (None, None),
            MatrixEnv::Paren => (Some('('), Some(')')),
            MatrixEnv::Bracket => (Some('['), Some(']')),
            MatrixEnv::Brace => (Some('{'), Some('}')),
            MatrixEnv::VBar => (Some('|'), Some('|')),
            MatrixEnv::DoubleVBar => (Some('\u{2016}'), Some('\u{2016}')),
            MatrixEnv::Cases => (Some('{'), None),
        };
        let target = self.delim_target(top, -(top - total), axis, s);
        let pad = s / 6.0;
        let mut out = LBox::default();
        let mut x = 0.0;
        let ob = match open {
            Some(ch) => self.delim_box(id, ch, target, cell_style),
            None => LBox::default(),
        };
        out.h = ob.h;
        out.d = ob.d;
        x += ob.w;
        out.push(ob, 0.0, 0.0);
        x += pad;
        for (i, b) in cells.drain(..).enumerate() {
            let (r, c) = (i / cols, i % cols);
            let dx = if env == MatrixEnv::Cases { 0.0 } else { (col_w[c] - b.w) / 2.0 };
            out.push(b, x + col_x[c] + dx, row_base[r]);
        }
        x += grid_w + pad;
        out.h = out.h.max(top);
        out.d = out.d.max(-(top - total));
        let cb = match close {
            Some(ch) => self.delim_box(id, ch, target, cell_style),
            None => LBox::default(),
        };
        out.h = out.h.max(cb.h);
        out.d = out.d.max(cb.d);
        let cw = cb.w;
        out.push(cb, x, 0.0);
        out.w = x + cw;
        out
    }
}
