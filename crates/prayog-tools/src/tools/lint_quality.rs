//! Frame-quality lints that look at what is really drawn over time:
//! `empty_frame` (everything faded out between two beats), `lone_glyph` (the only thing on screen is one character)
//! and `text_over_curve` (a text box sits on a drawn graph or parametric curve).
use super::lint::Issue;
use crate::geometry::{placed_at, Rect};
use crate::scene::{find_object, kind_of};
use prayog_core::{frame_compiled, Compiled, Item};
use serde_json::Value;
use std::collections::BTreeMap;

/// Sampling step (s) for these lints.
pub const QUALITY_STEP: f64 = 0.1;
/// Anything above this opacity counts as visible.
pub const VISIBLE: f32 = 0.05;
/// A flagged state must last at least this many consecutive samples (so a one-frame cross-fade crossing is let through).
pub const MIN_RUN: usize = 2;
/// A curve counts as running through a text when this much of its length (in text heights) lies inside the text box.
pub const CURVE_INSIDE: f64 = 0.5;

fn is_caption(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption"))
}

pub(crate) fn is_axes(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| kind_of(o) == "axes")
}

/// Ids of the labels of vector arrows (children of a group labelled `vector ...`). A velocity or force arrow is drawn along
/// or beside the path of its body by design and its label rides at the arrow tip, so the label is not "text lying on a curve".
pub(crate) fn vector_labels(scene: &Value) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for o in crate::scene::arr(scene, "objects") {
        if kind_of(o) == "group" && o.get("label").and_then(Value::as_str).is_some_and(|l| l.starts_with("vector ")) {
            for c in o.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                if find_object(scene, c).is_some_and(|k| kind_of(k) == "text") {
                    out.insert(c.to_string());
                }
            }
        }
    }
    out
}

/// Visible characters of a text item or math object (`None` when the item is neither).
fn glyph_count(scene: &Value, it: &Item) -> Option<usize> {
    match it {
        Item::Text { text, shown, .. } => {
            let full: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            Some(shown.map_or(full.chars().count(), |n| full.chars().count().min(n as usize)))
        }
        Item::Shape { id, .. } => {
            let o = find_object(scene, id)?;
            let tex = o.get("tex").and_then(Value::as_str)?;
            Some(tex.chars().filter(|c| !c.is_whitespace()).count())
        }
        _ => None,
    }
}

/// Length of the polyline inside `r`, by sampling each segment.
pub(crate) fn length_inside(points: &[[f32; 2]], r: &Rect) -> f64 {
    let mut total = 0.0;
    for w in points.windows(2) {
        let (a, b) = ([w[0][0] as f64, w[0][1] as f64], [w[1][0] as f64, w[1][1] as f64]);
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let n = ((len / 2.0).ceil() as usize).max(1);
        for i in 0..n {
            let f = (i as f64 + 0.5) / n as f64;
            let (x, y) = (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f);
            if x > r.x0 && x < r.x1 && y > r.y0 && y < r.y1 {
                total += len / n as f64;
            }
        }
    }
    total
}

fn fmt_span(a: f64, b: f64) -> String {
    format!("{a:.1}s to {b:.1}s")
}

