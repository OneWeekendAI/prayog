//! Tier 2 `combinatorics` (toolset graph): counting pictures. "pascal" draws Pascal's triangle (1..=14 rows) row by row,
//! each row fading in with the row above (its parents) lit up, and can mark the even entries, show the row sums 2^n or
//! single out C(n, k). "arrangements" lists every permutation P(n, r) or combination C(n, r) of up to 6 labels as small
//! chips (first 120 shown, the true count always in the caption). The counting (factorial, perm, comb, binomial rows,
//! lexicographic generators) is pure functions other tools can reuse.
//! Built ONLY from tier-1 tools (`shape_rect`, `text_add`, `group_create`, `anim_fade_in`, `anim_recolor`).
use super::build::*;
use super::linear::want_id;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};

// ---------------------------------------------------------------- pure counting

/// n! as a checked u128 (fails above 34!).
pub fn factorial(n: u32) -> std::result::Result<u128, String> {
    (1..=n as u128).try_fold(1u128, |acc, k| acc.checked_mul(k)).ok_or_else(|| format!("{n}! does not fit in 128 bits"))
}

/// P(n, r) = n (n-1) ... (n-r+1).
pub fn perm(n: u32, r: u32) -> std::result::Result<u128, String> {
    if r > n {
        return Err(format!("r = {r} is larger than n = {n}"));
    }
    ((n - r + 1)..=n).try_fold(1u128, |acc, k| acc.checked_mul(k as u128)).ok_or_else(|| format!("P({n},{r}) does not fit in 128 bits"))
}

/// C(n, r), built up as C(n, i+1) = C(n, i) (n-i) / (i+1) so every step stays an integer.
pub fn comb(n: u32, r: u32) -> std::result::Result<u128, String> {
    if r > n {
        return Err(format!("r = {r} is larger than n = {n}"));
    }
    let r = r.min(n - r);
    let mut c = 1u128;
    for i in 0..r {
        c = c.checked_mul((n - i) as u128).ok_or_else(|| format!("C({n},{r}) does not fit in 128 bits"))? / (i as u128 + 1);
    }
    Ok(c)
}

/// Row n of Pascal's triangle: C(n, 0) ... C(n, n).
pub fn binomial_row(n: u32) -> std::result::Result<Vec<u128>, String> {
    (0..=n).map(|k| comb(n, k)).collect()
}

/// All ordered selections of r of the indices 0..n, in lexicographic order.
pub fn permutations(n: usize, r: usize) -> Vec<Vec<usize>> {
    fn go(n: usize, r: usize, cur: &mut Vec<usize>, used: &mut Vec<bool>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == r {
            out.push(cur.clone());
            return;
        }
        for i in 0..n {
            if !used[i] {
                used[i] = true;
                cur.push(i);
                go(n, r, cur, used, out);
                cur.pop();
                used[i] = false;
            }
        }
    }
    let mut out = vec![];
    if r <= n {
        go(n, r, &mut vec![], &mut vec![false; n], &mut out);
    }
    out
}

/// All r-subsets of the indices 0..n (each ascending), in lexicographic order.
pub fn combinations(n: usize, r: usize) -> Vec<Vec<usize>> {
    fn go(n: usize, r: usize, from: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == r {
            out.push(cur.clone());
            return;
        }
        for i in from..n {
            cur.push(i);
            go(n, r, i + 1, cur, out);
            cur.pop();
        }
    }
    let mut out = vec![];
    if r <= n {
        go(n, r, 0, &mut vec![], &mut out);
    }
    out
}

/// Positions k of the even entries of a row.
pub fn even_positions(row: &[u128]) -> Vec<usize> {
    row.iter().enumerate().filter(|(_, v)| v.is_multiple_of(2)).map(|(k, _)| k).collect()
}

// ---------------------------------------------------------------- args

