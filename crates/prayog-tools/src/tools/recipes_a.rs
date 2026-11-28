//! Tier 4 recipes, part A: derivative_slope, pythagoras, unit_circle, riemann_convergence,
//! function_transform, vector_addition. Built only from tier 1-3 tools.
use super::recipes::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use prayog_core::expr::Expr;
use serde_json::json;

recipe_args!(
    /// The derivative as the slope of the tangent.
    DerivativeSlopeArgs {
        /// The function, a CAS expression in x (default "sin(x)").
        f: Option<String>,
        /// [x_min, x_max] of both graphs (default [-6.3, 6.3] for sin, otherwise [-4, 4]).
        x_range: Option<[f64; 2]>,
        /// x of the secant-to-tangent demo (default 1).
        x0: Option<f64>,
    }
);
recipe_args!(
    /// A right triangle with squares on its sides: a² + b² = c².
    PythagorasArgs {
        /// First leg (default 3).
        a: Option<f64>,
        /// Second leg (default 4).
        b: Option<f64>,
    }
);
recipe_args!(
    /// sin and cos as the height and width of a point on the unit circle.
    UnitCircleArgs {
        /// Angle in degrees the first beat pauses at (default 45).
        pause_at: Option<f64>,
        /// Final angle in degrees (default 360).
        sweep_to: Option<f64>,
    }
);
recipe_args!(
    /// Riemann rectangles whose total area converges to the integral as n grows.
    RiemannConvergenceArgs {
        /// The curve, a CAS expression in x (default "0.5*x^2+1").
        f: Option<String>,
        /// Interval [a, b] (default [0, 3]).
        interval: Option<[f64; 2]>,
        /// The rectangle counts to step through (default [4, 8, 16, 32]; each 1..=200, increasing).
        n_steps: Option<Vec<u32>>,
        /// left (default) | right | mid.
        mode: Option<String>,
    }
);
recipe_args!(
    /// g(x) = a·f(b(x − c)) + d, animated one parameter at a time.
    FunctionTransformArgs {
        /// The base function (default "sin(x)").
        f: Option<String>,
        /// [x_min, x_max] (default [-6.3, 6.3]).
        x_range: Option<[f64; 2]>,
        /// Final vertical stretch (default 2).
        a: Option<f64>,
        /// Final horizontal factor (default 2).
        b: Option<f64>,
        /// Final horizontal shift (default 1.5).
        c: Option<f64>,
        /// Final vertical shift (default 1).
        d: Option<f64>,
    }
);
recipe_args!(
    /// Adding two vectors tip to tail.
    VectorAdditionArgs {
        /// First vector [x, y] (default [3, 1]).
        u: Option<[f64; 2]>,
        /// Second vector [x, y] (default [1, 3]).
        v: Option<[f64; 2]>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("recipe_derivative_slope", "recipes", 4, "A 20 s segment: a function, a secant that closes in on the tangent, then the tangent slides along while its slope traces the derivative on a second axes. Returns {group, beats, objects}.", DerivativeSlopeArgs, r#"{"f":"sin(x)","x_range":[-6.3,6.3]}"#, derivative_slope),
        tool!("recipe_pythagoras", "recipes", 4, "A right triangle with a square on each side (areas labelled); for whole-number triples the unit tiles of the small squares slide into the big one. Then a² + b² = c² with numbers. Returns {group, beats, objects}.", PythagorasArgs, r#"{"a":3,"b":4}"#, pythagoras),
        tool!("recipe_unit_circle", "recipes", 4, "The unit circle with a point driven by an angle variable: its height and width are sin and cos, traced as waves on a second axes. Returns {group, beats, objects}.", UnitCircleArgs, r#"{"pause_at":45}"#, unit_circle),
        tool!("recipe_riemann_convergence", "recipes", 4, "Riemann rectangles under a curve; n steps up (4, 8, 16, 32 by default) while a side list shows each sum approaching the exact integral. Returns {group, beats, objects}.", RiemannConvergenceArgs, r#"{"f":"0.5*x^2+1","interval":[0,3]}"#, riemann_convergence),
        tool!("recipe_function_transform", "recipes", 4, "g(x) = a·f(b(x − c)) + d: the graph is shifted, then stretched, one parameter at a time, with live parameter read-outs. Returns {group, beats, objects}.", FunctionTransformArgs, r#"{"f":"x^2","x_range":[-4,4],"c":2,"d":1}"#, function_transform),
        tool!("recipe_vector_addition", "recipes", 4, "Two vectors added tip to tail, then the parallelogram and the resultant, with the component sum written out. Returns {group, beats, objects}.", VectorAdditionArgs, r#"{"u":[3,1],"v":[1,3]}"#, vector_addition),
    ]
}

fn fnum(v: f64) -> String {
    num(v)
}

/// Integral of f over [a, b] by Simpson's rule.
pub fn integral(f: &str, a: f64, b: f64) -> Option<f64> {
    let n = 2000;
    let h = (b - a) / n as f64;
    let mut sum = eval_at(f, a)? + eval_at(f, b)?;
    for i in 1..n {
        sum += eval_at(f, a + h * i as f64)? * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    Some(sum * h / 3.0)
}

fn check_f(f: &str) -> Result<()> {
    let e = Expr::parse(f).map_err(|e| ToolError(format!("bad function `{f}`: {e}")))?;
    let mut fv = vec![];
    e.free_vars(&mut fv);
    if fv.iter().any(|v| v != "x") {
        return Err(ToolError(format!("the function may only use x, but `{f}` uses {}", fv.join(", "))));
    }
    Ok(())
}

fn check_range(r: [f64; 2], what: &str) -> Result<()> {
    if r[0].is_finite() && r[1].is_finite() && r[0] < r[1] {
        Ok(())
    } else {
        Err(ToolError(format!("{what} must be [min, max] with min < max")))
    }
}

// ---------------------------------------------------------------- derivative_slope

fn derivative_slope(s: &mut Session, a: DerivativeSlopeArgs) -> Result<Outcome> {
    s.batch("recipe_derivative_slope", |s| derivative_slope_in(s, a))
}

fn derivative_slope_in(s: &mut Session, a: DerivativeSlopeArgs) -> Result<Outcome> {
    let f = a.f.clone().unwrap_or_else(|| "sin(x)".into());
    check_f(&f)?;
    let xr = a.x_range.unwrap_or(if a.f.is_none() { [-6.3, 6.3] } else { [-4.0, 4.0] });
    check_range(xr, "x_range")?;
    let df = Expr::parse(&f).map_err(ToolError)?.derivative("x").simplify().to_string();
    let x0 = a.x0.unwrap_or(1.0).clamp(xr[0], xr[1] - 1.0);
    let (ya, yb) = (y_axis_for(&[&f], xr[0], xr[1], false, true)?, y_axis_for(&[&df], xr[0], xr[1], false, true)?);
    let mut b = Rb::new(s, "recipe_derivative_slope", &a.base(), "ds", "a", "accent")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, "The derivative is the slope of the tangent")?;
    let caps = [format!("Here is the function f(x) = {f}."), "A secant joins two points. As the gap h shrinks it becomes the tangent.".to_string(), "Slide the point along: the slope of the tangent is traced below.".to_string(), format!("The slope curve is the derivative: f'(x) = {df}.")];
    let cap_refs: Vec<&str> = caps.iter().map(String::as_str).collect();
    let r = b.clear_reg(&cap_refs);
    // the function on top (it carries the secant demo, so it gets the taller axes), the slope curve below, both full width
    let (rx, rw) = (r.x + 55.0, r.w - 75.0);
    let top = [rx, r.y + 4.0, rw, r.h * 0.51];
    let bot = [rx, r.y + r.h * 0.62, rw, r.h * 0.35];
    // one tick per ~46 px so the tick labels of a short axis do not run into each other
    let (ya, yb) = (nice_axis_n(ya[0], ya[1], top[3] / 46.0), nice_axis_n(yb[0], yb[1], bot[3] / 46.0));
    let xa = nice_axis(xr[0], xr[1]);
    let ax1 = b.make("layout_axes", "ax1", json!({"x_range": [xr[0], xr[1], xa[2]], "y_range": ya, "rect": top, "label": "Function axes"}))?;
    let ax2 = b.make("layout_axes", "ax2", json!({"x_range": [xr[0], xr[1], xa[2]], "y_range": yb, "rect": bot, "label": "Slope axes"}))?;
    // keep the sliding tangent (260 px long) inside the axes: stop one half-length short of each end
    let m = 135.0 * (xr[1] - xr[0]) / rw;
    let (t_lo, t_hi) = (r3(xr[0] + m), r3(xr[1] - m));
    let t = b.var("t", t_lo)?;
    // the secant's far point and its extension stay inside the axes
    let h0 = r3(2.0f64.min(0.6 * (xr[1] - x0)));
    let h = b.var("h", h0)?;
    let gf = b.make("graph_function", "f", json!({"on": ax1, "expr": f, "style": {"color": col, "width": 4}}))?;
    let gd = b.make("graph_derivative", "df", json!({"of": gf, "on": ax2, "style": {"color": "warn", "opacity": 0.35, "dash": "dashed"}}))?;
    let lab1 = b.text("lab1", &format!("f(x) = {f}"), [top[0] + top[2] - 10.0, top[1] + 24.0], 24.0, &col, "right")?;
    let lab2 = b.text("lab2", &format!("slope of the tangent = f'(x) = {df}"), [bot[0] + bot[2] - 10.0, bot[1] + 24.0], 24.0, "warn", "right")?;
    // secant demo
    let xq = format!("{}+{h}", fnum(x0));
    let p = b.make("graph_point_on", "p", json!({"graph": gf, "x": x0, "style": {"color": acc}}))?;
    let q = b.make("graph_point_on", "q", json!({"graph": gf, "x": xq, "style": {"color": "warn"}}))?;
    let sec = b.make("graph_secant", "sec", json!({"graph": gf, "x1": x0, "x2": xq, "extend": r3(0.4f64.min(0.15 * (xr[1] - x0))), "style": {"color": "warn", "width": 3}}))?;
    let tan0 = b.make("graph_tangent", "tan0", json!({"graph": gf, "x": x0, "length": 300, "style": {"color": acc, "width": 3}}))?;
    let hval = b.make("text_value", "hval", json!({"template": format!("gap h = {{{h}:.2f}}"), "at": [top[0] + 90.0, top[1] + top[3] - 14.0], "size": 24, "style": {"color": "warn"}}))?;
    // sliding tangent
    let pt = b.make("graph_point_on", "pt", json!({"graph": gf, "x": t, "style": {"color": acc}}))?;
    let tan = b.make("graph_tangent", "tan", json!({"graph": gf, "x": t, "length": 260, "style": {"color": acc, "width": 3}}))?;
    let pt2 = b.make("graph_point_on", "pt2", json!({"graph": gd, "x": t, "style": {"color": "warn"}}))?;
    let slope = b.make("graph_trace", "slope", json!({"graph": gd, "x_from": t_lo, "x_to": t, "style": {"color": "warn", "width": 4}}))?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": ax1, "duration": 1.0}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": ax2, "duration": 1.0}), 0.6));
    steps.push(b.st("anim_draw", json!({"target": gf, "duration": 2.0}), 1.2));
    steps.push(b.st("anim_fade_in", json!({"target": lab1, "duration": 0.6}), 2.6));
    b.beat(&caps[0], steps, 4.0)?;

    let mut steps = vec![];
    for id in [&p, &q, &sec, &hval] {
        steps.push(b.st("anim_fade_in", json!({"target": id, "duration": 0.5}), 0.0));
    }
    steps.push(b.st("anim_tween_var", json!({"var": h, "from": h0, "to": 0.02, "duration": 4.5}), 0.8));
    steps.push(b.st("anim_fade_in", json!({"target": tan0, "duration": 0.6}), 5.4));
    b.beat(&caps[1], steps, 6.5)?;

    let mut steps = vec![];
    for id in [&q, &sec, &hval, &tan0, &p] {
        steps.push(b.st("anim_fade_out", json!({"target": id, "duration": 0.4}), 0.0));
    }
    for id in [&pt, &tan, &pt2, &gd, &lab2] {
        steps.push(b.st("anim_fade_in", json!({"target": id, "duration": 0.5}), 0.6));
    }
    steps.push(b.st("anim_draw", json!({"target": slope, "duration": 0.1}), 0.9));
    steps.push(b.st("anim_tween_var", json!({"var": t, "from": t_lo, "to": t_hi, "duration": 7.0, "ease": "linear"}), 1.2));
    b.beat(&caps[2], steps, 8.5)?;

    let at = b.abs(0.3);
    b.call("anim_highlight", json!({"target": lab2, "style": "box", "start": at, "duration": 1.2}))?;
    b.beat(&caps[3], vec![], 3.0)?;
    b.finish("derivative as slope", json!({"f": f, "derivative": df}))
}

// ---------------------------------------------------------------- pythagoras

fn pythagoras(s: &mut Session, a: PythagorasArgs) -> Result<Outcome> {
    s.batch("recipe_pythagoras", |s| pythagoras_in(s, a))
}

/// Square tiles are shown only for whole-number triples that stay readable: a² + b² = c² unit cells.
fn tiles_for(la: f64, lb: f64, lc: f64) -> bool {
    let whole = |v: f64| (v - v.round()).abs() < 1e-9;
    whole(la) && whole(lb) && whole(lc) && la <= 8.0 && lb <= 8.0 && la * la + lb * lb <= 100.0 + 1e-9
}

fn pythagoras_in(s: &mut Session, a: PythagorasArgs) -> Result<Outcome> {
    let (la, lb) = (a.a.unwrap_or(3.0), a.b.unwrap_or(4.0));
    if !(la.is_finite() && lb.is_finite() && la > 0.0 && lb > 0.0) {
        return Err(ToolError(format!("the legs must be positive numbers, got a = {la}, b = {lb}")));
    }
    if la / lb > 6.0 || lb / la > 6.0 {
        return Err(ToolError("the legs differ by more than 6 to 1: the small square would be too tiny to read; pick closer lengths".into()));
    }
    let lc = (la * la + lb * lb).sqrt();
    let tiles = tiles_for(la, lb, lc);
    let mut b = Rb::new(s, "recipe_pythagoras", &a.base(), "py", "a", "accent")?;
    b.title(&a.title, "Pythagoras' theorem")?;
    let caps = ["A right triangle: legs a and b, hypotenuse c.", "Build a square on each leg: areas a² and b².", "And a square on the hypotenuse: its area is c².", if tiles { "Slide the tiles of both small squares into the big one." } else { "The small squares together equal the big one." }, "So a² + b² = c²."];
    let r = b.clear_reg(&caps);
    // figure: right angle at B, leg AB = a (horizontal), leg BC = b (vertical), hypotenuse CA = c; it fills the left 60%
    let (fw, fh) = (r.w * 0.60, r.h);
    let ppu = (fw / (la + 2.0 * lb)).min(fh / (lb + 2.0 * la));
    let (fcx, fcy) = (r.x + fw / 2.0, r.cy());
    let bx = fcx - (la / 2.0) * ppu;
    let by = fcy + (lb / 2.0) * ppu;
    // y-up units -> canvas
    let cv = |x: f64, y: f64| -> [f64; 2] { [r3(bx + x * ppu), r3(by - y * ppu)] };
    // B is the right angle at the origin; A at (a, 0); C at (0, b); the squares lie outward
    let (pa, pb, pc) = (cv(la, 0.0), cv(0.0, 0.0), cv(0.0, lb));
    let tri = b.make("shape_polygon", "tri", json!({"points": [pa, pb, pc], "style": {"color": "primary", "width": 3, "fill": "primary", "fill_opacity": 0.08}}))?;
    let ra = b.make("shape_right_angle", "ra", json!({"at": pb, "dir1": [1, 0], "dir2": [0, -1], "size": 22, "style": {"color": "primary"}}))?;
    let sq = b.call("geo_squares_on_sides", json!({"a": pa, "b": pb, "c": pc, "id": b.id("sq")}))?;
    // children: AB (colour a), BC (b), CA (c); the last created is the group
    let kids = sq.created[..3].to_vec();
    let (sq_a, sq_b, sq_c) = (kids[0].clone(), kids[1].clone(), kids[2].clone());
    let cols = ["a", "b", "c"];
    let centroid = [(pa[0] + pb[0] + pc[0]) / 3.0, (pa[1] + pb[1] + pc[1]) / 3.0];
    let mid = |p: [f64; 2], q: [f64; 2]| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
    // unit tiles of the leg squares and their slots in the hypotenuse square (whole-number triples only)
    let mut tile_ids: Vec<String> = vec![];
    let mut tile_moves: Vec<([f64; 2], f64)> = vec![];
    if tiles {
        let (na, nb, nc) = (la.round() as usize, lb.round() as usize, lc.round() as usize);
        let hyp = [(pa[0] - pc[0]) / (lc * ppu), (pa[1] - pc[1]) / (lc * ppu)];
        let mut nrm = [-hyp[1], hyp[0]];
        if (mid(pc, pa)[0] - centroid[0]) * nrm[0] + (mid(pc, pa)[1] - centroid[1]) * nrm[1] < 0.0 {
            nrm = [-nrm[0], -nrm[1]];
        }
        // the angle a cell turns to sit in the hypotenuse square: the grid's turn, modulo a quarter turn
        let up = |v: [f64; 2]| (-v[1]).atan2(v[0]).to_degrees();
        let turn = {
            let mut d = (up(hyp) - 0.0) % 90.0;
            if d > 45.0 {
                d -= 90.0;
            }
            if d <= -45.0 {
                d += 90.0;
            }
            d
        };
        let slot = |k: usize| -> [f64; 2] {
            let (i, j) = ((k % nc) as f64 + 0.5, (k / nc) as f64 + 0.5);
            [pc[0] + (i * hyp[0] + j * nrm[0]) * ppu, pc[1] + (i * hyp[1] + j * nrm[1]) * ppu]
        };
        let mut cells: Vec<([f64; 2], usize)> = vec![];
        for j in 0..na {
            for i in 0..na {
                cells.push(([pb[0] + (i as f64 + 0.5) * ppu, pb[1] + (j as f64 + 0.5) * ppu], 0));
            }
        }
        for j in 0..nb {
            for i in 0..nb {
                cells.push(([pb[0] - (j as f64 + 0.5) * ppu, pb[1] - (i as f64 + 0.5) * ppu], 1));
            }
        }
        for (k, (c, which)) in cells.iter().enumerate() {
            let h = ppu / 2.0;
            let pts = [[c[0] - h, c[1] - h], [c[0] + h, c[1] - h], [c[0] + h, c[1] + h], [c[0] - h, c[1] + h]].map(|p| [r3(p[0]), r3(p[1])]);
            let col = cols[*which];
            let id = b.make("shape_polygon", &format!("t{k}"), json!({"points": pts, "style": {"color": col, "width": 1.5, "fill": col, "fill_opacity": 0.35}}))?;
            let to = slot(k);
            tile_ids.push(id);
            tile_moves.push(([to[0] - c[0], to[1] - c[1]], turn));
        }
    }
    // side letters inside the triangle, area labels in the squares
    let inward = |m: [f64; 2], k: f64| -> [f64; 2] {
        let d = [centroid[0] - m[0], centroid[1] - m[1]];
        let l = d[0].hypot(d[1]).max(1e-9);
        [m[0] + d[0] / l * k, m[1] + d[1] / l * k]
    };
    let (la_pos, lb_pos, lc_pos) = (inward(mid(pa, pb), 16.0), inward(mid(pb, pc), 16.0), inward(mid(pc, pa), 16.0));
    let ssz = b.fs(28.0);
    let side_a = b.text("la", "a", [la_pos[0], la_pos[1] + ssz * 0.3], ssz, cols[0], "center")?;
    let side_b = b.text("lb", "b", [lb_pos[0], lb_pos[1] + ssz * 0.3], ssz, cols[1], "center")?;
    let side_c = b.text("lc", "c", [lc_pos[0], lc_pos[1] + ssz * 0.3], ssz, cols[2], "center")?;
    // square centres: midpoint of side pushed outward by half the side
    let out = |p: [f64; 2], q: [f64; 2]| -> [f64; 2] {
        let m = mid(p, q);
        let side = (q[0] - p[0]).hypot(q[1] - p[1]);
        let d = [m[0] - centroid[0], m[1] - centroid[1]];
        // outward unit normal of the edge, away from the centroid
        let e = [q[0] - p[0], q[1] - p[1]];
        let nrm = [-e[1] / side, e[0] / side];
        let sgn = if nrm[0] * d[0] + nrm[1] * d[1] >= 0.0 { 1.0 } else { -1.0 };
        [m[0] + nrm[0] * sgn * side / 2.0, m[1] + nrm[1] * sgn * side / 2.0]
    };
    let (ca, cb, cc) = (out(pa, pb), out(pb, pc), out(pc, pa));
    let fs = |sq: f64| b.fs(if sq * ppu * ppu > 6000.0 { 28.0 } else { 24.0 });
    let (a2, b2, c2) = (la * la, lb * lb, lc * lc);
    let (fa, fb, fc) = (fs(a2), fs(b2), fs(c2));
    let area_a = b.text("aa", &format!("a² = {}", fnum(a2)), [ca[0], ca[1] + fa * 0.33], fa, cols[0], "center")?;
    let area_b = b.text("ab", &format!("b² = {}", fnum(b2)), [cb[0], cb[1] + fb * 0.33], fb, cols[1], "center")?;
    let area_c = b.text("ac", &format!("c² = {}", fnum(c2)), [cc[0], cc[1] + fc * 0.33], fc, cols[2], "center")?;
    // equation panel on the right
    let px = r.x + r.w * 0.80;
    let esz = b.fs(54.0);
    let eq1 = b.make("text_equation", "eq1", json!({"parts": ["a²", "+", "b²", "=", "c²"], "at": [px, r.cy() - esz * 1.5], "size": esz, "colors": [cols[0], "primary", cols[1], "primary", cols[2]]}))?;
    let eq2 = b.make("text_equation", "eq2", json!({"parts": [fnum(a2), "+", fnum(b2), "=", fnum(c2)], "at": [px, r.cy()], "size": esz, "colors": [cols[0], "primary", cols[1], "primary", cols[2]]}))?;
    let cval = if (lc - lc.round()).abs() < 1e-9 { format!("c = {}", fnum(lc)) } else { format!("c ≈ {}", fnum((lc * 1000.0).round() / 1000.0)) };
    let ctext = b.text("cval", &cval, [px, r.cy() + esz * 1.7], esz * 0.85, cols[2], "center")?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": tri, "duration": 1.5}), 0.3));
    steps.push(b.st("anim_fade_in", json!({"target": ra, "duration": 0.5}), 1.6));
    for (i, t) in [&side_a, &side_b, &side_c].iter().enumerate() {
        steps.push(b.st("anim_fade_in", json!({"target": t, "duration": 0.5}), 1.8 + 0.3 * i as f64));
    }
    b.beat(caps[0], steps, 4.0)?;

    let mut steps = vec![];
    for (i, (sqid, lab)) in [(&sq_a, &area_a), (&sq_b, &area_b)].iter().enumerate() {
        let at = 0.2 + 2.0 * i as f64;
        steps.push(b.st("anim_draw", json!({"target": sqid, "duration": 1.0}), at));
        steps.push(b.st("anim_fade_in", json!({"target": lab, "duration": 0.6}), at + 0.8));
    }
    if tiles {
        let na = (la.round() as usize).pow(2);
        for (k, t) in tile_ids.iter().enumerate() {
            let at = if k < na { 1.0 } else { 3.0 };
            steps.push(b.st("anim_fade_in", json!({"target": t, "duration": 0.6}), at));
        }
    }
    b.beat(caps[1], steps, 4.6)?;

    let mut steps = vec![];
    steps.push(b.st("anim_draw", json!({"target": sq_c, "duration": 1.2}), 0.2));
    steps.push(b.st("anim_fade_in", json!({"target": area_c, "duration": 0.6}), 1.2));
    b.beat(caps[2], steps, 3.2)?;

    // the area moves: every unit tile of a² and b² turns with the hypotenuse square's grid and slides in
    let mut steps = vec![];
    if tiles {
        let n = tile_ids.len() as f64;
        for (k, t) in tile_ids.iter().enumerate() {
            let at = 0.3 + 2.2 * k as f64 / n;
            let (by_, turn) = tile_moves[k];
            steps.push(b.st("anim_rotate", json!({"target": t, "angle": r3(turn), "duration": 1.6}), at));
            steps.push(b.st("anim_move", json!({"target": t, "by": [r3(by_[0]), r3(by_[1])], "duration": 1.6}), at));
        }
    } else {
        for (k, id) in [&sq_a, &sq_b].iter().enumerate() {
            steps.push(b.st("anim_pulse", json!({"target": id, "duration": 0.6}), 0.3 + 0.8 * k as f64));
        }
        steps.push(b.st("anim_pulse", json!({"target": sq_c, "duration": 0.7}), 1.8));
    }
    b.beat(caps[3], steps, if tiles { 4.6 } else { 3.4 })?;

    let mut steps = vec![];
    steps.push(b.st("anim_fade_in", json!({"target": eq1, "duration": 0.8}), 0.2));
    steps.push(b.st("anim_fade_in", json!({"target": eq2, "duration": 0.8}), 1.4));
    steps.push(b.st("anim_fade_in", json!({"target": ctext, "duration": 0.8}), 2.6));
    b.beat(caps[4], steps, 4.5)?;
    for (k, id) in [&sq_a, &sq_b].iter().enumerate() {
        let at = b.abs(0.4 + 0.5 * k as f64);
        b.call("anim_pulse", json!({"target": id, "start": at, "duration": 0.6}))?;
    }
    let at = b.abs(1.4);
    b.call("anim_pulse", json!({"target": sq_c, "start": at, "duration": 0.7}))?;
    b.finish("Pythagoras", json!({"legs": [la, lb], "hypotenuse": (lc * 1e6).round() / 1e6, "areas": [a2, b2, c2]}))
}

// ---------------------------------------------------------------- unit_circle

fn unit_circle(s: &mut Session, a: UnitCircleArgs) -> Result<Outcome> {
    s.batch("recipe_unit_circle", |s| unit_circle_in(s, a))
}

// 6.283185307 is the intentionally truncated literal used in scene output, not exact TAU.
#[allow(clippy::approx_constant)]
fn unit_circle_in(s: &mut Session, a: UnitCircleArgs) -> Result<Outcome> {
    let pause = a.pause_at.unwrap_or(45.0);
    let sweep = a.sweep_to.unwrap_or(360.0);
    if !(pause.is_finite() && sweep.is_finite() && pause > 0.0 && sweep > pause && sweep <= 360.0) {
        return Err(ToolError(format!("need 0 < pause_at < sweep_to <= 360 degrees, got {pause} and {sweep}")));
    }
    let mut b = Rb::new(s, "recipe_unit_circle", &a.base(), "uc", "a", "accent")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, "Sine and cosine on the unit circle")?;
    let r = b.reg;
    let side = (r.h * 0.9).min(r.w * 0.40);
    let left = [r.x + 40.0, r.cy() - side / 2.0, side, side];
    let rx0 = left[0] + side + 90.0;
    let right = [rx0, left[1], r.r() - rx0 - 20.0, side];
    let axl = b.make("layout_axes", "axl", json!({"x_range": [-1.5, 1.5, 0.5], "y_range": [-1.5, 1.5, 0.5], "rect": left, "label": "Unit circle axes"}))?;
    let axr = b.make("layout_axes", "axr", json!({"x_range": [0, 7, 1], "y_range": [-1.5, 1.5, 0.5], "rect": right, "label": "Wave axes"}))?;
    let th = b.var("th", 0.0)?;
    let deg = b.var("deg", 0.0)?;
    let circ = b.make("graph_parametric", "circ", json!({"on": axl, "x": "cos(s)", "y": "sin(s)", "s_range": [0, 6.283185307], "style": {"color": col, "width": 4}}))?;
    let (cx, sy) = (format!("cos({th})"), format!("sin({th})"));
    let radius = b.make("shape_segment", "rad", json!({"from": [0, 0], "to": [cx, sy], "space": axl, "style": {"color": acc, "width": 4}}))?;
    let dot = b.make("shape_point", "dot", json!({"at": [cx, sy], "space": axl, "radius": 8, "style": {"color": acc}}))?;
    let vproj = b.make("shape_segment", "vproj", json!({"from": [cx, sy], "to": [cx, 0], "space": axl, "style": {"color": "b", "width": 4}}))?;
    let hproj = b.make("shape_segment", "hproj", json!({"from": [0, 0], "to": [cx, 0], "space": axl, "style": {"color": "c", "width": 4}}))?;
    let arc = b.make("graph_parametric", "arc", json!({"on": axl, "x": format!("0.28*cos(s*{th})"), "y": format!("0.28*sin(s*{th})"), "s_range": [0, 1], "style": {"color": acc, "width": 3}}))?;
    let ang = b.make("text_value", "ang", json!({"template": format!("θ = {{{deg}:.0f}}°"), "at": [left[0] + 12.0, left[1] + 26.0], "size": 28, "align": "left", "style": {"color": acc}}))?;
    let sinw = b.make("graph_function", "sinw", json!({"on": axr, "expr": "sin(x)", "style": {"color": "b", "opacity": 0.25, "dash": "dashed"}}))?;
    let cosw = b.make("graph_function", "cosw", json!({"on": axr, "expr": "cos(x)", "style": {"color": "c", "opacity": 0.25, "dash": "dashed"}}))?;
    let strace = b.make("graph_trace", "strace", json!({"graph": sinw, "x_from": 0, "x_to": th, "style": {"color": "b", "width": 4}}))?;
    let ctrace = b.make("graph_trace", "ctrace", json!({"graph": cosw, "x_from": 0, "x_to": th, "style": {"color": "c", "width": 4}}))?;
    let sdot = b.make("graph_point_on", "sdot", json!({"graph": sinw, "x": th, "style": {"color": "b"}}))?;
    let cdot = b.make("graph_point_on", "cdot", json!({"graph": cosw, "x": th, "style": {"color": "c"}}))?;
    let lsin = b.text("lsin", "sin θ  (height)", [right[0] + right[2] - 8.0, right[1] + 24.0], 24.0, "b", "right")?;
    let lcos = b.text("lcos", "cos θ  (width)", [right[0] + right[2] - 8.0, right[1] + 54.0], 24.0, "c", "right")?;
    let wave_x = b.text("lx", "θ in radians", [right[0] + right[2] / 2.0, right[1] + right[3] + 36.0], 22.0, "muted", "center")?;
    let p_rad = pause.to_radians();
    let s_rad = sweep.to_radians();

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": axl, "duration": 1.0}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": axr, "duration": 1.0}), 0.6));
    steps.push(b.st("anim_draw", json!({"target": circ, "duration": 2.0}), 1.2));
    steps.push(b.st("anim_fade_in", json!({"target": wave_x, "duration": 0.6}), 2.4));
    b.beat("A circle of radius 1, centred at the origin: the unit circle.", steps, 4.0)?;

    let mut steps = vec![];
    for id in [&radius, &dot, &vproj, &hproj, &arc, &ang, &lsin, &lcos, &sinw, &cosw, &sdot, &cdot] {
        steps.push(b.st("anim_fade_in", json!({"target": id, "duration": 0.5}), 0.0));
    }
    steps.push(b.st("anim_draw", json!({"target": strace, "duration": 0.1}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": ctrace, "duration": 0.1}), 0.3));
    steps.push(b.st("anim_tween_var", json!({"var": th, "from": 0.0, "to": r3(p_rad), "duration": 2.5}), 0.8));
    steps.push(b.st("anim_tween_var", json!({"var": deg, "from": 0.0, "to": pause, "duration": 2.5}), 0.8));
    b.beat("Turn by an angle θ. The point's height is sin θ and its width is cos θ.", steps, 4.5)?;

    let mut steps = vec![];
    steps.push(b.st("anim_tween_var", json!({"var": th, "from": r3(p_rad), "to": r3(s_rad), "duration": 8.0, "ease": "linear"}), 0.3));
    steps.push(b.st("anim_tween_var", json!({"var": deg, "from": pause, "to": sweep, "duration": 8.0, "ease": "linear"}), 0.3));
    b.beat("Keep turning: the heights draw the sine wave and the widths the cosine wave.", steps, 9.0)?;
    b.finish("unit circle", json!({"pause_at": pause, "sweep_to": sweep}))
}

// ---------------------------------------------------------------- riemann_convergence

fn riemann_sum(f: &str, a: f64, b: f64, n: u32, mode: &str) -> Option<f64> {
    let w = (b - a) / n as f64;
    let k = match mode {
        "left" => 0.0,
        "mid" => 0.5,
        _ => 1.0,
    };
    let mut sum = 0.0;
    for i in 0..n {
        sum += eval_at(f, a + (i as f64 + k) * w)? * w;
    }
    Some(sum)
}

/// The counter expression: the step the tweened `var` is heading to (held, never an in-between count).
fn counter_expr(var: &str, steps: &[u32]) -> String {
    let mut e = format!("{}", steps[0]);
    for w in steps.windows(2) {
        e += &format!("+{}*min(1,ceil(max(0,({var}-{})/{})))", w[1] - w[0], w[0], w[1] - w[0]);
    }
    e
}

fn riemann_convergence(s: &mut Session, a: RiemannConvergenceArgs) -> Result<Outcome> {
    s.batch("recipe_riemann_convergence", |s| riemann_convergence_in(s, a))
}

fn riemann_convergence_in(s: &mut Session, a: RiemannConvergenceArgs) -> Result<Outcome> {
    let f = a.f.clone().unwrap_or_else(|| "0.5*x^2+1".into());
    check_f(&f)?;
    let iv = a.interval.unwrap_or([0.0, 3.0]);
    check_range(iv, "interval")?;
    let steps_n = a.n_steps.clone().unwrap_or_else(|| vec![4, 8, 16, 32]);
    if steps_n.is_empty() || steps_n.len() > 6 || steps_n.iter().any(|n| !(1..=200).contains(n)) || steps_n.windows(2).any(|w| w[0] >= w[1]) {
        return Err(ToolError("n_steps must be 1 to 6 increasing counts, each between 1 and 200 (e.g. [4, 8, 16, 32])".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "left".into());
    if !["left", "right", "mid"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (left, right or mid)")));
    }
    let exact = integral(&f, iv[0], iv[1]).ok_or_else(|| ToolError(format!("`{f}` is not defined on [{}, {}]", fnum(iv[0]), fnum(iv[1]))))?;
    let sums: Vec<f64> = steps_n.iter().map(|n| riemann_sum(&f, iv[0], iv[1], *n, &mode).unwrap_or(f64::NAN)).collect();
    let max_n = *steps_n.last().unwrap_or(&32);
    let span = iv[1] - iv[0];
    let xa = nice_axis(iv[0] - 0.12 * span, iv[1] + 0.2 * span);
    let ya = y_axis_for(&[&f], iv[0], iv[1], true, false)?;
    let mut b = Rb::new(s, "recipe_riemann_convergence", &a.base(), "rc", "a", "b")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, "Riemann sums converge to the integral")?;
    let r = b.reg;
    let rect = [r.x + 55.0, r.y + 6.0, r.w * 0.66 - 60.0, r.h - 40.0];
    let ax = b.make("layout_axes", "ax", json!({"x_range": xa, "y_range": ya, "rect": rect, "label": "Axes"}))?;
    let n = b.var("n", steps_n[0] as f64)?;
    let gf = b.make("graph_function", "f", json!({"on": ax, "expr": f, "style": {"color": col, "width": 4}}))?;
    let area = b.make("graph_area", "area", json!({"graph": gf, "from": iv[0], "to": iv[1], "style": {"color": "muted", "fill": "muted", "fill_opacity": 0.12, "width": 1}}))?;
    let rects = b.make("graph_riemann", "rects", json!({"graph": gf, "from": iv[0], "to": iv[1], "n": n, "max_n": max_n, "mode": mode, "style": {"color": acc}}))?;
    let panel_x = rect[0] + rect[2] + 50.0;
    let nval = b.make("text_value", "nval", json!({"template": format!("n = {{{}:.0f}} rectangles", counter_expr(&n, &steps_n)), "at": [panel_x, rect[1] + 34.0], "size": 30, "align": "left", "style": {"color": acc}}))?;
    let mut rows = vec![];
    for (i, (nn, sm)) in steps_n.iter().zip(&sums).enumerate() {
        let id = b.text(&format!("row{i}"), &format!("n = {nn:<3} sum ≈ {:.3}", sm), [panel_x, rect[1] + 100.0 + 44.0 * i as f64], 24.0, &acc, "left")?;
        rows.push(id);
    }
    let exact_t = b.text("exact", &format!("exact area = {}", fnum((exact * 1e4).round() / 1e4)), [panel_x, rect[1] + 100.0 + 44.0 * steps_n.len() as f64 + 20.0], 28.0, "accent", "left")?;
    let (fa, fb) = (fnum(iv[0]), fnum(iv[1]));
    let int_t = b.text("int", &format!("area from {fa} to {fb} = ?"), [panel_x, rect[1] + 34.0], 26.0, "muted", "left")?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": ax, "duration": 1.0}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": gf, "duration": 1.8}), 1.0));
    steps.push(b.st("anim_fade_in", json!({"target": area, "duration": 0.8}), 2.6));
    steps.push(b.st("anim_fade_in", json!({"target": int_t, "duration": 0.6}), 2.8));
    b.beat("The shaded region under the curve is the area we want.", steps, 4.0)?;

    let mut steps = vec![];
    steps.push(b.st("anim_fade_in", json!({"target": rects, "duration": 0.8}), 0.0));
    steps.push(b.st("anim_fade_out", json!({"target": int_t, "duration": 0.4}), 0.0));
    steps.push(b.st("anim_fade_in", json!({"target": nval, "duration": 0.6}), 0.5));
    steps.push(b.st("anim_fade_in", json!({"target": rows[0], "duration": 0.6}), 0.9));
    b.beat(&format!("Approximate it with {} thin rectangles and add up their areas.", steps_n[0]), steps, 3.5)?;

    let mut steps = vec![];
    let mut t = 0.3;
    for k in 1..steps_n.len() {
        steps.push(b.st("anim_tween_var", json!({"var": n, "from": steps_n[k - 1] as f64, "to": steps_n[k] as f64, "duration": 1.6, "ease": "linear"}), t));
        // the counter jumps to the step's target as the tween starts, so its row appears with it
        steps.push(b.st("anim_fade_in", json!({"target": rows[k], "duration": 0.6}), t));
        t += 2.4;
    }
    b.beat("Use more, thinner rectangles: the sum creeps closer to the true area.", steps, 3.0 + 2.4 * (steps_n.len() as f64 - 1.0))?;

    let mut steps = vec![];
    steps.push(b.st("anim_fade_in", json!({"target": exact_t, "duration": 0.8}), 0.2));
    b.beat("In the limit the sums reach the exact area, which is the integral.", steps, 4.0)?;
    let at = b.abs(0.6);
    b.call("anim_highlight", json!({"target": exact_t, "style": "box", "start": at, "duration": 1.2}))?;
    b.finish("Riemann convergence", json!({"exact": exact, "sums": sums, "n_steps": steps_n}))
}