pub fn quality(cp: &Compiled, scene: &Value, duration: f64) -> Vec<Issue> {
    let mut issues = vec![];
    // empty frames: (first, last) of a run; lone glyphs: (id, first, last); text over curve: (text, curve) -> first time
    let mut empty_runs: Vec<(f64, f64)> = vec![];
    let (mut empty_start, mut empty_n): (f64, usize) = (0.0, 0);
    let mut seen_content = false;
    let mut lone: BTreeMap<String, (f64, f64, usize)> = BTreeMap::new();
    let mut lone_open: Option<(String, f64, f64, usize)> = None;
    let mut over: BTreeMap<(String, String), f64> = BTreeMap::new();
    let curve_ids: std::collections::HashSet<String> = crate::scene::arr(scene, "objects")
        .iter()
        .filter(|o| matches!(kind_of(o), "graph" | "parametric" | "derivative_graph"))
        .map(|o| crate::scene::obj_id(o).to_string())
        .collect();
    let vec_labels = vector_labels(scene);
    let mut tm = 0.0;
    while tm <= duration + 1e-9 {
        let items = frame_compiled(cp, tm);
        let vis: Vec<&Item> = items.iter().filter(|it| item_visible(it)).collect();
        // (a) empty frame between two moments with content
        if vis.is_empty() {
            if seen_content {
                if empty_n == 0 {
                    empty_start = tm;
                }
                empty_n += 1;
            }
        } else {
            if empty_n >= MIN_RUN {
                empty_runs.push((empty_start, tm));
            }
            empty_n = 0;
            seen_content = true;
        }
        // (b) lone glyph: the only visible thing besides captions is one character
        let mut ids: Vec<&str> = vis.iter().map(|it| item_id(it)).filter(|id| !is_caption(scene, id)).collect();
        ids.sort_unstable();
        ids.dedup();
        let glyph = match ids.as_slice() {
            [one] => vis.iter().find(|it| item_id(it) == *one).and_then(|it| glyph_count(scene, it)).filter(|&n| n <= 1).map(|_| one.to_string()),
            _ => None,
        };
        match (&mut lone_open, glyph) {
            (Some((id, _, last, n)), Some(g)) if *id == g => {
                *last = tm;
                *n += 1;
            }
            (open, g) => {
                if let Some((id, a, b, n)) = open.take() {
                    lone.entry(id).and_modify(|e| if n > e.2 { *e = (a, b, n) }).or_insert((a, b, n));
                }
                *open = g.map(|id| (id, tm, tm, 1));
            }
        }
        // (c) text over a drawn curve
        // axes tick labels are not placed text: they are meant to sit beside the grid and curves
        let texts: Vec<_> = placed_at(cp, tm).into_iter().filter(|p| p.is_text && p.opacity >= 0.5 && !p.id.is_empty() && !is_axes(scene, &p.id) && !vec_labels.contains(&p.id) && !p.id.contains("_ft_tl")).collect();
        if !texts.is_empty() {
            for it in &items {
                let Item::Path { id, points, opacity, closed: false, .. } = it else { continue };
                if *opacity < 0.5 || !curve_ids.contains(id) {
                    continue;
                }
                for t in texts.iter().filter(|t| t.id != *id) {
                    let h = (t.rect.y1 - t.rect.y0).max(1.0);
                    if length_inside(points, &t.rect) > CURVE_INSIDE * h {
                        over.entry((t.id.clone(), id.clone())).or_insert(tm);
                    }
                }
            }
        }
        tm += QUALITY_STEP;
    }
    if let Some((id, a, b, n)) = lone_open.take() {
        lone.entry(id).and_modify(|e| if n > e.2 { *e = (a, b, n) }).or_insert((a, b, n));
    }
    for (a, b) in empty_runs {
        issues.push(Issue { severity: "warning", code: "empty_frame", ids: vec![], message: format!("everything has faded out from {} while more is still to come: overlap the next reveal with the previous fade-out (start it a little earlier) or keep one object on screen", fmt_span(a, b)) });
    }
    for (id, (a, b, n)) in lone {
        if n >= MIN_RUN {
            issues.push(Issue { severity: "warning", code: "lone_glyph", ids: vec![id.clone()], message: format!("`{id}` is a single character and the only thing on screen from {}: reveal it together with the rest of its figure or equation, or show it later", fmt_span(a, b + QUALITY_STEP)) });
        }
    }
    for ((t, c), tm) in over {
        issues.push(Issue { severity: "warning", code: "text_over_curve", ids: vec![t.clone(), c.clone()], message: format!("text `{t}` sits on the curve `{c}` at t={tm:.1}s: move the text clear of the line (an offset beside the curve, or give it a background)") });
    }
    issues
}

#[allow(unreachable_patterns)]
fn item_visible(it: &Item) -> bool {
    match it {
        Item::Path { id, opacity, .. } | Item::Circle { id, opacity, .. } | Item::Text { id, opacity, .. } | Item::Shape { id, opacity, .. } => !id.is_empty() && *opacity > VISIBLE,
        _ => false,
    }
}

#[allow(unreachable_patterns)]
fn item_id(it: &Item) -> &str {
    match it {
        Item::Path { id, .. } | Item::Circle { id, .. } | Item::Text { id, .. } | Item::Shape { id, .. } => id,
        _ => "",
    }
}

/// Runs `(first empty sample, first sample with content)` where everything is faded out between two moments with content.
pub fn empty_spans(cp: &Compiled, duration: f64) -> Vec<(f64, f64)> {
    let mut runs = vec![];
    let (mut start, mut n, mut seen): (f64, usize, bool) = (0.0, 0, false);
    let mut tm = 0.0;
    while tm <= duration + 1e-9 {
        if frame_compiled(cp, tm).iter().any(item_visible) {
            if n >= MIN_RUN {
                runs.push((start, tm));
            }
            n = 0;
            seen = true;
        } else if seen {
            if n == 0 {
                start = tm;
            }
            n += 1;
        }
        tm += QUALITY_STEP;
    }
    runs
}