shape_args!(
    CombinatoricsArgs {
        /// "pascal" | "arrangements" | "tree".
        mode: String,
        /// pascal: number of rows (1..=14), row 0 is the single 1.
        rows: Option<u32>,
        /// pascal: "evens" | "row_sums" | {"n": 6, "k": 2} (marks C(n, k) and shows the sum 2^n of its row).
        highlight: Option<Value>,
        /// arrangements: 1..=6 distinct labels.
        items: Option<Vec<String>>,
        /// arrangements: how many labels are chosen (default all of them).
        r: Option<u32>,
        /// arrangements: true (default) = order matters (permutations P(n, r)), false = combinations C(n, r).
        order: Option<bool>,
        /// tree: the branching count of each level, e.g. [3, 2, 2] (1 to 5 levels, each 1..=6, at most 60 leaves).
        levels: Option<Vec<u32>>,
        /// tree: optional branch labels per level, e.g. [["A","B","C"],["x","y"],["0","1"]] (default 1, 2, 3 ...); each list needs as many labels as its level has branches.
        labels: Option<Vec<Vec<String>>>,
        /// Canvas region [x, y, w, h] the drawing uses (default [40, 130, 1200, 540]).
        rect: Option<[f64; 4]>,
        /// Seconds per row (default 0.7).
        step_time: Option<f64>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("combinatorics", "graph", 2, "Counting pictures, by `mode`. \"tree\": a tree of choices left to right from `levels` (the branching count per level, e.g. [3, 2, 2], 1 to 5 levels of 1..=6 branches, at most 60 leaves) with optional branch `labels` per level; each leaf is an outcome labelled by its path, the caption shows the product rule \"3 x 2 x 2 = 12\". Returns data {count (leaves = product), nodes (1 + 3 + 6 + 12 = 22), levels, outcomes: [label, ...]}; ids <id>_n<level>_<i> nodes (level 0 is the root) / <id>_e<level>_<i> edges / <id>_b<level>_<i> branch labels / <id>_o<i> outcomes / <id>_cap. \"pascal\": Pascal's triangle of `rows` rows (1..=14) as centred number cells; the rows appear one after another and the row above (the parents) lights up while a row fades in. `highlight`: \"evens\" marks the even entries, \"row_sums\" writes the row sum 2^n after every row, {n, k} marks C(n, k) and shows 2^n for its row; a caption states what is marked. Returns data {rows:[[...]], row_sums:[...], marked:[[n,k]...] (evens / {n,k}), caption}. \"arrangements\": `items` (1..=6 distinct labels), `r` (default all), `order` true (default) = permutations P(n, r), false = combinations C(n, r); every arrangement is a small labelled chip in a grid (at most 120 shown, in lexicographic order of the items as given), animated in rows, caption \"P(4,2)=12\" or \"C(5,2)=10\" with the true total. Returns data {count, formula, list (first 120 arrangements, each a list of labels)}. Ids: <id>_c<n>_<k> (cell text) / <id>_m<n>_<k> (marker) / <id>_s<n> (row sum) / <id>_cap (pascal); <id>_ch<i> (chip box) / <id>_t<i> (chip text) / <id>_cap (arrangements); the whole drawing is group <id>.", CombinatoricsArgs, r#"{"mode":"pascal","rows":8,"highlight":{"n":6,"k":2}}"#, combinatorics)]
}

// ---------------------------------------------------------------- helpers

struct Maker<'a> {
    ids: Vec<String>,
    caller: &'a str,
}
impl Maker<'_> {
    fn make(&mut self, s: &mut Session, tool: &str, id: String, mut args: Value) -> Result<()> {
        args["id"] = json!(id);
        call_nested(s, self.caller, tool, args)?;
        self.ids.push(id);
        Ok(())
    }
    fn anim(&self, s: &mut Session, tool: &str, target: &str, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, tool, json!({"target": target, "start": r3(start), "duration": r3(dur)}))?;
        Ok(())
    }
    fn recolor(&self, s: &mut Session, target: &str, to: &str, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, "anim_recolor", json!({"target": target, "to": to, "start": r3(start), "duration": r3(dur)}))?;
        Ok(())
    }
}

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

fn finish(s: &mut Session, mk: Maker, c: &Common, base: &str, summary: String, data: Value) -> Result<Outcome> {
    let mut g = json!({"ids": mk.ids, "id": base});
    if let Some(l) = &c.label {
        g["label"] = json!(l);
    }
    if let Some(gr) = &c.group {
        g["group"] = json!(gr);
    }
    if let Some(rv) = c.reveal {
        g["reveal"] = json!(rv);
    }
    let o = call_nested(s, mk.caller, "group_create", g)?;
    let mut out = Outcome::new(format!("{summary} as group `{base}`")).created(o.created);
    out.data = data;
    Ok(out)
}

