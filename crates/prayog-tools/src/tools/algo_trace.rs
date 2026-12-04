//! Tier 2 `algo_trace` (toolset graph): an array / stack trace for algorithms, proofs and induction. The array is a row
//! of boxes (or bars) with index labels; named pointers (i, j, lo, mid, hi) are arrows under the cells, compared cells
//! light up, swaps slide the two cells past each other, the sorted region turns `good`, and a caption line says what
//! each step does. Built-in traces: bubble / insertion / selection sort, binary / linear search, stack ops; "custom"
//! plays a hand-written step list. The step generators (`Step`, `bubble_sort` ..., `run_steps`) are pure functions.
//! Built ONLY from tier-1 tools (`shape_rect`, `shape_polygon`, `shape_segment`, `text_add`, `group_create`,
//! `anim_fade_in`, `anim_fade_out`, `anim_move`, `anim_recolor`).
use super::build::*;
use super::linear::want_id;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};

// ---------------------------------------------------------------- pure steps

/// One step of a trace.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Compare a[i] with a[j] (for a search, i == j: a[i] against the target).
    Compare(usize, usize),
    /// Exchange a[i] and a[j].
    Swap(usize, usize),
    /// a[i] = value.
    Set(usize, f64),
    /// Move the named pointer under cell `at`.
    Pointer(String, usize),
    /// Mark the cells at these positions `good` (sorted / found).
    Mark(Vec<usize>),
    /// Push a value on the stack.
    Push(f64),
    /// Pop the stack.
    Pop,
    /// A caption.
    Note(String),
}

/// What playing a step list on an array does.
#[derive(Debug, Clone, PartialEq)]
pub struct Played {
    pub array: Vec<f64>,
    pub stack: Vec<f64>,
    pub comparisons: usize,
    pub swaps: usize,
    pub max_stack: usize,
}

/// Apply the steps to a copy of `a`, checking every index (and pops of an empty stack).
pub fn run_steps(a: &[f64], steps: &[Step]) -> std::result::Result<Played, String> {
    let mut p = Played { array: a.to_vec(), stack: vec![], comparisons: 0, swaps: 0, max_stack: 0 };
    let n = a.len();
    let chk = |i: usize, k: usize| if i < n { Ok(()) } else { Err(format!("step {}: index {i} is out of range for an array of {n}", k + 1)) };
    for (k, st) in steps.iter().enumerate() {
        match st {
            Step::Compare(i, j) => {
                chk(*i, k)?;
                chk(*j, k)?;
                p.comparisons += 1;
            }
            Step::Swap(i, j) => {
                chk(*i, k)?;
                chk(*j, k)?;
                p.array.swap(*i, *j);
                p.swaps += 1;
            }
            Step::Set(i, v) => {
                chk(*i, k)?;
                if !v.is_finite() {
                    return Err(format!("step {}: value must be finite", k + 1));
                }
                p.array[*i] = *v;
            }
            Step::Pointer(name, i) => {
                chk(*i, k)?;
                if name.is_empty() || name.chars().count() > 8 {
                    return Err(format!("step {}: pointer name `{name}` must be 1 to 8 characters", k + 1));
                }
            }
            Step::Mark(v) => {
                for i in v {
                    chk(*i, k)?;
                }
            }
            Step::Push(v) => {
                if !v.is_finite() {
                    return Err(format!("step {}: value must be finite", k + 1));
                }
                p.stack.push(*v);
                p.max_stack = p.max_stack.max(p.stack.len());
            }
            Step::Pop => {
                if p.stack.pop().is_none() {
                    return Err(format!("step {}: pop on an empty stack", k + 1));
                }
            }
            Step::Note(_) => {}
        }
    }
    Ok(p)
}

fn ptr(name: &str, i: usize) -> Step {
    Step::Pointer(name.to_string(), i)
}

