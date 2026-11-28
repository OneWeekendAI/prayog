//! Composition lints: `small_content` (the picture is tiny while the rest of the frame is empty) and `off_centre`
//! (the picture sits to one side with the other side empty). Both look at the main visual: everything drawn except
//! captions and titles, and only while visible axes are on screen (a plot; figures built in an invisible frame and
//! text-only frames are left alone).
use super::lint::{Issue, EMPTY_FROM, EMPTY_STEP};
use crate::geometry::{placed_at, Rect};
use crate::scene::{find_object, kind_of};
use prayog_core::Compiled;
use serde_json::Value;

/// The main visual is "small" below this share of the safe frame.
pub const SMALL_CONTENT: f64 = 0.30;
/// ... or off-centre when its centre is this far (share of the width) from the middle with the other side empty.
pub const OFF_CENTRE: f64 = 0.20;
/// A composition problem only counts when it lasts longer than this many seconds.
pub const COMPOSITION_SPAN: f64 = 3.0;
/// The safe frame is the canvas inset by this share on each side.
pub const SAFE_INSET: f64 = 0.05;
/// The "other side" must stay clear beyond this share of the width past the middle.
const CENTRE_SLACK: f64 = 0.05;

/// What is drawn at one moment, apart from captions and titles.
#[derive(Debug, Clone)]
pub struct Content {
    pub rect: Rect,
    /// Ids of the objects drawing it (deduplicated).
    pub ids: Vec<String>,
}

fn is_chrome(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| {
        kind_of(o) == "text" && matches!(o.get("role").and_then(Value::as_str), Some("caption") | Some("title"))
    })
}

/// The main visual at time `t`, if there is one (visible axes must be among it).
pub fn content_at(cp: &Compiled, scene: &Value, t: f64) -> Option<Content> {
    let mut rect: Option<Rect> = None;
    let mut ids: Vec<String> = vec![];
    let mut axes = false;
    for p in placed_at(cp, t).iter().filter(|p| p.opacity > 0.05 && !p.id.is_empty() && !is_chrome(scene, &p.id)) {
        rect = Some(rect.map_or(p.rect, |r| r.union(&p.rect)));
        axes |= find_object(scene, &p.id).is_some_and(|o| kind_of(o) == "axes");
        if !ids.contains(&p.id) {
            ids.push(p.id.clone());
        }
    }
    if axes { rect.map(|rect| Content { rect, ids }) } else { None }
}

/// Is the box small against the safe frame?
pub fn is_small(r: &Rect, vw: f64, vh: f64) -> bool {
    let (sw, sh) = (vw * (1.0 - 2.0 * SAFE_INSET), vh * (1.0 - 2.0 * SAFE_INSET));
    let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
    // a number line or other strip is thin on purpose
    let strip = (h < 0.25 * sh && w >= 0.4 * sw) || (w < 0.25 * sw && h >= 0.4 * sh);
    !strip && w * h < SMALL_CONTENT * sw * sh && w < 0.7 * sw && h < 0.7 * sh
}

/// Is the box far off the middle with nothing on the other side? `Some(dx)` is the shift that would centre it.
pub fn off_centre_shift(r: &Rect, vw: f64) -> Option<f64> {
    let cx = (r.x0 + r.x1) / 2.0;
    let off = cx - vw / 2.0;
    if off.abs() <= OFF_CENTRE * vw {
        return None;
    }
    let clear = if off < 0.0 { r.x1 <= vw / 2.0 + CENTRE_SLACK * vw } else { r.x0 >= vw / 2.0 - CENTRE_SLACK * vw };
    if clear { Some(-off) } else { None }
}

/// The largest visible axes among the content ids, if any.
pub fn main_axes(scene: &Value, c: &Content, cp: &Compiled, t: f64) -> Option<String> {
    let placed = placed_at(cp, t);
    c.ids
        .iter()
        .filter(|id| find_object(scene, id).is_some_and(|o| kind_of(o) == "axes"))
        .max_by(|a, b| {
            let area = |id: &str| placed.iter().filter(|p| p.id == id).map(|p| p.rect).reduce(|x, y| x.union(&y)).map_or(0.0, |r| r.area());
            area(a).total_cmp(&area(b))
        })
        .cloned()
}

/// One stretch (longer than `COMPOSITION_SPAN`) where a composition problem holds.
#[derive(Debug, Clone)]
pub struct Run {
    pub start: f64,
    pub end: f64,
    /// Union of the main visual's boxes over the run, and of the ids that drew it.
    pub rect: Rect,
    pub ids: Vec<String>,
    /// The main visual at the first sample.
    pub first: Content,
}

/// Runs where `flag(content)` holds at every sample (every 0.5 s from 1 s) for longer than `COMPOSITION_SPAN`.
pub fn runs(cp: &Compiled, scene: &Value, duration: f64, flag: &dyn Fn(&Rect) -> bool) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    let mut cur: Option<(Run, usize)> = None;
    let close = |cur: &mut Option<(Run, usize)>, end: f64, out: &mut Vec<Run>| {
        if let Some((mut r, n)) = cur.take() {
            if n as f64 * EMPTY_STEP > COMPOSITION_SPAN {
                r.end = end.min(duration);
                out.push(r);
            }
        }
    };
    let mut tm = EMPTY_FROM;
    while tm < duration - 1e-9 {
        match content_at(cp, scene, tm).filter(|c| flag(&c.rect)) {
            Some(c) => match cur.as_mut() {
                Some((r, n)) => {
                    r.rect = r.rect.union(&c.rect);
                    for id in &c.ids {
                        if !r.ids.contains(id) {
                            r.ids.push(id.clone());
                        }
                    }
                    *n += 1;
                }
                None => cur = Some((Run { start: tm, end: tm, rect: c.rect, ids: c.ids.clone(), first: c }, 1)),
            },
            None => close(&mut cur, tm, &mut out),
        }
        tm += EMPTY_STEP;
    }
    close(&mut cur, tm, &mut out);
    out
}

fn run_issue(code: &'static str, scene: &Value, cp: &Compiled, r: &Run, what: String) -> Issue {
    let ids = match main_axes(scene, &r.first, cp, r.start) {
        Some(ax) => vec![ax],
        None => r.first.ids.iter().take(12).cloned().collect(),
    };
    Issue { severity: "warning", code, ids, message: format!("from {:.1}s to {:.1}s {what}", r.start, r.end) }
}

/// `small_content` and `off_centre` issues for the whole scene.
pub fn composition(cp: &Compiled, scene: &Value, vw: f64, vh: f64, duration: f64) -> Vec<Issue> {
    let mut out = vec![];
    for r in runs(cp, scene, duration, &|b| is_small(b, vw, vh)) {
        let what = format!(
            "the picture fills only {:.0}% of the frame width and {:.0}% of its height and the rest is empty: enlarge it (lesson_autofix resizes the axes)",
            100.0 * (r.first.rect.x1 - r.first.rect.x0) / vw,
            100.0 * (r.first.rect.y1 - r.first.rect.y0) / vh
        );
        out.push(run_issue("small_content", scene, cp, &r, what));
    }
    for r in runs(cp, scene, duration, &|b| off_centre_shift(b, vw).is_some()) {
        let what = format!(
            "the picture sits {:.0}% of the width off centre with the other side empty: centre it (lesson_autofix recentres it)",
            100.0 * ((r.first.rect.x0 + r.first.rect.x1) / 2.0 - vw / 2.0).abs() / vw
        );
        out.push(run_issue("off_centre", scene, cp, &r, what));
    }
    out
}