// ---------------------------------------------------------------- function_transform

fn function_transform(s: &mut Session, a: FunctionTransformArgs) -> Result<Outcome> {
    s.batch("recipe_function_transform", |s| function_transform_in(s, a))
}

fn function_transform_in(s: &mut Session, a: FunctionTransformArgs) -> Result<Outcome> {
    let f = a.f.clone().unwrap_or_else(|| "sin(x)".into());
    check_f(&f)?;
    let xr = a.x_range.unwrap_or([-6.3, 6.3]);
    check_range(xr, "x_range")?;
    let (ta, tb, tc, td) = (a.a.unwrap_or(2.0), a.b.unwrap_or(2.0), a.c.unwrap_or(1.5), a.d.unwrap_or(1.0));
    if [ta, tb, tc, td].iter().any(|v| !v.is_finite()) || ta == 0.0 || tb == 0.0 {
        return Err(ToolError("a and b must be non-zero numbers; c and d finite".into()));
    }
    // the y range must hold every state the graph passes through: d, then c, then b, then a (a grows the curve last)
    let state = |a: f64, b: f64, c: f64, d: f64| format!("({})*({})+({})", fnum(a), crate::scene::subst_ident(&f, "x", &format!("(({})*(x-({})))", fnum(b), fnum(c))), fnum(d));
    let mut states: Vec<String> = vec![];
    let lerp = |from: f64, to: f64, k: f64| from + (to - from) * k;
    for k in 0..=4 {
        let k = k as f64 / 4.0;
        states.push(state(1.0, 1.0, 0.0, lerp(0.0, td, k)));
        states.push(state(1.0, 1.0, lerp(0.0, tc, k), td));
        states.push(state(1.0, lerp(1.0, tb, k), tc, td));
        states.push(state(lerp(1.0, ta, k), tb, tc, td));
    }
    let refs: Vec<&str> = states.iter().map(String::as_str).chain(std::iter::once(f.as_str())).collect();
    let ya = y_axis_for(&refs, xr[0], xr[1], true, false)?;
    let mut b = Rb::new(s, "recipe_function_transform", &a.base(), "ft", "a", "accent")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, "Transforming a function")?;
    let r = b.reg;
    let rect = [r.x + 55.0, r.y + 6.0, r.w * 0.68 - 60.0, r.h - 40.0];
    let xa = nice_axis(xr[0], xr[1]);
    let ax = b.make("layout_axes", "ax", json!({"x_range": [xr[0], xr[1], xa[2]], "y_range": ya, "rect": rect, "label": "Axes"}))?;
    let (va, vb, vc, vd) = (b.var("a", 1.0)?, b.var("b", 1.0)?, b.var("c", 0.0)?, b.var("d", 0.0)?);
    let g = format!("{va}*({})+{vd}", crate::scene::subst_ident(&f, "x", &format!("({vb}*(x-{vc}))")));
    let gf = b.make("graph_function", "f", json!({"on": ax, "expr": f, "style": {"color": "muted", "width": 3, "dash": "dashed"}}))?;
    // a graph may not use variables, so g is a parametric curve (x = s, y = g(s)) that follows a, b, c and d
    let gg = b.make("graph_parametric", "g", json!({"on": ax, "x": "s", "y": crate::scene::subst_ident(&g, "x", "s"), "s_range": [xr[0], xr[1]], "style": {"color": col, "width": 4}}))?;
    let px = rect[0] + rect[2] + 40.0;
    let ft = b.text("ftext", &format!("f(x) = {f}"), [px, rect[1] + 30.0], 26.0, "muted", "left")?;
    let gt = b.text("gtext", "g(x) = a·f(b(x − c)) + d", [px, rect[1] + 74.0], 26.0, &col, "left")?;
    let mut readouts = vec![];
    for (i, (name, var)) in [("a", &va), ("b", &vb), ("c", &vc), ("d", &vd)].iter().enumerate() {
        let id = b.make("text_value", &format!("r{name}"), json!({"template": format!("{name} = {{{var}:.1f}}"), "at": [px + 10.0, rect[1] + 150.0 + 52.0 * i as f64], "size": 30, "align": "left", "style": {"color": acc}}))?;
        readouts.push(id);
    }

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": ax, "duration": 1.0}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": gf, "duration": 1.6}), 1.0));
    steps.push(b.st("anim_draw", json!({"target": gg, "duration": 1.0}), 2.4));
    steps.push(b.st("anim_fade_in", json!({"target": ft, "duration": 0.6}), 2.8));
    steps.push(b.st("anim_fade_in", json!({"target": gt, "duration": 0.6}), 3.2));
    for (i, r) in readouts.iter().enumerate() {
        steps.push(b.st("anim_fade_in", json!({"target": r, "duration": 0.5}), 3.6 + 0.2 * i as f64));
    }
    b.beat("Start with f (dashed). The graph g begins as an exact copy of it.", steps, 5.2)?;

    let plan = [(&vd, 0.0, td, 3usize, "d moves the graph up (or down).", "d"), (&vc, 0.0, tc, 2, "c slides it to the right (or left).", "c"), (&vb, 1.0, tb, 1, "b squeezes (b > 1) or widens (b < 1) it horizontally.", "b"), (&va, 1.0, ta, 0, "a stretches it vertically.", "a")];
    for (var, from, to, ri, cap, _name) in plan {
        let mut steps = vec![];
        steps.push(b.st("anim_tween_var", json!({"var": var, "from": from, "to": to, "duration": 2.6}), 0.6));
        b.beat(cap, steps, 4.0)?;
        let at = b.abs(0.1);
        b.call("anim_highlight", json!({"target": readouts[ri], "style": "box", "start": at, "duration": 1.2}))?;
    }
    b.finish("function transform", json!({"f": f, "g": g, "final": {"a": ta, "b": tb, "c": tc, "d": td}}))
}

