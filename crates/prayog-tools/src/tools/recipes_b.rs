//! Tier 4 recipes, part B: number_line_arithmetic, fraction_compare, linear_equation,
//! angle_sum_triangle, limit_approach, area_of_circle. Built only from tier 1-3 tools.
use super::recipes::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use prayog_core::expr::Expr;
use serde_json::{json, Value};

recipe_args!(
    /// Adding or subtracting on a number line with one hop per unit.
    NumberLineArithmeticArgs {
        /// Start value, a whole number (default 3).
        a: Option<i32>,
        /// Amount to add or subtract, a whole number (default 4).
        b: Option<i32>,
        /// "+" (default) or "-".
        op: Option<String>,
    }
);
recipe_args!(
    /// Comparing fractions with bars or pies.
    FractionCompareArgs {
        /// Two or three fractions as [numerator, denominator] (default [[3, 4], [2, 3]]).
        fractions: Option<Vec<[u32; 2]>>,
        /// "bars" (default) or "pies".
        kind: Option<String>,
    }
);
recipe_args!(
    /// Solving a·x + b = c step by step, every step checked by the CAS.
    LinearEquationArgs {
        /// Coefficient of x, non-zero (default 2).
        a: Option<f64>,
        /// Constant added to the left side (default 3; negative means subtracting).
        b: Option<f64>,
        /// Right side (default 11).
        c: Option<f64>,
    }
);
recipe_args!(
    /// The three angles of a triangle fit side by side on a straight line.
    AngleSumTriangleArgs {
        /// First angle in degrees (default 50).
        alpha: Option<f64>,
        /// Second angle in degrees (default 60); the third is 180 - alpha - beta.
        beta: Option<f64>,
    }
);
recipe_args!(
    /// A limit x → a: points close in from both sides, then a table of values.
    LimitApproachArgs {
        /// The function, a CAS expression in x (default "(x^2-1)/(x-1)", undefined at the limit point).
        f: Option<String>,
        /// The x the points approach (default 1).
        a: Option<f64>,
        /// [x_min, x_max] (default a - 3 to a + 3).
        x_range: Option<[f64; 2]>,
    }
);
recipe_args!(
    /// A circle cut into slices that rearrange into a near-rectangle: area = π r × r.
    AreaOfCircleArgs {
        /// Number of slices, even, 8 to 36 (default 16).
        slices: Option<u32>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("recipe_number_line_arithmetic", "recipes", 4, "a ± b on a number line: a start dot, one hop (curved arrow) per unit while a dot slides, then the equation. Returns {group, beats, objects}.", NumberLineArithmeticArgs, r#"{"a":3,"b":4,"op":"+"}"#, number_line_arithmetic),
        tool!("recipe_fraction_compare", "recipes", 4, "Two or three fractions shown as bars or pies of equal size, then the comparison (< = >). Returns {group, beats, objects}.", FractionCompareArgs, r#"{"fractions":[[3,4],[2,3]],"kind":"bars"}"#, fraction_compare),
        tool!("recipe_linear_equation", "recipes", 4, "Solve a·x + b = c: each move (subtract b, divide by a) is highlighted on both sides and verified with math_check_steps; ends with a substitution check. Returns {group, beats, objects}.", LinearEquationArgs, r#"{"a":2,"b":3,"c":11}"#, linear_equation),
        tool!("recipe_angle_sum_triangle", "recipes", 4, "A triangle with its angles marked; the three corners are torn off and fitted together on a straight line: they sum to 180 degrees. Returns {group, beats, objects}.", AngleSumTriangleArgs, r#"{"alpha":50,"beta":60}"#, angle_sum_triangle),
        tool!("recipe_limit_approach", "recipes", 4, "A limit x → a: two points slide in from the left and the right, a zoom window magnifies the neighbourhood of a, a dashed line marks the limit L, and a table of values follows. Returns {group, beats, objects} and L.", LimitApproachArgs, r#"{"f":"(x^2-1)/(x-1)","a":1}"#, limit_approach),
        tool!("recipe_area_of_circle", "recipes", 4, "A circle is cut into slices that rotate and slide into a near-rectangle of width πr and height r, so area = πr². Returns {group, beats, objects}.", AreaOfCircleArgs, r#"{"slices":16}"#, area_of_circle),
    ]
}

fn fnum(v: f64) -> String {
    num(v)
}

/// A hidden frame whose units are canvas pixels with y UP, covering the recipe region. Returns its id.
fn pixel_frame(b: &mut Rb, r: Reg) -> Result<String> {
    b.make("layout_axes", "fr", json!({"x_range": [0, r.w, 100], "y_range": [0, r.h, 100], "rect": [r.x, r.y, r.w, r.h], "show": false, "label": "Recipe frame (invisible)"}))
}

fn angle_of(a: f64) -> f64 {
    let mut d = a % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d <= -180.0 {
        d += 360.0;
    }
    d
}

// ---------------------------------------------------------------- number_line_arithmetic

fn number_line_arithmetic(s: &mut Session, a: NumberLineArithmeticArgs) -> Result<Outcome> {
    s.batch("recipe_number_line_arithmetic", |s| number_line_arithmetic_in(s, a))
}

// 3.14159265 is the intentionally truncated literal used in scene output, not exact PI.
#[allow(clippy::approx_constant)]
fn number_line_arithmetic_in(s: &mut Session, a: NumberLineArithmeticArgs) -> Result<Outcome> {
    let (va, vb) = (a.a.unwrap_or(3), a.b.unwrap_or(4));
    let op = a.op.clone().unwrap_or_else(|| "+".into());
    if !["+", "-"].contains(&op.as_str()) {
        return Err(ToolError(format!("op must be \"+\" or \"-\", got `{op}`")));
    }
    if va.abs() > 40 || vb.abs() > 40 || vb == 0 {
        return Err(ToolError("a and b must be whole numbers with |a|, |b| <= 40, and b not 0".into()));
    }
    let signed = if op == "+" { vb } else { -vb };
    let res = va + signed;
    let (lo, hi) = (va.min(res).min(0) - 1, va.max(res).max(0) + 1);
    let span = (hi - lo) as f64;
    let mut b = Rb::new(s, "recipe_number_line_arithmetic", &a.base(), "nl", "a", "accent")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, &format!("Number line: {va} {op} {}", vb.abs()))?;
    let r = b.reg;
    let len = (r.w * 0.92).min(span * 110.0).max(400.0);
    let at = [r.cx(), r.cy() + 40.0];
    let ppu = len / span;
    let hh = 240.0;
    let line = b.make("layout_number_line", "line", json!({"range": [lo, hi, 1], "at": at, "length": len, "label": "Number line"}))?;
    let fr = b.make("layout_axes", "fr", json!({"x_range": [lo, hi, 1], "y_range": [-hh / ppu, hh / ppu, 1], "rect": [at[0] - len / 2.0, at[1] - hh, len, 2.0 * hh], "show": false, "label": "Number line frame (invisible)"}))?;
    let pos = b.var("pos", va as f64)?;
    let start = b.make("shape_point", "start", json!({"at": [va, 0], "space": fr, "radius": 10, "style": {"color": col}}))?;
    let dot = b.make("shape_point", "dot", json!({"at": [pos, 0], "space": fr, "radius": 10, "style": {"color": acc}}))?;
    let end = b.make("shape_point", "end", json!({"at": [res, 0], "space": fr, "radius": 12, "style": {"color": "accent"}}))?;
    let lab_start = b.text("lstart", &format!("start: {va}"), [at[0] + (va as f64 - (lo + hi) as f64 / 2.0) * ppu, at[1] + 62.0], 28.0, &col, "center")?;
    let far = (signed.abs() as f64) * ppu < 190.0;
    let lab_end = b.text("lend", &format!("end: {res}"), [at[0] + (res as f64 - (lo + hi) as f64 / 2.0) * ppu, at[1] + if far { 108.0 } else { 62.0 }], 28.0, "accent", "center")?;
    // hops: one curved arrow per unit (or a single arc when the jump is long)
    let dir = if signed > 0 { 1.0 } else { -1.0 };
    let hops: Vec<(f64, f64)> = if signed.abs() <= 15 { (0..signed.abs()).map(|i| (va as f64 + dir * i as f64, va as f64 + dir * (i as f64 + 1.0))).collect() } else { vec![(va as f64, res as f64)] };
    let mut arcs = vec![];
    for (i, (x0, x1)) in hops.iter().enumerate() {
        let c = (x0 + x1) / 2.0;
        let rx = (x1 - x0).abs() / 2.0;
        let h = rx.min(120.0 / ppu);
        let xexpr = if dir > 0.0 { format!("{}-{}*cos(s)", fnum(c), fnum(rx)) } else { format!("{}+{}*cos(s)", fnum(c), fnum(rx)) };
        let id = b.make("graph_parametric", &format!("hop{i}"), json!({"on": fr, "x": xexpr, "y": format!("{}*sin(s)", fnum(h)), "s_range": [0, 3.14159265], "arrow": "end", "style": {"color": acc, "width": 4}}))?;
        arcs.push(id);
    }
    let sign_txt = if op == "+" { "+" } else { "−" };
    let eq = b.make("text_equation", "eq", json!({"parts": [va.to_string(), sign_txt, vb.abs().to_string(), "=", res.to_string()], "at": [r.cx(), r.y + 100.0], "size": 64, "colors": [col, "primary", acc, "primary", "accent"]}))?;
    let word = if op == "+" { "right" } else { "left" };

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": line, "duration": 1.4}), 0.3));
    steps.push(b.st("anim_fade_in", json!({"target": start, "duration": 0.5}), 1.6));
    steps.push(b.st("anim_fade_in", json!({"target": lab_start, "duration": 0.5}), 1.8));
    b.beat(&format!("Start at {va} on the number line."), steps, 3.5)?;

    let lag = if arcs.len() > 1 { 0.6 } else { 0.0 };
    let mut steps = vec![b.st("anim_fade_in", json!({"target": dot, "duration": 0.4}), 0.0)];
    for (i, arc) in arcs.iter().enumerate() {
        steps.push(b.st("anim_draw", json!({"target": arc, "duration": if arcs.len() > 1 { 0.5 } else { 1.4 }}), 0.6 + lag * i as f64));
    }
    let total = if arcs.len() > 1 { lag * arcs.len() as f64 } else { 1.4 };
    steps.push(b.st("anim_tween_var", json!({"var": pos, "from": va as f64, "to": res as f64, "duration": total, "ease": "linear"}), 0.6));
    b.beat(&format!("{} {}: take {} {} to the {word}.", if op == "+" { "Add" } else { "Subtract" }, vb.abs(), vb.abs(), if vb.abs() == 1 { "hop" } else { "hops" }), steps, 2.5 + total)?;

    let mut steps = vec![];
    steps.push(b.st("anim_fade_in", json!({"target": end, "duration": 0.5}), 0.2));
    steps.push(b.st("anim_fade_in", json!({"target": lab_end, "duration": 0.5}), 0.4));
    steps.push(b.st("anim_fade_in", json!({"target": eq, "duration": 0.8}), 1.0));
    b.beat(&format!("We land on {res}, so {va} {sign_txt} {} = {res}.", vb.abs()), steps, 4.0)?;
    let at_t = b.abs(1.6);
    b.call("anim_pulse", json!({"target": end, "start": at_t, "duration": 0.7}))?;
    b.finish("number line arithmetic", json!({"a": va, "b": vb, "op": op, "result": res}))
}

// ---------------------------------------------------------------- fraction_compare

fn fraction_compare(s: &mut Session, a: FractionCompareArgs) -> Result<Outcome> {
    s.batch("recipe_fraction_compare", |s| fraction_compare_in(s, a))
}

fn fraction_compare_in(s: &mut Session, a: FractionCompareArgs) -> Result<Outcome> {
    let fr = a.fractions.clone().unwrap_or_else(|| vec![[3, 4], [2, 3]]);
    let kind = a.kind.clone().unwrap_or_else(|| "bars".into());
    if !["bars", "pies"].contains(&kind.as_str()) {
        return Err(ToolError(format!("kind must be \"bars\" or \"pies\", got `{kind}`")));
    }
    if !(2..=3).contains(&fr.len()) {
        return Err(ToolError(format!("give 2 or 3 fractions, got {}", fr.len())));
    }
    if let Some(f) = fr.iter().find(|f| f[1] == 0 || f[1] > 20 || f[0] > f[1]) {
        return Err(ToolError(format!("fraction {}/{} is not valid: need 1 <= denominator <= 20 and numerator <= denominator", f[0], f[1])));
    }
    let vals: Vec<f64> = fr.iter().map(|f| f[0] as f64 / f[1] as f64).collect();
    let mut b = Rb::new(s, "recipe_fraction_compare", &a.base(), "fc", "a", "b")?;
    b.title(&a.title, "Which fraction is bigger?")?;
    let r = b.reg;
    let palette = [b.col.clone(), b.acc.clone(), "c".to_string()];
    let n = fr.len();
    let mut wholes = vec![];
    let mut fills = vec![];
    let mut dividers: Vec<String> = vec![];
    let mut labels = vec![];
    let mut decs = vec![];
    if kind == "bars" {
        let bw = (r.w * 0.55).min(640.0);
        let bh = 84.0;
        let x0 = r.cx() - bw / 2.0 + 40.0;
        let gap = 125.0;
        let y0 = r.y + 40.0 + (r.h - 190.0 - gap * (n as f64 - 1.0) - bh).max(0.0) / 2.0;
        for (i, f) in fr.iter().enumerate() {
            let y = y0 + gap * i as f64;
            let col = &palette[i];
            let outline = b.make("shape_polygon", &format!("o{i}"), json!({"points": [[x0, y], [x0 + bw, y], [x0 + bw, y + bh], [x0, y + bh]], "style": {"color": "primary", "width": 3}}))?;
            wholes.push(outline);
            let fw = bw * f[0] as f64 / f[1] as f64;
            if f[0] > 0 {
                let fill = b.make("shape_polygon", &format!("f{i}"), json!({"points": [[x0, y], [x0 + fw, y], [x0 + fw, y + bh], [x0, y + bh]], "style": {"color": col, "fill": col, "fill_opacity": 0.6, "width": 0.5}}))?;
                fills.push(fill);
            } else {
                fills.push(String::new());
            }
            for k in 1..f[1] {
                let x = x0 + bw * k as f64 / f[1] as f64;
                dividers.push(b.make("shape_segment", &format!("d{i}_{k}"), json!({"from": [x, y], "to": [x, y + bh], "style": {"color": "primary", "width": 2}}))?);
            }
            labels.push(b.text(&format!("l{i}"), &format!("{}/{}", f[0], f[1]), [x0 - 80.0, y + bh / 2.0 + 14.0], 46.0, col, "center")?);
            decs.push(b.text(&format!("v{i}"), &format!("{:.3}", vals[i]), [x0 + bw + 70.0, y + bh / 2.0 + 10.0], 30.0, "muted", "center")?);
        }
    } else {
        let reg = b.reg;
        let frame = pixel_frame(&mut b, reg)?;
        let rad = (r.h * 0.30).min(r.w / n as f64 * 0.34);
        let cy = r.h * 0.60;
        for (i, f) in fr.iter().enumerate() {
            let cx = r.w * (i as f64 + 0.5) / n as f64;
            let col = &palette[i];
            let circ = b.make("shape_circle", &format!("o{i}"), json!({"center": [r3(cx), r3(cy)], "radius": r3(rad), "space": frame, "style": {"color": "primary", "width": 3}}))?;
            wholes.push(circ);
            if f[0] > 0 {
                let sweep = 360.0 * f[0] as f64 / f[1] as f64;
                let fill = b.make("shape_sector", &format!("f{i}"), json!({"center": [r3(cx), r3(cy)], "radius": r3(rad), "from_angle": 90, "to_angle": r3(90.0 + sweep), "space": frame, "style": {"color": col, "fill": col, "fill_opacity": 0.6}}))?;
                fills.push(fill);
            } else {
                fills.push(String::new());
            }
            if f[1] > 1 {
                for k in 0..f[1] {
                    let ang = (90.0 + 360.0 * k as f64 / f[1] as f64).to_radians();
                    dividers.push(b.make("shape_segment", &format!("d{i}_{k}"), json!({"from": [r3(cx), r3(cy)], "to": [r3(cx + rad * ang.cos()), r3(cy + rad * ang.sin())], "space": frame, "style": {"color": "primary", "width": 2}}))?);
                }
            }
            labels.push(b.text(&format!("l{i}"), &format!("{}/{}", f[0], f[1]), [r.x + cx, r.y + r.h - (cy + rad) - 40.0], 46.0, col, "center")?);
            decs.push(b.text(&format!("v{i}"), &format!("{:.3}", vals[i]), [r.x + cx, r.y + r.h - (cy - rad) + 40.0], 30.0, "muted", "center")?);
        }
    }
    // comparison text in order of size
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|x, y| vals[*x].total_cmp(&vals[*y]));
    let mut parts: Vec<String> = vec![];
    let mut colors: Vec<String> = vec![];
    for (k, i) in order.iter().enumerate() {
        if k > 0 {
            let sym = if (vals[order[k - 1]] - vals[*i]).abs() < 1e-12 { "=" } else { "<" };
            parts.push(sym.into());
            colors.push("primary".into());
        }
        parts.push(format!("{}/{}", fr[*i][0], fr[*i][1]));
        colors.push(palette[*i].clone());
    }
    let cmp = b.make("text_equation", "cmp", json!({"parts": parts, "at": [r.cx(), r.b() - 60.0], "size": 54, "colors": colors}))?;
    let biggest = *order.last().unwrap_or(&0);
    let all_equal = vals.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-12);

    let mut steps = b.title_steps();
    for (i, w) in wholes.iter().enumerate() {
        steps.push(b.st("anim_draw", json!({"target": w, "duration": 0.9}), 0.3 + 0.4 * i as f64));
    }
    for (i, l) in labels.iter().enumerate() {
        steps.push(b.st("anim_fade_in", json!({"target": l, "duration": 0.5}), 1.2 + 0.3 * i as f64));
    }
    b.beat(&format!("Two equal {} stand for one whole each.", if kind == "bars" { "bars" } else { "circles" }), steps, 4.0)?;

    let mut steps = vec![];
    let k = dividers.len().max(1) as f64;
    for (i, d) in dividers.iter().enumerate() {
        steps.push(b.st("anim_draw", json!({"target": d, "duration": 0.3}), 0.2 + 1.8 * i as f64 / k));
    }
    b.beat("Cut each whole into equal parts: the denominator says how many.", steps, 4.0)?;

    let mut steps = vec![];
    for (i, f) in fills.iter().enumerate() {
        if !f.is_empty() {
            steps.push(b.st("anim_fade_in", json!({"target": f, "duration": 0.8}), 0.3 + 1.1 * i as f64));
        }
        steps.push(b.st("anim_fade_in", json!({"target": decs[i], "duration": 0.6}), 0.9 + 1.1 * i as f64));
    }
    b.beat("Shade as many parts as the numerator says.", steps, 4.0)?;

    let steps = vec![b.st("anim_fade_in", json!({"target": cmp, "duration": 0.8}), 0.3)];
    let cap = if all_equal { "The shaded amounts are exactly equal.".to_string() } else { format!("Compare the shaded parts: {}/{} is the largest.", fr[biggest][0], fr[biggest][1]) };
    b.beat(&cap, steps, 4.0)?;
    if !all_equal && !fills[biggest].is_empty() {
        let t = b.abs(1.2);
        b.call("anim_pulse", json!({"target": fills[biggest], "start": t, "duration": 0.8}))?;
    }
    b.finish("fraction comparison", json!({"fractions": fr, "values": vals, "largest": fr[biggest]}))
}

// ---------------------------------------------------------------- linear_equation

fn coef(a: f64) -> String {
    if a == 1.0 {
        "x".into()
    } else if a == -1.0 {
        "−x".into()
    } else {
        format!("{}x", fnum(a).replace('-', "−"))
    }
}

fn paren_num(v: f64) -> String {
    if v < 0.0 { format!("({})", fnum(v)) } else { fnum(v) }
}

fn linear_equation(s: &mut Session, a: LinearEquationArgs) -> Result<Outcome> {
    s.batch("recipe_linear_equation", |s| linear_equation_in(s, a))
}

fn linear_equation_in(s: &mut Session, a: LinearEquationArgs) -> Result<Outcome> {
    let (ca, cb, cc) = (a.a.unwrap_or(2.0), a.b.unwrap_or(3.0), a.c.unwrap_or(11.0));
    if ![ca, cb, cc].iter().all(|v| v.is_finite() && v.abs() <= 1000.0) || ca == 0.0 {
        return Err(ToolError("a, b and c must be numbers between -1000 and 1000, and a must not be 0".into()));
    }
    let rhs1 = cc - cb;
    let sol = rhs1 / ca;
    let sol_t = fnum((sol * 1e4).round() / 1e4);
    // every step is checked by the CAS before anything is drawn
    let mut checks: Vec<Value> = vec![];
    let mut chains = vec![format!("{}*({sol})+({}) = {}", paren_num(ca), fnum(cb), fnum(cc))];
    if cb != 0.0 {
        chains.push(format!("{}*x+({})-({}) = {}*x", paren_num(ca), fnum(cb), fnum(cb), paren_num(ca)));
        chains.push(format!("{}-({}) = {}", fnum(cc), fnum(cb), fnum(rhs1)));
    }
    if ca != 1.0 {
        chains.push(format!("{}*x/({}) = x", paren_num(ca), fnum(ca)));
        chains.push(format!("{}/({}) = {}", fnum(rhs1), fnum(ca), fnum(sol)));
    }
    let mut b = Rb::new(s, "recipe_linear_equation", &a.base(), "le", "a", "accent")?;
    let acc = b.acc.clone();
    for ch in &chains {
        let o = b.call("math_check_steps", json!({"chain": ch}))?;
        if o.data["verified"] != json!(true) {
            return Err(ToolError(format!("internal check failed: the CAS could not verify `{ch}`")));
        }
        checks.push(json!({"chain": ch, "verified": true}));
    }
    b.title(&a.title, "Solving a linear equation")?;
    let r = b.reg;
    let b_sign = if cb < 0.0 { "−" } else { "+" };
    let line0: Vec<String> = if cb != 0.0 { vec![coef(ca), b_sign.into(), fnum(cb.abs()), "=".into(), fnum(cc).replace('-', "−")] } else { vec![coef(ca), "=".into(), fnum(cc).replace('-', "−")] };
    let line1: Vec<String> = vec![coef(ca), "=".into(), fnum(rhs1).replace('-', "−")];
    let line2: Vec<String> = vec!["x".into(), "=".into(), sol_t.replace('-', "−")];
    let ys = [r.cy() - 130.0, r.cy() - 10.0, r.cy() + 110.0];
    let cx = r.cx() - 120.0;
    let mut y_i = 0;
    let eq0 = b.make("text_equation", "eq0", json!({"parts": line0, "at": [cx, ys[y_i]], "size": 62, "colors": vec!["primary"; line0_len(cb)]}))?;
    y_i += 1;
    let eq1 = if cb != 0.0 {
        let id = b.make("text_equation", "eq1", json!({"parts": line1, "at": [cx, ys[y_i]], "size": 62}))?;
        y_i += 1;
        Some(id)
    } else {
        None
    };
    let eq2 = if ca != 1.0 { Some(b.make("text_equation", "eq2", json!({"parts": line2, "at": [cx, ys[y_i]], "size": 62, "colors": [acc, "primary", acc]}))?) } else { None };
    let last_y = ys[y_i.min(2)];
    let n1 = if cb != 0.0 { Some(b.text("n1", &format!("{}{} on both sides", if cb > 0.0 { "−" } else { "+" }, fnum(cb.abs())), [cx + 290.0, ys[1] + 19.0], 30.0, "warn", "left")?) } else { None };
    let n2 = if ca != 1.0 { Some(b.text("n2", &format!("÷{} on both sides", fnum(ca).replace('-', "−")), [cx + 290.0, ys[if cb != 0.0 { 2 } else { 1 }] + 19.0], 30.0, "warn", "left")?) } else { None };
    let check = b.text("check", &format!("Check: {}({}) {} {} = {}", fnum(ca), sol_t, if cb < 0.0 { "−" } else { "+" }, fnum(cb.abs()), fnum(cc)).replace(" + 0 ", " ").replace("1(", "(").replace('-', "−"), [r.cx(), (last_y + 110.0).min(r.b() - 30.0)], 32.0, "good", "center")?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_fade_in", json!({"target": eq0, "duration": 1.0}), 0.3));
    b.beat("Solve it by undoing the operations, one at a time, on both sides.", steps, 3.5)?;

    let mut last_eq = eq0.clone();
    if let (Some(e1), Some(n1)) = (&eq1, &n1) {
        // the moved term and its partner on the right
        let (t_b, t_c) = (format!("{eq0}.p2"), format!("{eq0}.p4"));
        let steps = vec![b.st("anim_recolor", json!({"target": t_b, "to": "warn", "duration": 0.5}), 0.3), b.st("anim_recolor", json!({"target": t_c, "to": "warn", "duration": 0.5}), 0.3)];
        b.beat(&format!("Undo the {} {}: {} {} from both sides.", if cb > 0.0 { "+" } else { "−" }, fnum(cb.abs()), if cb > 0.0 { "subtract" } else { "add" }, fnum(cb.abs())), steps, 3.8)?;
        let at = b.abs(0.8);
        b.call("anim_highlight", json!({"target": t_b, "style": "box", "color": "warn", "start": at, "duration": 1.0}))?;
        // the note sits next to the line the move produced and stays there
        let steps = vec![b.st("anim_fade_in", json!({"target": e1, "duration": 0.9}), 0.2), b.st("anim_fade_in", json!({"target": n1, "duration": 0.6}), 0.8)];
        b.beat(&format!("That leaves {} = {}.", coef(ca), fnum(rhs1).replace('-', "−")), steps, 3.2)?;
        last_eq = e1.clone();
    }
    if let (Some(e2), Some(n2)) = (&eq2, &n2) {
        let (t_x, t_c) = (format!("{last_eq}.p0"), format!("{last_eq}.p2"));
        let steps = vec![b.st("anim_recolor", json!({"target": t_x, "to": "warn", "duration": 0.5}), 0.3), b.st("anim_recolor", json!({"target": t_c, "to": "warn", "duration": 0.5}), 0.3)];
        b.beat(&format!("Now undo the multiplication: divide both sides by {}.", fnum(ca).replace('-', "−")), steps, 3.8)?;
        let steps = vec![b.st("anim_fade_in", json!({"target": e2, "duration": 0.9}), 0.2), b.st("anim_fade_in", json!({"target": n2, "duration": 0.6}), 0.8)];
        b.beat(&format!("So x = {sol_t}."), steps, 3.0)?;
        let at = b.abs(0.9);
        b.call("anim_highlight", json!({"target": e2, "style": "box", "start": at, "duration": 1.2}))?;
    }
    let steps = vec![b.st("anim_fade_in", json!({"target": check, "duration": 0.8}), 0.3)];
    b.beat("Check by putting the answer back into the equation.", steps, 3.5)?;
    b.finish("linear equation", json!({"solution": sol, "checks": checks, "verified": true}))
}

fn line0_len(cb: f64) -> usize {
    if cb != 0.0 { 5 } else { 3 }
}

// ---------------------------------------------------------------- angle_sum_triangle

fn angle_sum_triangle(s: &mut Session, a: AngleSumTriangleArgs) -> Result<Outcome> {
    s.batch("recipe_angle_sum_triangle", |s| angle_sum_triangle_in(s, a))
}

const ANGLE_SUM_CAPTIONS: [&str; 4] = ["Take any triangle.", "Mark its three angles.", "Tear off the corners and fit them together at a point.", "They make a straight line: the angles add up to 180°."];

fn angle_sum_triangle_in(s: &mut Session, a: AngleSumTriangleArgs) -> Result<Outcome> {
    let (al, be) = (a.alpha.unwrap_or(50.0), a.beta.unwrap_or(60.0));
    let ga = 180.0 - al - be;
    if ![al, be, ga].iter().all(|v| v.is_finite() && *v >= 15.0) {
        return Err(ToolError(format!("every angle needs at least 15 degrees (alpha {al}, beta {be}, gamma {})", fnum(ga))));
    }
    let mut b = Rb::new(s, "recipe_angle_sum_triangle", &a.base(), "as", "a", "b")?;
    b.title(&a.title, "The angles of a triangle add up to 180°")?;
    let r = b.clear_reg(&ANGLE_SUM_CAPTIONS);
    let fr = pixel_frame(&mut b, r)?;
    // triangle ABC in pixel units (y up): A bottom-left, B bottom-right, angles al, be at A, B
    let (ra, rb_) = (al.to_radians(), be.to_radians());
    let ac = rb_.sin() / (ra + rb_).sin();
    let c_unit = [ac * ra.cos(), ac * ra.sin()];
    let (xmin, xmax) = (0f64.min(c_unit[0]), 1f64.max(c_unit[0]));
    // the triangle takes the left part of the frame, as big as it will go; the straight line goes right
    let k = (r.w * 0.56 / (xmax - xmin)).min(r.h * 0.92 / c_unit[1]);
    let pa = [r.w * 0.03 - xmin * k, r.h * 0.04];
    let pb = [pa[0] + k, pa[1]];
    let pc = [pa[0] + c_unit[0] * k, pa[1] + c_unit[1] * k];
    let fmt_pt = |p: [f64; 2]| json!([r3(p[0]), r3(p[1])]);
    let tri = b.make("shape_polygon", "tri", json!({"points": [fmt_pt(pa), fmt_pt(pb), fmt_pt(pc)], "space": fr, "style": {"color": "primary", "width": 3, "fill": "primary", "fill_opacity": 0.06}}))?;
    // verify the angles with geometry measurements
    let mut measured = vec![];
    for (p0, v, p1) in [(pb, pa, pc), (pa, pb, pc), (pa, pc, pb)] {
        let o = b.call("geo_measure", json!({"kind": "angle", "points": [fmt_pt(p0), fmt_pt(v), fmt_pt(p1)], "space": fr}))?;
        measured.push(o.data["value"].as_f64().unwrap_or(0.0));
    }
    if (measured[0] - al).abs() > 0.05 || (measured[1] - be).abs() > 0.05 || (measured[2] - ga).abs() > 0.05 {
        return Err(ToolError(format!("internal check failed: measured angles {measured:?} differ from {al}, {be}, {ga}")));
    }
    let edges = [k, ac * k, k * ra.sin() / (ra + rb_).sin()];
    let rw = (0.34 * edges.iter().cloned().fold(f64::MAX, f64::min)).clamp(40.0, 150.0);
    // angle at each vertex: start and end direction (degrees, counter-clockwise)
    let wedges = [("A", pa, 0.0, al, "a"), ("B", pb, 180.0 - be, 180.0, "b"), ("C", pc, 180.0 + al, 360.0 - be, "c")];
    let vals = [al, be, ga];
    let sym = ["α", "β", "γ"];
    let lsz = b.fs(28.0);
    let mut corner = vec![];
    let mut corner_lab = vec![];
    for (i, (nm, p, a0, a1, col)) in wedges.iter().enumerate() {
        let id = b.make("shape_sector", &format!("w{nm}"), json!({"center": fmt_pt(*p), "radius": r3(rw), "from_angle": r3(*a0), "to_angle": r3(*a1), "space": fr, "style": {"color": col, "fill": col, "fill_opacity": 0.55}}))?;
        corner.push(id);
        let mid = ((a0 + a1) / 2.0).to_radians();
        // keep the whole label box outside the wedge's arc: distance along the bisector = arc radius + gap + the box's reach in that direction
        let txt = format!("{}°", fnum(vals[i]));
        let (tw, th) = (prayog_core::text::text_width(&txt, lsz as f32) as f64, lsz);
        let dist = rw + 10.0 + (mid.cos().abs() * tw + mid.sin().abs() * th) / 2.0;
        let lp = [p[0] + dist * mid.cos(), p[1] + dist * mid.sin()];
        corner_lab.push(b.make("text_add", &format!("c{nm}"), json!({"text": txt, "at": fmt_pt([lp[0], lp[1] - lsz * 0.3]), "space": fr, "size": lsz, "align": "center", "style": {"color": col}}))?);
    }
    // the straight line the torn-off corners land on, with the three angles side by side
    let o = [r.w * 0.80, r.h - rw - 8.0];
    let line = b.make("shape_segment", "line", json!({"from": fmt_pt([o[0] - rw * 1.2, o[1]]), "to": fmt_pt([o[0] + rw * 1.2, o[1]]), "space": fr, "style": {"color": "primary", "width": 3}}))?;
    let splits = [0.0, al, al + be, 180.0];
    let mut line_lab = vec![];
    for i in 0..3 {
        let mid = ((splits[i] + splits[i + 1]) / 2.0).to_radians();
        let lp = [o[0] + rw * 0.62 * mid.cos(), o[1] + rw * 0.62 * mid.sin() - lsz * 0.35];
        let (ssz, scol) = (b.fs(30.0), ["a", "b", "c"][i]);
        line_lab.push(b.make("text_add", &format!("sl{i}"), json!({"text": sym[i], "at": fmt_pt(lp), "space": fr, "size": ssz, "align": "center", "style": {"color": scol}}))?);
    }
    let eq_size = b.fs(38.0);
    let eq = b.make("text_equation", "eq", json!({"parts": [format!("{}°", fnum(al)), "+", format!("{}°", fnum(be)), "+", format!("{}°", fnum(ga)), "=", "180°"], "at": [r.x + o[0], r.b() - o[1] + eq_size * 1.6], "size": eq_size, "colors": ["a", "primary", "b", "primary", "c", "primary", "accent"]}))?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": tri, "duration": 1.6}), 0.3));
    b.beat(ANGLE_SUM_CAPTIONS[0], steps, 3.0)?;

    let mut steps = vec![];
    for i in 0..3 {
        steps.push(b.st("anim_fade_in", json!({"target": corner[i], "duration": 0.6}), 0.3 + 0.7 * i as f64));
        steps.push(b.st("anim_fade_in", json!({"target": corner_lab[i], "duration": 0.6}), 0.6 + 0.7 * i as f64));
    }
    b.beat(ANGLE_SUM_CAPTIONS[1], steps, 3.5)?;

    // each corner turns about its own vertex until it points the way it will lie on the line, then slides there
    let mut steps = vec![b.st("anim_draw", json!({"target": line, "duration": 0.8}), 0.1)];
    for (i, (_, p, a0, _, _)) in wedges.iter().enumerate() {
        let at = 1.0 + 1.6 * i as f64;
        let rot = angle_of(splits[i] - a0);
        steps.push(b.st("anim_fade_out", json!({"target": corner_lab[i], "duration": 0.3}), 0.4));
        steps.push(b.st("anim_rotate", json!({"target": corner[i], "angle": r3(rot), "about": fmt_pt(*p), "space": fr, "duration": 1.3}), at));
        steps.push(b.st("anim_move", json!({"target": corner[i], "by": fmt_pt([o[0] - p[0], o[1] - p[1]]), "space": fr, "duration": 1.3}), at));
        steps.push(b.st("anim_fade_in", json!({"target": line_lab[i], "duration": 0.5}), at + 1.1));
    }
    b.beat(ANGLE_SUM_CAPTIONS[2], steps, 6.8)?;
    let steps = vec![b.st("anim_fade_in", json!({"target": eq, "duration": 0.8}), 0.3)];
    b.beat(ANGLE_SUM_CAPTIONS[3], steps, 4.0)?;
    b.finish("angle sum of a triangle", json!({"angles": [al, be, ga], "sum": al + be + ga}))
}

// ---------------------------------------------------------------- limit_approach

fn limit_approach(s: &mut Session, a: LimitApproachArgs) -> Result<Outcome> {
    s.batch("recipe_limit_approach", |s| limit_approach_in(s, a))
}

fn limit_approach_in(s: &mut Session, a: LimitApproachArgs) -> Result<Outcome> {
    let f = a.f.clone().unwrap_or_else(|| "(x^2-1)/(x-1)".into());
    let e = Expr::parse(&f).map_err(|e| ToolError(format!("bad function `{f}`: {e}")))?;
    let mut fv = vec![];
    e.free_vars(&mut fv);
    if fv.iter().any(|v| v != "x") {
        return Err(ToolError(format!("the function may only use x, but `{f}` uses {}", fv.join(", "))));
    }
    let x0 = a.a.unwrap_or(1.0);
    if !x0.is_finite() {
        return Err(ToolError("a must be a finite number".into()));
    }
    let xr = a.x_range.unwrap_or([x0 - 3.0, x0 + 3.0]);
    if !(xr[0] < x0 && x0 < xr[1]) {
        return Err(ToolError(format!("x_range {xr:?} must contain a = {}", fnum(x0))));
    }
    let (l_left, l_right) = (eval_at(&f, x0 - 1e-6), eval_at(&f, x0 + 1e-6));
    let (Some(ll), Some(lr)) = (l_left, l_right) else {
        return Err(ToolError(format!("`{f}` is not defined just left and right of {}, so there is no limit to show", fnum(x0))));
    };
    if (ll - lr).abs() > 1e-3 * ll.abs().max(1.0) {
        return Err(ToolError(format!("the limit does not exist: from the left f approaches {}, from the right {}", fnum(ll), fnum(lr))));
    }
    let lim = (ll + lr) / 2.0;
    let lim_t = fnum((lim * 1e4).round() / 1e4);
    let defined_at = eval_at(&f, x0).is_some();
    let ya = y_axis_for(&[&f], xr[0], xr[1], false, true)?;
    if lim < ya[0] || lim > ya[1] {
        return Err(ToolError("the limit value lies outside the drawn y range; narrow x_range".into()));
    }
    let span = xr[1] - xr[0];
    let d0 = (span / 5.0).min(1.5);
    // the zoom window: half-width w around a, and the y range the function covers there
    let w = d0 * 0.5;
    let yz = y_axis_for(&[&f], x0 - w, x0 + w, false, false)?;
    let mut b = Rb::new(s, "recipe_limit_approach", &a.base(), "li", "a", "accent")?;
    let acc = b.acc.clone();
    let col = b.col.clone();
    b.title(&a.title, &format!("The limit of f(x) as x → {}", fnum(x0)))?;
    let cap4 = if defined_at { format!("Both sides agree: f(x) approaches {lim_t} as x approaches {}.", fnum(x0)) } else { format!("Both sides agree: f(x) approaches {lim_t}, even though f({}) is undefined.", fnum(x0)) };
    let caps = [format!("What does f(x) do as x gets close to {}?", fnum(x0)), "Come in from the left and from the right.".to_string(), "Zoom in: f(x) closes in on one value, L.".to_string(), cap4];
    let cap_refs: Vec<&str> = caps.iter().map(String::as_str).collect();
    let r = b.clear_reg(&cap_refs);
    let lim_r = (lim * 1e6).round() / 1e6;
    // the graph on the left; the zoom window and then the table of values in the right-hand column
    let rect = [r.x + 55.0, r.y + 6.0, r.w * 0.58 - 60.0, r.h - 30.0];
    let xa = nice_axis(xr[0], xr[1]);
    let ax = b.make("layout_axes", "ax", json!({"x_range": [xr[0], xr[1], xa[2]], "y_range": ya, "rect": rect, "label": "Axes"}))?;
    let zrect = [r.x + r.w * 0.665, r.y + 10.0, r.w * 0.32, r.h * 0.64];
    let (zlo, zhi) = (x0 - w, x0 + w);
    let zxa = nice_axis(zlo, zhi);
    let axz = b.make("layout_axes", "axz", json!({"x_range": [zxa[0], zxa[1], zxa[2]], "y_range": yz, "rect": zrect, "label": "Zoom axes"}))?;
    let d = b.var("d", d0)?;
    let gf = b.make("graph_function", "f", json!({"on": ax, "expr": f, "style": {"color": col, "width": 4}}))?;
    let gz = b.make("graph_function", "fz", json!({"on": axz, "expr": f, "style": {"color": col, "width": 4}}))?;
    let vl = b.make("graph_vline", "va", json!({"on": ax, "x": x0, "style": {"color": "muted"}}))?;
    let vlz = b.make("graph_vline", "vaz", json!({"on": axz, "x": x0, "style": {"color": "muted"}}))?;
    let hl = b.make("graph_hline", "hl", json!({"on": ax, "y": lim_r, "style": {"color": acc}}))?;
    let hlz = b.make("graph_hline", "hlz", json!({"on": axz, "y": lim_r, "style": {"color": acc}}))?;
    let xl = format!("{}-{d}", fnum(x0));
    let xrr = format!("{}+{d}", fnum(x0));
    let pl = b.make("graph_point_on", "pl", json!({"graph": gf, "x": xl, "style": {"color": "b"}}))?;
    let pr = b.make("graph_point_on", "pr", json!({"graph": gf, "x": xrr, "style": {"color": "c"}}))?;
    let plz = b.make("graph_point_on", "plz", json!({"graph": gz, "x": xl, "style": {"color": "b"}}))?;
    let prz = b.make("graph_point_on", "prz", json!({"graph": gz, "x": xrr, "style": {"color": "c"}}))?;
    let zbox = b.make("shape_rect", "zbox", json!({"at": [x0, r3((yz[0] + yz[1]) / 2.0)], "width": 2.0 * w, "height": r3(yz[1] - yz[0]), "anchor": "center", "space": ax, "style": {"color": acc, "width": 2, "dash": "dashed"}}))?;
    let dsz = b.fs(26.0);
    let dtext = b.make("text_value", "dtext", json!({"template": format!("distance from {} = {{{d}:.2f}}", fnum(x0)), "at": [zrect[0] + zrect[2] / 2.0, zrect[1] + zrect[3] + dsz * 2.7], "size": dsz, "align": "center", "style": {"color": "muted"}}))?;
    let hole_r = span * 0.012;
    let hole = b.make("shape_circle", "hole", json!({"center": [x0, lim_r], "radius": r3(hole_r), "space": ax, "style": {"color": acc, "width": 3, "fill": "#0f1117", "fill_opacity": 1}}))?;
    let zhole = if defined_at { None } else { Some(b.make("shape_circle", "zhole", json!({"center": [x0, lim_r], "radius": r3(w * 0.05), "space": axz, "style": {"color": acc, "width": 3, "fill": "#0f1117", "fill_opacity": 1}}))?) };
    let ltext = b.text("ltext", &format!("limit L = {lim_t}"), [rect[0] + rect[2] - 10.0, rect[1] + rect[3] - 18.0], b.fs(28.0), &acc, "right")?;
    // table of values
    let deltas = [0.5, 0.1, 0.01];
    let mut rows: Vec<Vec<String>> = vec![vec!["x".into(), "f(x)".into()]];
    let fmt_y = |y: f64| fnum((y * 1e4).round() / 1e4);
    for dl in deltas {
        let x = x0 - dl;
        rows.push(vec![fnum(x), eval_at(&f, x).map_or("undefined".into(), fmt_y)]);
    }
    rows.push(vec![fnum(x0), if defined_at { eval_at(&f, x0).map_or("?".into(), fmt_y) } else { "undefined".into() }]);
    for dl in deltas.iter().rev() {
        let x = x0 + dl;
        rows.push(vec![fnum(x), eval_at(&f, x).map_or("undefined".into(), fmt_y)]);
    }
    let tsz = b.fs(26.0);
    let row_h = (r.h / 8.0).min(52.0);
    let tbl = b.make("text_table", "tbl", json!({"rows": rows, "at": [r.x + r.w * 0.825, r.cy()], "col_width": r3(r.w * 0.17), "row_height": r3(row_h), "size": tsz}))?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": ax, "duration": 1.0}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": gf, "duration": 2.0}), 1.0));
    steps.push(b.st("anim_draw", json!({"target": vl, "duration": 0.8}), 3.0));
    b.beat(&caps[0], steps, 4.5)?;

    let mut steps = vec![];
    for id in [&pl, &pr] {
        steps.push(b.st("anim_fade_in", json!({"target": id, "duration": 0.5}), 0.0));
    }
    steps.push(b.st("anim_tween_var", json!({"var": d, "from": r3(d0), "to": r3(w * 0.9), "duration": 3.5}), 0.8));
    steps.push(b.st("anim_draw", json!({"target": hl, "duration": 0.8}), 3.6));
    b.beat(&caps[1], steps, 5.0)?;

    // zoom: a box on the graph, its magnified view in the right-hand column, and the points keep closing in there
    let mut steps = vec![b.st("anim_draw", json!({"target": zbox, "duration": 0.8}), 0.2), b.st("anim_draw", json!({"target": axz, "duration": 0.8}), 0.6)];
    for id in [&gz, &vlz] {
        steps.push(b.st("anim_draw", json!({"target": id, "duration": 1.0}), 1.1));
    }
    steps.push(b.st("anim_draw", json!({"target": hlz, "duration": 0.6}), 1.6));
    for id in [&plz, &prz, &dtext] {
        steps.push(b.st("anim_fade_in", json!({"target": id, "duration": 0.5}), 2.0));
    }
    steps.push(b.st("anim_tween_var", json!({"var": d, "from": r3(w * 0.9), "to": 0.02, "duration": 4.5}), 2.4));
    if let Some(z) = &zhole {
        steps.push(b.st("anim_fade_in", json!({"target": z, "duration": 0.6}), 6.4));
    }
    b.beat(&caps[2], steps, 7.4)?;

    let mut steps = vec![];
    for id in [&axz, &gz, &vlz, &hlz, &plz, &prz, &dtext, &zbox] {
        steps.push(b.st("anim_fade_out", json!({"target": id, "duration": 0.5}), 0.0));
    }
    if let Some(z) = &zhole {
        steps.push(b.st("anim_fade_out", json!({"target": z, "duration": 0.5}), 0.0));
    }
    steps.push(b.st("anim_fade_in", json!({"target": hole, "duration": 0.6}), 0.4));
    steps.push(b.st("anim_fade_in", json!({"target": ltext, "duration": 0.6}), 0.7));
    steps.push(b.st("anim_fade_in", json!({"target": tbl, "duration": 1.0}), 0.8));
    b.beat(&caps[3], steps, 6.0)?;
    let at = b.abs(1.8);
    b.call("anim_highlight", json!({"target": ltext, "style": "box", "start": at, "duration": 1.2}))?;
    b.finish("limit approach", json!({"f": f, "a": x0, "limit": lim, "defined_at_a": defined_at}))
}