fn text(at: [f64; 2], t: &str, size: f64, align: &str, color: &str) -> Value {
    json!({"text": t, "at": at, "size": r3(size), "align": align, "style": {"color": color}})
}

fn check_rect(r: [f64; 4]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[2] > 400.0 && r[3] > 300.0 {
        Ok(())
    } else {
        Err(ToolError(format!("rect {r:?} must be [x, y, w, h] with w > 400 and h > 300")))
    }
}

fn only(a: &CombinatoricsArgs, allowed: &[&str]) -> Result<()> {
    let given = [("rows", a.rows.is_some()), ("highlight", a.highlight.is_some()), ("items", a.items.is_some()), ("r", a.r.is_some()), ("order", a.order.is_some()), ("levels", a.levels.is_some()), ("labels", a.labels.is_some())];
    for (k, g) in given {
        if g && !allowed.contains(&k) {
            return Err(ToolError(format!("`{k}` is not used by mode \"{}\"", a.mode)));
        }
    }
    Ok(())
}

fn combinatorics(s: &mut Session, a: CombinatoricsArgs) -> Result<Outcome> {
    if !matches!(a.mode.as_str(), "pascal" | "arrangements" | "tree") {
        return Err(ToolError(format!("unknown mode `{}` (pascal, arrangements or tree)", a.mode)));
    }
    if a.step_time.is_some_and(|t| !(t.is_finite() && (0.02..=10.0).contains(&t))) {
        return Err("step_time must be between 0.02 and 10 seconds".into());
    }
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    let r = a.rect.unwrap_or([40.0, 130.0, 1200.0, 540.0]);
    check_rect(r)?;
    if a.mode == "pascal" {
        only(&a, &["rows", "highlight"])?;
        pascal_mode(s, a, r)
    } else if a.mode == "tree" {
        only(&a, &["levels", "labels"])?;
        tree_mode(s, a, r)
    } else {
        only(&a, &["items", "r", "order"])?;
        arrangements_mode(s, a, r)
    }
}