/// Bubble sort: adjacent compare-and-swap, the largest value settles at the end of each pass; stops after a pass
/// without swaps.
pub fn bubble_sort(a: &[f64]) -> Vec<Step> {
    let mut v = a.to_vec();
    let n = v.len();
    let mut out = vec![];
    for pass in 0..n.saturating_sub(1) {
        let mut swapped = false;
        for j in 0..n - 1 - pass {
            out.push(ptr("j", j));
            out.push(Step::Compare(j, j + 1));
            if v[j] > v[j + 1] {
                v.swap(j, j + 1);
                out.push(Step::Swap(j, j + 1));
                swapped = true;
            }
        }
        out.push(Step::Mark(vec![n - 1 - pass]));
        if !swapped {
            break;
        }
    }
    out.push(Step::Mark((0..n).collect()));
    out.push(Step::Note("sorted".into()));
    out
}

/// Insertion sort: each new element is swapped left until it meets a value that is not larger.
pub fn insertion_sort(a: &[f64]) -> Vec<Step> {
    let mut v = a.to_vec();
    let n = v.len();
    let mut out = vec![Step::Mark(vec![0])];
    for i in 1..n {
        out.push(ptr("i", i));
        let mut j = i;
        while j > 0 {
            out.push(ptr("j", j));
            out.push(Step::Compare(j - 1, j));
            if v[j - 1] > v[j] {
                v.swap(j - 1, j);
                out.push(Step::Swap(j - 1, j));
                j -= 1;
            } else {
                break;
            }
        }
        out.push(Step::Mark((0..=i).collect()));
    }
    out.push(Step::Note("sorted".into()));
    out
}

/// Selection sort: find the minimum of the rest, swap it into place (at most n - 1 swaps).
pub fn selection_sort(a: &[f64]) -> Vec<Step> {
    let mut v = a.to_vec();
    let n = v.len();
    let mut out = vec![];
    for i in 0..n.saturating_sub(1) {
        out.push(ptr("i", i));
        let mut m = i;
        out.push(ptr("min", m));
        for j in i + 1..n {
            out.push(ptr("j", j));
            out.push(Step::Compare(m, j));
            if v[j] < v[m] {
                m = j;
                out.push(ptr("min", m));
            }
        }
        if m != i {
            v.swap(i, m);
            out.push(Step::Swap(i, m));
        }
        out.push(Step::Mark(vec![i]));
    }
    out.push(Step::Mark((0..n).collect()));
    out.push(Step::Note("sorted".into()));
    out
}

fn fmt(v: f64) -> String {
    n(v)
}

/// Binary search for `target` in a sorted array: the steps and the index found. One comparison per probe.
pub fn binary_search(a: &[f64], target: f64) -> std::result::Result<(Vec<Step>, Option<usize>), String> {
    if a.windows(2).any(|w| w[0] > w[1]) {
        return Err("binary_search needs a sorted (non-decreasing) array".into());
    }
    let mut out = vec![Step::Note(format!("search for {}", fmt(target)))];
    if a.is_empty() {
        return Ok((out, None));
    }
    let (mut lo, mut hi) = (0i64, a.len() as i64 - 1);
    out.push(ptr("lo", 0));
    out.push(ptr("hi", a.len() - 1));
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        out.push(ptr("mid", mid as usize));
        out.push(Step::Compare(mid as usize, mid as usize));
        let m = a[mid as usize];
        if m == target {
            out.push(Step::Mark(vec![mid as usize]));
            out.push(Step::Note(format!("found {} at index {mid}", fmt(target))));
            return Ok((out, Some(mid as usize)));
        } else if m < target {
            lo = mid + 1;
            if lo < a.len() as i64 {
                out.push(ptr("lo", lo as usize));
            }
        } else {
            hi = mid - 1;
            if hi >= 0 {
                out.push(ptr("hi", hi as usize));
            }
        }
    }
    out.push(Step::Note(format!("{} is not in the array", fmt(target))));
    Ok((out, None))
}