// ---------------------------------------------------------------- area_of_circle

fn area_of_circle(s: &mut Session, a: AreaOfCircleArgs) -> Result<Outcome> {
    s.batch("recipe_area_of_circle", |s| area_of_circle_in(s, a))
}

fn area_of_circle_in(s: &mut Session, a: AreaOfCircleArgs) -> Result<Outcome> {
    let n = a.slices.unwrap_or(16);
    if !(8..=36).contains(&n) || !n.is_multiple_of(2) {
        return Err(ToolError(format!("slices must be an even number from 8 to 36, got {n}")));
    }
    let mut b = Rb::new(s, "recipe_area_of_circle", &a.base(), "ac", "a", "b")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, "The area of a circle")?;
    let caps = ["A circle of radius r. What is its area?".to_string(), format!("Cut it into {n} equal slices."), "Turn every other slice upside down and slot them together.".to_string(), "A near-rectangle: width half the circumference, height r.".to_string(), "Area = width × height = πr × r = πr².".to_string()];
    let cap_refs: Vec<&str> = caps.iter().map(String::as_str).collect();
    let r = b.clear_reg(&cap_refs);
    let fr = pixel_frame(&mut b, r)?;
    let theta = 360.0 / n as f64;
    let unit_chord = theta.to_radians();
    let eq_size = b.fs(52.0);
    // the circle on the left, the near-rectangle on the right, the equation underneath: both as big as the frame allows
    let row_units = (n as f64 / 2.0 + 0.5) * unit_chord;
    let rad = ((r.h - 4.0 - (1.3 * eq_size + 14.0)) / 2.0).min((r.w * 0.97 - 70.0) / (2.0 + 0.35 + row_units));
    let chord = rad * unit_chord;
    let row_w = (n as f64 / 2.0 + 0.5) * chord;
    let c0 = [r.w * 0.015 + rad, r.h - 4.0 - rad];
    let x_row = c0[0] + rad + 0.35 * rad;
    let y_b = c0[1] - rad / 2.0;
    let fmt_pt = |p: [f64; 2]| json!([r3(p[0]), r3(p[1])]);
    let ring = b.make("shape_circle", "ring", json!({"center": fmt_pt(c0), "radius": r3(rad), "space": fr, "style": {"color": "primary", "width": 3}}))?;
    let mut slices = vec![];
    for i in 0..n {
        let c = if i % 2 == 0 { &col } else { &acc };
        let id = b.make("shape_sector", &format!("s{i}"), json!({"center": fmt_pt(c0), "radius": r3(rad), "from_angle": r3(90.0 + i as f64 * theta), "to_angle": r3(90.0 + (i as f64 + 1.0) * theta), "space": fr, "style": {"color": c, "fill": c, "fill_opacity": 0.6, "width": 1.5}}))?;
        slices.push(id);
    }
    let rsz = b.fs(30.0);
    let rline = b.make("shape_segment", "rline", json!({"from": fmt_pt(c0), "to": fmt_pt([c0[0] + rad, c0[1]]), "space": fr, "style": {"color": "primary", "width": 2}}))?;
    let rlabel = b.text("rl", "r", [r.x + c0[0] + rad * 0.5, r.y + r.h - c0[1] + rsz * 1.15], rsz, "primary", "center")?;
    let width_x = x_row + row_w;
    let wbrace = b.make("shape_brace", "wb", json!({"from": fmt_pt([x_row, y_b - 14.0]), "to": fmt_pt([width_x, y_b - 14.0]), "text": "πr (half the circumference)", "space": fr, "depth": 18, "style": {"color": "accent"}}))?;
    let hbrace = b.make("shape_brace", "hb", json!({"from": fmt_pt([width_x + 14.0, y_b]), "to": fmt_pt([width_x + 14.0, y_b + rad]), "text": "r", "space": fr, "depth": 18, "style": {"color": "accent"}}))?;
    let eq = b.make("text_equation", "eq", json!({"parts": ["A", "=", "πr", "×", "r", "=", "πr²"], "at": [r.x + r.w * 0.5, r.b() - 0.62 * eq_size], "size": eq_size, "colors": ["accent", "primary", acc, "primary", col, "primary", "accent"]}))?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": ring, "duration": 1.2}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": rline, "duration": 0.6}), 1.4));
    steps.push(b.st("anim_fade_in", json!({"target": rlabel, "duration": 0.5}), 1.7));
    b.beat(&caps[0], steps, 3.5)?;

    let mut steps = vec![];
    for (i, sl) in slices.iter().enumerate() {
        steps.push(b.st("anim_fade_in", json!({"target": sl, "duration": 0.4}), 0.2 + 0.1 * i as f64));
    }
    let cut_end = 0.2 + 0.1 * n as f64;
    b.beat(&caps[1], steps, cut_end + 1.5)?;

    // each slice turns about the circle's centre, then slides into the row, alternately pointing up and down
    let mut steps = vec![];
    for (i, sl) in slices.iter().enumerate() {
        let phi = 90.0 + (i as f64 + 0.5) * theta;
        let (want, target) = if i % 2 == 0 {
            let k = (i / 2) as f64;
            (90.0, [x_row + k * chord + chord / 2.0, y_b])
        } else {
            let k = ((i - 1) / 2) as f64;
            (270.0, [x_row + k * chord + chord, y_b + rad])
        };
        let rot = angle_of(want - phi);
        let at = 0.3 + 0.18 * i as f64;
        steps.push(b.st("anim_rotate", json!({"target": sl, "angle": r3(rot), "about": fmt_pt(c0), "space": fr, "duration": 1.8}), at));
        steps.push(b.st("anim_move", json!({"target": sl, "by": fmt_pt([target[0] - c0[0], target[1] - c0[1]]), "space": fr, "duration": 1.8}), at));
    }
    let end = 0.3 + 0.18 * n as f64 + 1.8;
    b.beat(&caps[2], steps, end + 0.5)?;

    let mut steps = vec![];
    steps.push(b.st("anim_fade_in", json!({"target": wbrace, "duration": 0.8}), 0.2));
    steps.push(b.st("anim_fade_in", json!({"target": hbrace, "duration": 0.8}), 1.2));
    b.beat(&caps[3], steps, 4.5)?;

    let steps = vec![b.st("anim_fade_in", json!({"target": eq, "duration": 0.9}), 0.3)];
    b.beat(&caps[4], steps, 4.0)?;
    let at = b.abs(1.4);
    b.call("anim_highlight", json!({"target": eq, "style": "box", "start": at, "duration": 1.2}))?;
    b.finish("area of a circle", json!({"slices": n, "area_formula": "pi*r^2"}))
}