fn t_begin(s: &Session, a: &CombinatoricsArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

// ---------------------------------------------------------------- pascal

enum Hi {
    None,
    Evens,
    RowSums,
    Cell(u32, u32),
}

fn parse_highlight(v: &Option<Value>, rows: u32) -> Result<Hi> {
    let Some(v) = v else { return Ok(Hi::None) };
    match v {
        Value::Null => Ok(Hi::None),
        Value::String(t) if t == "evens" => Ok(Hi::Evens),
        Value::String(t) if t == "row_sums" => Ok(Hi::RowSums),
        Value::Object(o) => {
            let get = |k: &str| o.get(k).and_then(Value::as_u64).filter(|v| *v < 1000).ok_or_else(|| ToolError(format!("highlight needs whole numbers `n` and `k`, missing or bad `{k}`")));
            let (n, k) = (get("n")? as u32, get("k")? as u32);
            if n >= rows {
                return Err(ToolError(format!("highlight n = {n} is outside the {rows} rows (rows are numbered from 0)")));
            }
            if k > n {
                return Err(ToolError(format!("highlight k = {k} must be at most n = {n}")));
            }
            Ok(Hi::Cell(n, k))
        }
        _ => Err("highlight must be \"evens\", \"row_sums\" or {\"n\": .., \"k\": ..}".into()),
    }
}

fn pascal_mode(s: &mut Session, a: CombinatoricsArgs, r: [f64; 4]) -> Result<Outcome> {
    let nrows = a.rows.ok_or("pascal needs `rows` (1..=14)")?;
    if !(1..=14).contains(&nrows) {
        return Err(ToolError(format!("rows = {nrows} must be between 1 and 14")));
    }
    let hi = parse_highlight(&a.highlight, nrows)?;
    let com = a.common();
    let base = want_id(s, &com, "pascal")?;
    let t0 = t_begin(s, &a);
    let dt = a.step_time.unwrap_or(0.7);
    let rows: Vec<Vec<u128>> = (0..nrows).map(|n| binomial_row(n).map_err(ToolError)).collect::<Result<_>>()?;
    let sums: Vec<u128> = rows.iter().map(|row| row.iter().sum()).collect();
    let nf = nrows as f64;
    let cap_h = 56.0;
    let sum_w = if matches!(hi, Hi::RowSums | Hi::Cell(..)) { 150.0 } else { 0.0 };
    let cw = ((r[2] - sum_w) / nf).min(100.0);
    let rh = ((r[3] - cap_h) / nf).min(60.0);
    let digits = rows.last().and_then(|row| row.iter().max()).map_or(1, |m| m.to_string().len()) as f64;
    let size = (rh * 0.5).min(cw * 0.92 / (digits * 0.62)).clamp(9.0, 30.0);
    let cx = r[0] + (r[2] - sum_w) / 2.0;
    let pos = |n: u32, k: u32| -> [f64; 2] { [r3(cx + (k as f64 - n as f64 / 2.0) * cw), r3(r[1] + (n as f64 + 0.5) * rh)] };
    let sum_x = r3(r[0] + r[2] - sum_w + 20.0);
    let mut marked: Vec<[u32; 2]> = vec![];
    let mut cap = format!("Pascal's triangle, rows 0 to {}", nrows - 1);
    match hi {
        Hi::Evens => {
            for (n, row) in rows.iter().enumerate() {
                marked.extend(even_positions(row).into_iter().map(|k| [n as u32, k as u32]));
            }
            cap = format!("{} even entries", marked.len());
        }
        Hi::Cell(n, k) => {
            marked.push([n, k]);
            cap = format!("C({n},{k}) = {}     row {n} sums to 2^{n} = {}", rows[n as usize][k as usize], sums[n as usize]);
        }
        Hi::RowSums => cap = "row n sums to 2^n".into(),
        Hi::None => {}
    }
    let out = s.batch("combinatorics", |s| {
        let mut mk = Maker { ids: vec![], caller: "combinatorics" };
        for (n, row) in rows.iter().enumerate() {
            let n = n as u32;
            let ts = t0 + n as f64 * dt;
            for (k, v) in row.iter().enumerate() {
                let k = k as u32;
                let p = pos(n, k);
                let id = format!("{base}_c{n}_{k}");
                mk.make(s, "text_add", id.clone(), text([p[0], r3(p[1] + size * 0.35)], &v.to_string(), size, "center", "primary"))?;
                mk.anim(s, "anim_fade_in", &id, ts, dt * 0.6)?;
            }
            if n > 0 {
                for k in 0..n {
                    let id = format!("{base}_c{}_{k}", n - 1);
                    mk.recolor(s, &id, "warn", ts, dt * 0.25)?;
                    mk.recolor(s, &id, "primary", ts + dt * 0.7, dt * 0.25)?;
                }
            }
        }
        let tf = t0 + nf * dt + 0.2;
        let sum_rows: Vec<u32> = match hi {
            Hi::RowSums => (0..nrows).collect(),
            Hi::Cell(n, _) => vec![n],
            _ => vec![],
        };
        for n in sum_rows {
            let id = format!("{base}_s{n}");
            let y = pos(n, 0)[1] + size * 0.35;
            mk.make(s, "text_add", id.clone(), text([sum_x, r3(y)], &format!("= 2^{n} = {}", sums[n as usize]), (size * 0.8).max(9.0), "left", "accent"))?;
            mk.anim(s, "anim_fade_in", &id, tf, 0.5)?;
        }
        for [n, k] in &marked {
            let id = format!("{base}_m{n}_{k}");
            let (col, op) = if matches!(hi, Hi::Evens) { ("a", 0.3) } else { ("good", 0.4) };
            mk.make(s, "shape_rect", id.clone(), json!({"at": pos(*n, *k), "width": r3(cw * 0.86), "height": r3(rh * 0.86), "anchor": "center", "style": {"color": col, "fill": col, "fill_opacity": op, "width": 2}}))?;
            mk.anim(s, "anim_fade_in", &id, tf, 0.5)?;
        }
        mk.make(s, "text_add", format!("{base}_cap"), text([r3(r[0] + r[2] / 2.0), r3(r[1] + r[3] - 20.0)], &cap, 28.0, "center", "good"))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_cap"), tf + 0.2, 0.5)?;
        let data = json!({
            "rows": rows.iter().map(|row| row.iter().map(|v| json!(*v as u64)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "row_sums": sums.iter().map(|v| json!(*v as u64)).collect::<Vec<_>>(),
            "marked": marked,
            "caption": cap,
            "start": t0,
            "end": r3(tf + 1.2),
        });
        finish(s, mk, &com, &base, format!("Pascal's triangle, {nrows} row(s)"), data)
    })?;
    Ok(out)
}

// ---------------------------------------------------------------- arrangements

fn arrangements_mode(s: &mut Session, a: CombinatoricsArgs, r: [f64; 4]) -> Result<Outcome> {
    let items = a.items.clone().ok_or("arrangements needs `items` (1..=6 labels)")?;
    let n = items.len();
    if !(1..=6).contains(&n) {
        return Err(ToolError(format!("{n} items given; arrangements takes 1 to 6")));
    }
    for (i, t) in items.iter().enumerate() {
        if t.trim().is_empty() || t.chars().count() > 8 {
            return Err(ToolError(format!("item {i} (`{t}`) must be 1 to 8 characters")));
        }
        if items[..i].contains(t) {
            return Err(ToolError(format!("duplicate item `{t}`: the labels must be distinct")));
        }
    }
    let pick = a.r.unwrap_or(n as u32);
    if pick as usize > n {
        return Err(ToolError(format!("r = {pick} is larger than the number of items {n}")));
    }
    let ordered = a.order.unwrap_or(true);
    let com = a.common();
    let base = want_id(s, &com, "arr")?;
    let t0 = t_begin(s, &a);
    let dt = a.step_time.unwrap_or(0.7);
    let (count, name, all) = if ordered {
        (perm(n as u32, pick).map_err(ToolError)?, "P", permutations(n, pick as usize))
    } else {
        (comb(n as u32, pick).map_err(ToolError)?, "C", combinations(n, pick as usize))
    };
    debug_assert_eq!(count as usize, all.len());
    let formula = format!("{name}({n},{pick})={count}");
    let sep = if items.iter().any(|t| t.chars().count() > 1) { " " } else { "" };
    let list: Vec<Vec<String>> = all.iter().take(120).map(|v| v.iter().map(|i| items[*i].clone()).collect()).collect();
    let shown = list.len();
    let strs: Vec<String> = list.iter().map(|v| v.join(sep)).collect();
    let chars = strs.iter().map(|t| t.chars().count()).max().unwrap_or(1).max(1) as f64;
    let cap_h = 56.0;
    let gap = 8.0;
    let ratio = (0.5 * chars + 1.0).max(1.7);
    // the biggest chips; among equally big ones the grid whose shape is closest to the rectangle's
    let fit = |c: usize| ((r[3] - cap_h) / shown.div_ceil(c) as f64 - gap).min((r[2] / c as f64 - gap) / ratio).min(56.0);
    let best = (1..=shown).map(fit).fold(0.0, f64::max);
    let shape = |c: usize| {
        let (h, rw) = (fit(c), shown.div_ceil(c) as f64);
        ((c as f64 * (h * ratio + gap)) / (rw * (h + gap)) / (r[2] / (r[3] - cap_h))).ln().abs()
    };
    let cols = (1..=shown).filter(|c| fit(*c) >= best - 1e-9).min_by(|x, y| shape(*x).total_cmp(&shape(*y))).unwrap_or(1);
    let rws = shown.div_ceil(cols);
    let h = best.max(10.0);
    let w = h * ratio;
    let size = (h * 0.55).min(w * 0.9 / (chars * 0.62)).max(8.0);
    let (gw, gh) = (cols as f64 * (w + gap) - gap, rws as f64 * (h + gap) - gap);
    let (gx, gy) = (r[0] + (r[2] - gw) / 2.0, r[1] + ((r[3] - cap_h - gh) / 2.0).max(0.0));
    let out = s.batch("combinatorics", |s| {
        let mut mk = Maker { ids: vec![], caller: "combinatorics" };
        for (i, t) in strs.iter().enumerate() {
            let (row, col) = (i / cols, i % cols);
            let c = [r3(gx + col as f64 * (w + gap) + w / 2.0), r3(gy + row as f64 * (h + gap) + h / 2.0)];
            let ts = t0 + row as f64 * dt;
            mk.make(s, "shape_rect", format!("{base}_ch{i}"), json!({"at": c, "width": r3(w), "height": r3(h), "anchor": "center", "style": {"color": "b", "fill": "b", "fill_opacity": 0.2, "width": 1.5}}))?;
            mk.make(s, "text_add", format!("{base}_t{i}"), text([c[0], r3(c[1] + size * 0.35)], t, size, "center", "primary"))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_ch{i}"), ts, dt * 0.6)?;
            mk.anim(s, "anim_fade_in", &format!("{base}_t{i}"), ts, dt * 0.6)?;
        }
        let tf = t0 + rws as f64 * dt + 0.2;
        let cap = if count as usize > shown { format!("{formula}  (first {shown} shown)") } else { formula.clone() };
        mk.make(s, "text_add", format!("{base}_cap"), text([r3(r[0] + r[2] / 2.0), r3(r[1] + r[3] - 20.0)], &cap, 30.0, "center", "good"))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_cap"), tf, 0.5)?;
        let data = json!({"count": count as u64, "formula": formula, "list": list, "start": t0, "end": r3(tf + 1.2)});
        finish(s, mk, &com, &base, format!("{formula}: {shown} arrangement(s) shown"), data)
    })?;
    Ok(out)
}

// ---------------------------------------------------------------- tree

/// Number of nodes (root included) of a tree with these branching counts: 1 + b1 + b1 b2 + ...
pub fn tree_node_count(levels: &[u32]) -> u128 {
    let mut level = 1u128;
    let mut total = 1u128;
    for b in levels {
        level = level.saturating_mul(*b as u128);
        total = total.saturating_add(level);
    }
    total
}

/// Leaves of the tree (the product of the branching counts).
pub fn tree_leaf_count(levels: &[u32]) -> u128 {
    levels.iter().fold(1u128, |acc, b| acc.saturating_mul(*b as u128))
}

fn tree_mode(s: &mut Session, a: CombinatoricsArgs, r: [f64; 4]) -> Result<Outcome> {
    let levels = a.levels.clone().ok_or("tree needs `levels`, the branching count of each level, e.g. [3, 2, 2]")?;
    if !(1..=5).contains(&levels.len()) || levels.iter().any(|b| !(1..=6).contains(b)) {
        return Err("levels needs 1 to 5 entries, each between 1 and 6".into());
    }
    let leaves = tree_leaf_count(&levels) as usize;
    if leaves > 60 {
        return Err(ToolError(format!("{leaves} leaves: the tree shows at most 60")));
    }
    let labels: Vec<Vec<String>> = match &a.labels {
        None => levels.iter().map(|b| (1..=*b).map(|k| k.to_string()).collect()).collect(),
        Some(l) => {
            if l.len() != levels.len() || l.iter().zip(&levels).any(|(x, b)| x.len() != *b as usize) {
                return Err("labels needs one list per level with exactly as many labels as that level has branches".into());
            }
            if l.iter().flatten().any(|t| t.trim().is_empty() || t.chars().count() > 8) {
                return Err("every label must be 1 to 8 characters".into());
            }
            l.clone()
        }
    };
    let sep = if labels.iter().flatten().any(|t| t.chars().count() > 1) { " " } else { "" };
    let com = a.common();
    let base = want_id(s, &com, "tree")?;
    let t0 = t_begin(s, &a);
    let dt = a.step_time.unwrap_or(0.7);
    let depth = levels.len();
    let nodes_total = tree_node_count(&levels) as usize;
    let cap_h = 56.0;
    let out_w = 40.0 + 14.0 * depth as f64 * if sep.is_empty() { 1.0 } else { 3.0 };
    let (x0, x1) = (r[0] + 30.0, r[0] + r[2] - out_w - 30.0);
    let dx = (x1 - x0) / depth as f64;
    let (y0, ph) = (r[1] + 10.0, r[3] - cap_h - 20.0);
    let dy = ph / leaves as f64;
    // node positions per level: leaves evenly spaced, a parent sits at the mean of its children
    let mut ys: Vec<Vec<f64>> = vec![vec![]; depth + 1];
    ys[depth] = (0..leaves).map(|i| y0 + dy * (i as f64 + 0.5)).collect();
    for l in (0..depth).rev() {
        let b = levels[l] as usize;
        ys[l] = ys[l + 1].chunks(b).map(|c| c.iter().sum::<f64>() / b as f64).collect();
    }
    // the label path of every node (by level and index)
    let path = |l: usize, i: usize| -> Vec<String> {
        let mut idx = i;
        let mut out = vec![];
        for k in (0..l).rev() {
            out.push(labels[k][idx % levels[k] as usize].clone());
            idx /= levels[k] as usize;
        }
        out.reverse();
        out
    };
    let outcomes: Vec<String> = (0..leaves).map(|i| path(depth, i).join(sep)).collect();
    let rad = (dy * 0.3).clamp(3.0, 9.0);
    let size = (dy * 0.55).clamp(14.0, 26.0);
    let out = s.batch("combinatorics", |s| {
        let mut mk = Maker { ids: vec![], caller: "combinatorics" };
        let px = |l: usize| r3(x0 + dx * l as f64);
        mk.make(s, "shape_point", format!("{base}_n0_0"), json!({"at": [px(0), r3(ys[0][0])], "radius": r3(rad + 2.0), "style": {"color": "warn"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_n0_0"), t0, 0.4)?;
        for l in 1..=depth {
            let ts = t0 + 0.4 + (l - 1) as f64 * dt;
            let b = levels[l - 1] as usize;
            for (i, y) in ys[l].iter().enumerate() {
                let py = r3(ys[l - 1][i / b]);
                let eid = format!("{base}_e{l}_{i}");
                mk.make(s, "shape_segment", eid.clone(), json!({"from": [px(l - 1), py], "to": [px(l), r3(*y)], "style": {"color": "muted", "width": 2.5}}))?;
                mk.anim(s, "anim_draw", &eid, ts, dt * 0.8)?;
                let nid = format!("{base}_n{l}_{i}");
                mk.make(s, "shape_point", nid.clone(), json!({"at": [px(l), r3(*y)], "radius": r3(rad), "style": {"color": if l == depth { "good" } else { "primary" }}}))?;
                mk.anim(s, "anim_fade_in", &nid, ts + dt * 0.5, dt * 0.4)?;
                let bid = format!("{base}_b{l}_{i}");
                let (mx, my) = ((px(l - 1) + px(l)) / 2.0, (py + y) / 2.0);
                mk.make(s, "text_add", bid.clone(), text([r3(mx), r3(my - 6.0)], &labels[l - 1][i % b], (size * 0.75).max(20.0), "center", "accent"))?;
                mk.anim(s, "anim_fade_in", &bid, ts + dt * 0.3, dt * 0.5)?;
            }
        }
        let tl = t0 + 0.4 + depth as f64 * dt;
        for (i, o) in outcomes.iter().enumerate() {
            let oid = format!("{base}_o{i}");
            mk.make(s, "text_add", oid.clone(), text([r3(px(depth) + rad + 12.0), r3(ys[depth][i] + size * 0.35)], o, size, "left", "primary"))?;
            mk.anim(s, "anim_fade_in", &oid, tl, 0.5)?;
        }
        let prod = levels.iter().map(u32::to_string).collect::<Vec<_>>().join(" × ");
        let cap = format!("{prod} = {leaves} outcomes");
        mk.make(s, "text_add", format!("{base}_cap"), text([r3(r[0] + r[2] / 2.0), r3(r[1] + r[3] - 20.0)], &cap, 30.0, "center", "good"))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_cap"), tl + 0.4, 0.5)?;
        let data = json!({"count": leaves, "nodes": nodes_total, "levels": levels, "caption": cap, "outcomes": outcomes, "start": t0, "end": r3(tl + 1.6)});
        finish(s, mk, &com, &base, format!("choice tree {prod}: {leaves} leaves, {nodes_total} nodes"), data)
    })?;
    Ok(out)
}