/// Linear search: look at every cell from the left until the target shows up.
pub fn linear_search(a: &[f64], target: f64) -> (Vec<Step>, Option<usize>) {
    let mut out = vec![Step::Note(format!("search for {}", fmt(target)))];
    for (i, v) in a.iter().enumerate() {
        out.push(ptr("i", i));
        out.push(Step::Compare(i, i));
        if *v == target {
            out.push(Step::Mark(vec![i]));
            out.push(Step::Note(format!("found {} at index {i}", fmt(target))));
            return (out, Some(i));
        }
    }
    out.push(Step::Note(format!("{} is not in the array", fmt(target))));
    (out, None)
}

/// "push 3", "pop" -> steps (an unknown word or a bad number is an error).
pub fn stack_steps(ops: &[String]) -> std::result::Result<Vec<Step>, String> {
    ops.iter()
        .map(|op| {
            let w: Vec<&str> = op.split_whitespace().collect();
            match w.as_slice() {
                ["pop"] => Ok(Step::Pop),
                ["push", v] => v.parse::<f64>().ok().filter(|x| x.is_finite()).map(Step::Push).ok_or_else(|| format!("`{op}`: `{v}` is not a number")),
                _ => Err(format!("unknown stack op `{op}` (use \"push <number>\" or \"pop\")")),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- args

shape_args!(
    AlgoTraceArgs {
        /// The array, 1 to 24 numbers (may be omitted or empty for algorithm "stack"; then only the stack is drawn).
        array: Option<Vec<f64>>,
        /// "bubble_sort" | "insertion_sort" | "selection_sort" | "binary_search" | "linear_search" | "stack" | "custom".
        algorithm: String,
        /// Searches: the value to look for (binary_search needs a sorted array).
        target: Option<f64>,
        /// stack: operations like "push 3", "pop".
        ops: Option<Vec<String>>,
        /// custom: steps, each one of {compare:[i,j]} {swap:[i,j]} {set:[i,value]} {pointer:{name,at}} {mark:[i...]} {push:v} {pop:true} {note:"text"}.
        steps: Option<Vec<StepIn>>,
        /// Draw bars (height proportional to the value, values must be >= 0) instead of boxes.
        bars: Option<bool>,
        /// Seconds per step (default 0.6, 0.15 to 5).
        speed: Option<f64>,
        /// Step cap (default and maximum 400); more steps are an error.
        max_steps: Option<usize>,
        /// Canvas region [x, y, w, h] the drawing uses (default [40, 130, 1200, 540]).
        rect: Option<[f64; 4]>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

/// One hand-written step: exactly one key.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepIn {
    pub compare: Option<[i64; 2]>,
    pub swap: Option<[i64; 2]>,
    /// [index, value]
    pub set: Option<[f64; 2]>,
    pub pointer: Option<PointerIn>,
    pub mark: Option<Vec<i64>>,
    pub push: Option<f64>,
    pub pop: Option<bool>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointerIn {
    pub name: String,
    pub at: i64,
}

fn idx(v: i64, what: &str, k: usize) -> std::result::Result<usize, String> {
    usize::try_from(v).map_err(|_| format!("step {}: {what} index {v} is out of range", k + 1))
}

fn parse_step(si: &StepIn, k: usize) -> std::result::Result<Step, String> {
    let given = [si.compare.is_some(), si.swap.is_some(), si.set.is_some(), si.pointer.is_some(), si.mark.is_some(), si.push.is_some(), si.pop.is_some(), si.note.is_some()];
    if given.iter().filter(|g| **g).count() != 1 {
        return Err(format!("step {}: give exactly one of compare, swap, set, pointer, mark, push, pop, note", k + 1));
    }
    if let Some([i, j]) = si.compare {
        return Ok(Step::Compare(idx(i, "compare", k)?, idx(j, "compare", k)?));
    }
    if let Some([i, j]) = si.swap {
        return Ok(Step::Swap(idx(i, "swap", k)?, idx(j, "swap", k)?));
    }
    if let Some([i, v]) = si.set {
        if i.fract() != 0.0 {
            return Err(format!("step {}: set index {i} is not an integer", k + 1));
        }
        return Ok(Step::Set(idx(i as i64, "set", k)?, v));
    }
    if let Some(p) = &si.pointer {
        return Ok(Step::Pointer(p.name.clone(), idx(p.at, "pointer", k)?));
    }
    if let Some(m) = &si.mark {
        return Ok(Step::Mark(m.iter().map(|i| idx(*i, "mark", k)).collect::<std::result::Result<_, _>>()?));
    }
    if let Some(v) = si.push {
        return Ok(Step::Push(v));
    }
    if let Some(p) = si.pop {
        if !p {
            return Err(format!("step {}: pop must be true", k + 1));
        }
        return Ok(Step::Pop);
    }
    Ok(Step::Note(si.note.clone().unwrap_or_default()))
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("algo_trace", "graph", 2, "Array and stack traces for algorithms, proofs and induction. Draws the `array` (1..24 numbers) as boxes with index labels beneath (or bars with `bars`: true); named pointers (i, j, lo, mid, hi, min) are arrows with labels under the cells; compared cells light up, swaps slide the two cells past each other, the sorted or found region turns `good`, and a caption line states each step. `algorithm`: bubble_sort, insertion_sort, selection_sort, binary_search (needs `target`; the array must be sorted, else an error), linear_search (`target`), stack (`ops`: [\"push 3\", \"push 5\", \"pop\"] draws a vertical stack beside the array; pop on an empty stack is an error) or custom (`steps`: list of {compare:[i,j]} | {swap:[i,j]} | {set:[i,value]} | {pointer:{name,at}} | {mark:[i...]} | {push:v} | {pop:true} | {note:\"text\"}, indices validated). `speed` is seconds per step (default 0.6); `max_steps` (default and cap 400) errors when the trace is longer. Returns data {steps, comparisons, swaps, result (the final array; for algorithm stack the final stack, bottom first), stack, found_index (searches; null when absent), start, end}. Ids: <id>_c<k>_<v> (cell or bar k, version v) with <id>_v<k>_<v> (its value), <id>_ix<k> (index labels), <id>_p<name> / <id>_p<name>_t (pointer arrow and label), <id>_cap<k> (captions), <id>_s<k> / <id>_st<k> (stack cells and values); the whole drawing is group <id>.", AlgoTraceArgs, r#"{"array":[5,2,9,1,5,6],"algorithm":"bubble_sort"}"#, algo_trace)]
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
    fn mv(&self, s: &mut Session, target: &str, by: [f64; 2], start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, "anim_move", json!({"target": target, "by": [r3(by[0]), r3(by[1])], "start": r3(start), "duration": r3(dur)}))?;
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
    json!({"text": t, "at": [r3(at[0]), r3(at[1])], "size": r3(size), "align": align, "style": {"color": color}})
}

fn check_rect(r: [f64; 4]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[2] > 400.0 && r[3] > 300.0 {
        Ok(())
    } else {
        Err(ToolError(format!("rect {r:?} must be [x, y, w, h] with w > 400 and h > 300")))
    }
}

/// The caption of a step (None: the step has no caption of its own).
fn caption(st: &Step, array: &[f64], stack: &[f64], target: Option<f64>) -> Option<String> {
    match st {
        Step::Compare(i, j) if i == j => Some(match target {
            Some(t) => format!("is {} = {}?", fmt(array[*i]), fmt(t)),
            None => format!("look at {}", fmt(array[*i])),
        }),
        Step::Compare(i, j) => Some(format!("compare {} and {}", fmt(array[*i]), fmt(array[*j]))),
        Step::Swap(i, j) => Some(format!("swap {} and {}", fmt(array[*i]), fmt(array[*j]))),
        Step::Set(i, v) => Some(format!("a[{i}] = {}", fmt(*v))),
        Step::Push(v) => Some(format!("push {}", fmt(*v))),
        Step::Pop => Some(format!("pop {}", stack.last().map(|v| fmt(*v)).unwrap_or_default())),
        Step::Note(t) if !t.is_empty() => Some(t.clone()),
        _ => None,
    }
}

struct Cell {
    x: f64,
    ver: usize,
    value: f64,
    marked: bool,
    members: Vec<String>,
    rect: String,
}

const POINTER_COLORS: [&str; 4] = ["a", "c", "bad", "muted"];

// ---------------------------------------------------------------- entry

fn algo_trace(s: &mut Session, a: AlgoTraceArgs) -> Result<Outcome> {
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    let speed = a.speed.unwrap_or(0.6);
    if !(0.15..=5.0).contains(&speed) {
        return Err(ToolError(format!("speed {speed} must be between 0.15 and 5 seconds per step")));
    }
    let max_steps = a.max_steps.unwrap_or(400);
    if max_steps == 0 || max_steps > 400 {
        return Err(ToolError(format!("max_steps {max_steps} must be between 1 and 400")));
    }
    let algo = a.algorithm.as_str();
    let array = a.array.clone().unwrap_or_default();
    if array.len() > 24 || (array.is_empty() && algo != "stack") {
        return Err(ToolError(format!("array must have 1 to 24 numbers (it has {})", array.len())));
    }
    if array.iter().any(|v| !v.is_finite()) {
        return Err("array values must be finite".into());
    }
    let need_target = |what: &str| a.target.ok_or_else(|| ToolError(format!("{what} needs `target`")));
    let mut found: Option<Option<usize>> = None;
    let steps: Vec<Step> = match algo {
        "bubble_sort" => bubble_sort(&array),
        "insertion_sort" => insertion_sort(&array),
        "selection_sort" => selection_sort(&array),
        "binary_search" => {
            let (st, f) = binary_search(&array, need_target("binary_search")?)?;
            found = Some(f);
            st
        }
        "linear_search" => {
            let (st, f) = linear_search(&array, need_target("linear_search")?);
            found = Some(f);
            st
        }
        "stack" => stack_steps(a.ops.as_deref().ok_or("stack needs `ops` (\"push 3\", \"pop\" ...)")?)?,
        "custom" => a.steps.as_deref().ok_or("custom needs `steps`")?.iter().enumerate().map(|(k, si)| parse_step(si, k)).collect::<std::result::Result<_, _>>()?,
        o => return Err(ToolError(format!("unknown algorithm `{o}` (bubble_sort, insertion_sort, selection_sort, binary_search, linear_search, stack, custom)"))),
    };
    if algo != "stack" && a.ops.is_some() {
        return Err("`ops` is only for algorithm \"stack\"".into());
    }
    if algo != "custom" && a.steps.is_some() {
        return Err("`steps` is only for algorithm \"custom\"".into());
    }
    if !matches!(algo, "binary_search" | "linear_search") && a.target.is_some() {
        return Err("`target` is only for the searches".into());
    }
    if steps.len() > max_steps {
        return Err(ToolError(format!("the trace has {} steps, more than max_steps {max_steps} (use a smaller array or a custom trace)", steps.len())));
    }
    let played = run_steps(&array, &steps)?;
    let bars = a.bars == Some(true);
    if bars && array.iter().any(|v| *v < 0.0) {
        return Err("bars need non-negative values".into());
    }
    let r = a.rect.unwrap_or([40.0, 130.0, 1200.0, 540.0]);
    check_rect(r)?;
    if played.max_stack > 10 {
        return Err(ToolError(format!("the stack grows to {} cells; at most 10 fit", played.max_stack)));
    }
    let com = a.common();
    let base = want_id(s, &com, "trace")?;
    let t0 = a.begin.unwrap_or_else(|| r3(timeline_end_of(s.scene())));
    let has_stack = played.max_stack > 0;
    let n = array.len();

    // layout
    let arr_w = if has_stack && n > 0 { r[2] - 290.0 } else { r[2] };
    let pitch = if n > 0 { (arr_w / n as f64).min(90.0) } else { 0.0 };
    let cw = pitch * 0.88;
    let ch = cw.min(70.0);
    let x_first = r[0] + (arr_w - pitch * n as f64) / 2.0 + pitch / 2.0;
    let vsize = (cw * 0.45).clamp(14.0, 30.0);
    let (cy, bar_base) = (r[1] + 175.0, r[1] + 330.0);
    let max_v = steps.iter().filter_map(|st| if let Step::Set(_, v) = st { Some(v.abs()) } else { None }).chain(array.iter().map(|v| v.abs())).fold(0.0, f64::max).max(1e-9);
    let bar_h = |v: f64| (170.0 * v.abs() / max_v).max(10.0);
    let bottom = if bars { bar_base } else { cy + ch / 2.0 };
    let cx_of = |k: usize| x_first + k as f64 * pitch;
    let (stack_x, stack_bottom) = (if n > 0 { r[0] + r[2] - 135.0 } else { r[0] + r[2] / 2.0 }, r[1] + r[3] - 50.0);
    let sh = ((r[3] - 170.0) / played.max_stack.max(1) as f64 - 6.0).clamp(22.0, 46.0);
    let slot_y = |k: usize| stack_bottom - sh / 2.0 - k as f64 * (sh + 6.0);

    let out = s.batch("algo_trace", |s| {
        let mut mk = Maker { ids: vec![], caller: "algo_trace" };
        let mut cells: Vec<Cell> = vec![];
        let mut slots: Vec<usize> = (0..n).collect();
        let mut vals = array.clone();

        // build one cell body (box or bar) with its value at position x, fading in at `t`
        let body = |mk: &mut Maker, s: &mut Session, base: &str, k: usize, ver: usize, v: f64, x: f64, t: f64, col: &str| -> Result<(String, Vec<String>)> {
            let rid = format!("{base}_c{k}_{ver}");
            let tid = format!("{base}_v{k}_{ver}");
            let (rect_args, tat) = if bars {
                let h = bar_h(v);
                (json!({"at": [r3(x), r3(bar_base - h / 2.0)], "width": r3(cw), "height": r3(h), "anchor": "center", "style": {"color": col, "fill": col, "fill_opacity": 0.55, "width": 2}}), [x, bar_base - h - 10.0])
            } else {
                (json!({"at": [r3(x), r3(cy)], "width": r3(cw), "height": r3(ch), "anchor": "center", "style": {"color": col, "fill": col, "fill_opacity": 0.25, "width": 2.5}}), [x, cy + vsize * 0.35])
            };
            mk.make(s, "shape_rect", rid.clone(), rect_args)?;
            mk.make(s, "text_add", tid.clone(), text(tat, &fmt(v), vsize, "center", "primary"))?;
            mk.anim(s, "anim_fade_in", &rid, t, 0.4)?;
            mk.anim(s, "anim_fade_in", &tid, t, 0.4)?;
            Ok((rid.clone(), vec![rid, tid]))
        };

        for (k, v) in array.iter().enumerate() {
            let (rect, members) = body(&mut mk, s, &base, k, 0, *v, cx_of(k), t0 + 0.03 * k as f64, "muted")?;
            cells.push(Cell { x: cx_of(k), ver: 0, value: *v, marked: false, members, rect });
            mk.make(s, "text_add", format!("{base}_ix{k}"), text([cx_of(k), bottom + 28.0], &k.to_string(), 20.0, "center", "muted"))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_ix{k}"), t0 + 0.03 * k as f64, 0.4)?;
        }
        if bars && n > 0 {
            mk.make(s, "shape_segment", format!("{base}_axis"), json!({"from": [r3(x_first - pitch / 2.0), r3(bar_base)], "to": [r3(x_first + pitch * (n as f64 - 0.5)), r3(bar_base)], "style": {"color": "muted", "width": 2}}))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_axis"), t0, 0.4)?;
        }
        if has_stack {
            mk.make(s, "shape_segment", format!("{base}_sbase"), json!({"from": [r3(stack_x - 90.0), r3(stack_bottom + 3.0)], "to": [r3(stack_x + 90.0), r3(stack_bottom + 3.0)], "style": {"color": "muted", "width": 3}}))?;
            mk.make(s, "text_add", format!("{base}_slabel"), text([stack_x, stack_bottom + 34.0], "stack", 22.0, "center", "muted"))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_sbase"), t0, 0.4)?;
            mk.anim(s, "anim_fade_in", &format!("{base}_slabel"), t0, 0.4)?;
        }

        // pointers: name -> (position, row, order)
        let mut pointers: Vec<(String, usize, f64)> = vec![]; // name, pos, current row
        let mut stack: Vec<(String, Vec<String>)> = vec![];
        let mut stack_vals: Vec<f64> = vec![];
        let mut cap_n = 0usize;
        let mut last_cap: Option<String> = None;
        let mut t = t0 + 0.03 * n as f64 + 0.6;
        let tip = |row: f64| bottom + 52.0 + row * 58.0;
        let target = a.target;
        for st in &steps {
            let dur = if matches!(st, Step::Pointer(..) | Step::Mark(_)) { speed * 0.5 } else { speed };
            let fast = (dur * 0.3).min(0.25);
            if let Some(c) = caption(st, &vals, &stack_vals, target) {
                if let Some(prev) = last_cap.take() {
                    mk.anim(s, "anim_fade_out", &prev, t, 0.15)?;
                }
                let id = format!("{base}_cap{cap_n}");
                cap_n += 1;
                mk.make(s, "text_add", id.clone(), text([r[0] + r[2] / 2.0, r[1] + 30.0], &c, 30.0, "center", "primary"))?;
                mk.anim(s, "anim_fade_in", &id, t + 0.1, 0.15)?;
                last_cap = Some(id);
            }
            match st {
                Step::Compare(i, j) => {
                    let ids: Vec<usize> = if i == j { vec![slots[*i]] } else { vec![slots[*i], slots[*j]] };
                    for c in &ids {
                        mk.recolor(s, &cells[*c].rect, "accent", t, fast)?;
                        let back = if cells[*c].marked { "good" } else { "muted" };
                        mk.recolor(s, &cells[*c].rect, back, t + dur - fast, fast)?;
                    }
                }
                Step::Swap(i, j) => {
                    let (ci, cj) = (slots[*i], slots[*j]);
                    let (xi, xj) = (cx_of(*i), cx_of(*j));
                    for (c, to) in [(ci, xj), (cj, xi)] {
                        let dx = to - cells[c].x;
                        for m in cells[c].members.clone() {
                            mk.mv(s, &m, [dx, 0.0], t, dur * 0.8)?;
                        }
                        cells[c].x = to;
                    }
                    slots.swap(*i, *j);
                    vals.swap(*i, *j);
                }
                Step::Set(i, v) => {
                    let c = slots[*i];
                    for m in cells[c].members.clone() {
                        mk.anim(s, "anim_fade_out", &m, t, 0.2)?;
                    }
                    cells[c].ver += 1;
                    let col = if cells[c].marked { "good" } else { "muted" };
                    let (rect, members) = body(&mut mk, s, &base, c, cells[c].ver, *v, cells[c].x, t + 0.1, col)?;
                    cells[c].rect = rect;
                    cells[c].members = members;
                    cells[c].value = *v;
                    vals[*i] = *v;
                }
                Step::Pointer(name, at) => {
                    let order = pointers.iter().position(|p| &p.0 == name);
                    let row_for = |me: Option<usize>, pointers: &[(String, usize, f64)]| -> f64 {
                        let upto = me.unwrap_or(pointers.len());
                        pointers.iter().take(upto).filter(|p| p.1 == *at).count().min(3) as f64
                    };
                    let row = row_for(order, &pointers);
                    let pid = format!("{base}_p{name}");
                    let tid = format!("{pid}_t");
                    match order {
                        None => {
                            let col = POINTER_COLORS[pointers.len() % POINTER_COLORS.len()];
                            let (x, y) = (cx_of(*at), tip(row));
                            mk.make(s, "shape_polygon", pid.clone(), json!({"points": [[r3(x), r3(y)], [r3(x - 10.0), r3(y + 17.0)], [r3(x + 10.0), r3(y + 17.0)]], "style": {"color": col, "fill": col, "fill_opacity": 0.9, "width": 1}}))?;
                            mk.make(s, "text_add", tid.clone(), text([x, y + 17.0 + 26.0], name, 24.0, "center", col))?;
                            mk.anim(s, "anim_fade_in", &pid, t, 0.3)?;
                            mk.anim(s, "anim_fade_in", &tid, t, 0.3)?;
                            pointers.push((name.clone(), *at, row));
                        }
                        Some(o) => {
                            let (dx, dy) = (cx_of(*at) - cx_of(pointers[o].1), (row - pointers[o].2) * 58.0);
                            if dx.abs() > 1e-6 || dy.abs() > 1e-6 {
                                mk.mv(s, &pid, [dx, dy], t, dur * 0.8)?;
                                mk.mv(s, &tid, [dx, dy], t, dur * 0.8)?;
                            }
                            pointers[o].1 = *at;
                            pointers[o].2 = row;
                        }
                    }
                }
                Step::Mark(v) => {
                    for i in v {
                        let c = slots[*i];
                        if !cells[c].marked {
                            cells[c].marked = true;
                            mk.recolor(s, &cells[c].rect, "good", t, dur * 0.8)?;
                        }
                    }
                }
                Step::Push(v) => {
                    let k = stack.len();
                    let (rid, tid) = (format!("{base}_s{cap_n}_{k}"), format!("{base}_st{cap_n}_{k}"));
                    let y = slot_y(k);
                    let drop = 70.0;
                    mk.make(s, "shape_rect", rid.clone(), json!({"at": [r3(stack_x), r3(y - drop)], "width": 150, "height": r3(sh), "anchor": "center", "style": {"color": "a", "fill": "a", "fill_opacity": 0.3, "width": 2.5}}))?;
                    mk.make(s, "text_add", tid.clone(), text([stack_x, y - drop + 10.0], &fmt(*v), 28.0, "center", "primary"))?;
                    for m in [&rid, &tid] {
                        mk.anim(s, "anim_fade_in", m, t, dur * 0.5)?;
                        mk.mv(s, m, [0.0, drop], t, dur * 0.8)?;
                    }
                    stack.push((rid, vec![tid]));
                    stack_vals.push(*v);
                }
                Step::Pop => {
                    if let Some((rid, mut rest)) = stack.pop() {
                        rest.push(rid);
                        for m in rest {
                            mk.mv(s, &m, [0.0, -70.0], t, dur * 0.8)?;
                            mk.anim(s, "anim_fade_out", &m, t + dur * 0.3, dur * 0.5)?;
                        }
                    }
                    stack_vals.pop();
                }
                Step::Note(_) => {}
            }
            t += dur;
        }
        let end = r3(t + 0.8);
        let result = if algo == "stack" { played.stack.clone() } else { played.array.clone() };
        let found_index = match found {
            Some(Some(i)) => json!(i),
            _ => Value::Null,
        };
        let data = json!({
            "steps": steps.len(),
            "comparisons": played.comparisons,
            "swaps": played.swaps,
            "result": result,
            "array": played.array,
            "stack": played.stack,
            "found_index": found_index,
            "start": t0,
            "end": end,
        });
        finish(s, mk, &com, &base, format!("{algo}: {} steps, {} comparisons, {} swaps", steps.len(), played.comparisons, played.swaps), data)
    })?;
    Ok(out)
}