// ---------------------------------------------------------------- vector_addition

fn vector_addition(s: &mut Session, a: VectorAdditionArgs) -> Result<Outcome> {
    s.batch("recipe_vector_addition", |s| vector_addition_in(s, a))
}

fn vector_addition_in(s: &mut Session, a: VectorAdditionArgs) -> Result<Outcome> {
    let (u, v) = (a.u.unwrap_or([3.0, 1.0]), a.v.unwrap_or([1.0, 3.0]));
    if u.iter().chain(v.iter()).any(|x| !x.is_finite()) || (u[0] == 0.0 && u[1] == 0.0) || (v[0] == 0.0 && v[1] == 0.0) {
        return Err(ToolError("u and v must be non-zero vectors [x, y]".into()));
    }
    if u.iter().chain(v.iter()).any(|x| x.abs() > 50.0) {
        return Err(ToolError("components must be between -50 and 50".into()));
    }
    let w = [u[0] + v[0], u[1] + v[1]];
    let xs = [0.0, u[0], v[0], w[0]];
    let ys = [0.0, u[1], v[1], w[1]];
    let lo = |a: &[f64; 4]| a.iter().cloned().fold(f64::INFINITY, f64::min).floor() - 1.0;
    let hi = |a: &[f64; 4]| a.iter().cloned().fold(f64::NEG_INFINITY, f64::max).ceil() + 1.0;
    let (xr, yr) = ([lo(&xs), hi(&xs)], [lo(&ys), hi(&ys)]);
    let mut b = Rb::new(s, "recipe_vector_addition", &a.base(), "va", "a", "b")?;
    let (col, acc) = (b.col.clone(), b.acc.clone());
    b.title(&a.title, "Adding vectors tip to tail")?;
    let r = b.reg;
    let area = Reg { x: r.x + 40.0, y: r.y, w: r.w * 0.64 - 40.0, h: r.h - 20.0 };
    let rect = equal_rect(area, xr, yr);
    let step = nice_axis(xr[0], xr[1])[2].min(nice_axis(yr[0], yr[1])[2]).max(1.0);
    let ax = b.make("layout_axes", "ax", json!({"x_range": [xr[0], xr[1], step], "y_range": [yr[0], yr[1], step], "rect": rect, "label": "Axes"}))?;
    let vec_st = |c: &str, dash: bool| if dash { json!({"color": c, "width": 3, "dash": "dashed", "opacity": 0.55}) } else { json!({"color": c, "width": 5}) };
    let vu = b.make("shape_vector", "u", json!({"components": u, "space": ax, "style": vec_st(&col, false)}))?;
    let vv = b.make("shape_vector", "v", json!({"components": v, "from": u, "space": ax, "style": vec_st(&acc, false)}))?;
    let vv0 = b.make("shape_vector", "v0", json!({"components": v, "space": ax, "style": vec_st(&acc, true)}))?;
    let vu0 = b.make("shape_vector", "u0", json!({"components": u, "from": v, "space": ax, "style": vec_st(&col, true)}))?;
    let vw = b.make("shape_vector", "w", json!({"components": w, "space": ax, "style": json!({"color": "accent", "width": 6})}))?;
    // labels beside each vector (offset perpendicular, in axes units)
    let unit_off = |p: [f64; 2], q: [f64; 2], k: f64| -> [f64; 2] {
        let d = [q[0] - p[0], q[1] - p[1]];
        let l = d[0].hypot(d[1]);
        let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        [r3(m[0] - d[1] / l * k), r3(m[1] + d[0] / l * k)]
    };
    let k = 0.45 * ((xr[1] - xr[0]).max(yr[1] - yr[0]) / 8.0).max(0.6);
    let tu = b.make("text_add", "tu", json!({"text": "u", "at": unit_off([0.0, 0.0], u, -k), "space": ax, "size": 30, "style": {"color": col}}))?;
    let tv = b.make("text_add", "tv", json!({"text": "v", "at": unit_off(u, w, -k), "space": ax, "size": 30, "style": {"color": acc}}))?;
    let tw = b.make("text_add", "tw", json!({"text": "u + v", "at": unit_off([0.0, 0.0], w, k * 1.3), "space": ax, "size": 30, "style": {"color": "accent"}}))?;
    let px = r.x + r.w * 0.82;
    let fv = |p: [f64; 2]| format!("({}, {})", fnum(p[0]), fnum(p[1]));
    let l1 = b.text("l1", &format!("u = {}", fv(u)), [px, r.cy() - 90.0], 34.0, &col, "center")?;
    let l2 = b.text("l2", &format!("v = {}", fv(v)), [px, r.cy() - 35.0], 34.0, &acc, "center")?;
    let l3 = b.text("l3", &format!("u + v = ({} + {}, {} + {})", fnum(u[0]), fnum(v[0]), fnum(u[1]), fnum(v[1])), [px, r.cy() + 40.0], 26.0, "primary", "center")?;
    let l4 = b.text("l4", &format!("= {}", fv(w)), [px, r.cy() + 90.0], 40.0, "accent", "center")?;

    let mut steps = b.title_steps();
    steps.push(b.st("anim_draw", json!({"target": ax, "duration": 1.2}), 0.3));
    steps.push(b.st("anim_draw", json!({"target": vu, "duration": 1.2}), 1.5));
    steps.push(b.st("anim_fade_in", json!({"target": tu, "duration": 0.5}), 2.4));
    steps.push(b.st("anim_fade_in", json!({"target": l1, "duration": 0.6}), 2.4));
    b.beat("Draw the first vector u from the origin.", steps, 4.0)?;

    let mut steps = vec![];
    steps.push(b.st("anim_draw", json!({"target": vv, "duration": 1.2}), 0.3));
    steps.push(b.st("anim_fade_in", json!({"target": tv, "duration": 0.5}), 1.2));
    steps.push(b.st("anim_fade_in", json!({"target": l2, "duration": 0.6}), 1.2));
    b.beat("Start the second vector v where u ends: tip to tail.", steps, 4.0)?;

    let mut steps = vec![];
    steps.push(b.st("anim_draw", json!({"target": vv0, "duration": 0.8}), 0.2));
    steps.push(b.st("anim_draw", json!({"target": vu0, "duration": 0.8}), 0.5));
    steps.push(b.st("anim_draw", json!({"target": vw, "duration": 1.2}), 1.5));
    steps.push(b.st("anim_fade_in", json!({"target": tw, "duration": 0.5}), 2.4));
    b.beat("u + v goes from the start of u to the tip of v, closing a parallelogram.", steps, 5.5)?;

    let mut steps = vec![];
    steps.push(b.st("anim_fade_in", json!({"target": l3, "duration": 0.6}), 0.2));
    steps.push(b.st("anim_fade_in", json!({"target": l4, "duration": 0.6}), 1.4));
    b.beat("In components, add x with x and y with y.", steps, 3.5)?;
    let at = b.abs(0.8);
    b.call("anim_pulse", json!({"target": vw, "start": at, "duration": 0.7}))?;
    b.finish("vector addition", json!({"u": u, "v": v, "sum": w}))
}
