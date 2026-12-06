//! 2.5D default and `style: "flat"` opt-out of rollout batch M4 (geometry constructions, diagrams, primitives, maths tools).
//! The look is a panel under the drawing plus shadows / gradients as `style`; the coordinate maths must be identical to the flat
//! scene and no label may be hidden or added.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn flat(mut args: Value) -> Value {
    match args.get_mut("style").and_then(Value::as_object_mut) {
        Some(m) => {
            m.insert("preset".into(), json!("flat"));
        }
        None => args["style"] = json!("flat"),
    }
    args
}

fn obj<'a>(s: &'a Session, id: &str) -> Option<&'a Value> {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id)
}

fn maths(s: &Session, plate: &str) -> Vec<Value> {
    s.scene()["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["id"] != plate && !o["id"].as_str().unwrap().ends_with("_plate"))
        .map(|o| {
            let mut o = o.clone();
            let m = o.as_object_mut().unwrap();
            m.remove("style");
            if let Some(c) = m.get_mut("children").and_then(Value::as_array_mut) {
                c.retain(|x| x != plate && !x.as_str().unwrap().ends_with("_plate"));
            }
            o
        })
        .collect()
}

fn lints(s: &mut Session) -> Vec<String> {
    let l = call(s, "lint_scene", json!({})).unwrap();
    l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|i| format!("{} {}", i["code"], i["ids"])).collect()
}

/// `axes`: layout_axes args to make first. `plate`: id of the panel (None: none expected). `styled`: objects with a shadow / gradient in 2.5D
/// and none flat.
fn both(axes: Option<Value>, tool: &str, mut args: Value, plate: Option<&str>, styled: &[&str]) {
    // recipes script their own timeline (no `reveal`)
    if !tool.starts_with("recipe_") {
        args["reveal"] = json!(true);
    }
    let mut a = session();
    let mut f = session();
    for s in [&mut a, &mut f] {
        if let Some(ax) = &axes {
            call(s, "layout_axes", ax.clone()).unwrap();
        }
    }
    call(&mut a, tool, args.clone()).unwrap_or_else(|e| panic!("{tool}: {e}"));
    call(&mut f, tool, flat(args)).unwrap_or_else(|e| panic!("{tool} flat: {e}"));
    let look = |st: &Value| st.get("shadow").is_some() || st.get("gradient").is_some();
    if let Some(p) = plate {
        let pl = obj(&a, p).unwrap_or_else(|| panic!("2.5D: no panel `{p}`"));
        assert!(pl["points"].as_array().unwrap().len() == 4);
        assert!(obj(&f, p).is_none(), "flat: a panel was made");
        let order: Vec<&str> = a.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
        let at = order.iter().position(|i| *i == p).unwrap();
        for id in styled {
            assert!(at < order.iter().position(|i| i == id).unwrap(), "panel must sit under `{id}`");
        }
        let in_group = a.scene()["objects"].as_array().unwrap().iter().any(|o| o["children"].as_array().is_some_and(|c| c.iter().any(|x| x == p)));
        let axes_reveal = a.scene()["timeline"].as_array().unwrap().iter().any(|t| t["target"] == p);
        assert!(in_group || axes_reveal, "the panel is neither in the tool's group nor revealed on its own");
    }
    for id in styled {
        let st = obj(&a, id).unwrap_or_else(|| panic!("no `{id}`"))["style"].clone();
        assert!(look(&st), "{id}: no 2.5D look in {st}");
        let sf = obj(&f, id).unwrap()["style"].clone();
        assert!(!look(&sf), "{id}: flat still has a look: {sf}");
    }
    assert_eq!(maths(&a, plate.unwrap_or("-")), maths(&f, plate.unwrap_or("-")), "the 2.5D look changed the maths");
    let (la, lf) = (lints(&mut a), lints(&mut f));
    let new: Vec<&String> = la.iter().filter(|l| !lf.contains(l)).collect();
    assert!(new.is_empty(), "new lint in 2.5D: {new:?}");
}

fn ax() -> Option<Value> {
    Some(json!({"id": "ax", "x_range": [-1, 8, 1], "y_range": [-1, 6, 1], "rect": [190, 80, 900, 540], "reveal": true}))
}

#[test]
fn geo_constructions() {
    let sp = json!("ax");
    both(ax(), "geo_midpoint", json!({"a": [0, 0], "b": [6, 2], "space": sp, "id": "g"}), Some("ax_plate"), &["g"]);
    both(ax(), "geo_perpendicular", json!({"through": [3, 3], "to": [[0, 0], [6, 0]], "space": sp, "id": "g"}), Some("ax_plate"), &["g"]);
    both(ax(), "geo_parallel", json!({"through": [3, 3], "to": [[0, 0], [6, 1]], "space": sp, "id": "g"}), Some("ax_plate"), &["g"]);
    both(ax(), "geo_perp_bisector", json!({"a": [0, 0], "b": [6, 2], "space": sp, "id": "g"}), Some("ax_plate"), &["seg1", "pt1"]);
    both(ax(), "geo_angle_bisector", json!({"vertex": [0, 0], "a": [5, 0], "b": [2, 4], "space": sp, "id": "g"}), Some("ax_plate"), &["g"]);
    both(ax(), "geo_circumcircle", json!({"a": [0, 0], "b": [6, 0], "c": [2, 4], "space": sp, "id": "g"}), Some("ax_plate"), &["par1", "pt1"]);
    both(ax(), "geo_squares_on_sides", json!({"a": [0, 0], "b": [3, 0], "c": [0, 4], "space": sp, "id": "g"}), Some("ax_plate"), &["poly1", "poly3"]);
    both(ax(), "geo_reflect", json!({"points": [[1, 1], [3, 1], [2, 3]], "line": [[0, 0], [0, 1]], "polygon": true, "space": sp, "id": "g"}), Some("ax_plate"), &["g"]);
}

#[test]
fn diagrams() {
    both(
        None,
        "diagram_tree",
        json!({"root_label": "Start", "branches": [{"label": "A", "prob": 0.4, "children": [{"label": "C", "prob": 0.5}, {"label": "D", "prob": 0.5}]}, {"label": "B", "prob": 0.6}], "at": [200, 360], "width": 700, "height": 300, "id": "tr"}),
        Some("tr_plate"),
        &["tr_n0", "tr_e1"],
    );
    both(None, "layout_columns_addition", json!({"a": 478, "b": 256, "op": "+", "at": [640, 360], "id": "col"}), Some("col_plate"), &[]);
}

#[test]
fn number_line_jump_arc() {
    let mk = |st: Option<&str>| {
        let mut s = session();
        call(&mut s, "layout_number_line", json!({"id": "nl", "range": [0, 100, 10], "at": [140, 400], "length": 1000})).unwrap();
        let mut a = json!({"line": "nl", "from": 38, "to": 58, "label": "+20", "id": "j"});
        if let Some(st) = st {
            a["style"] = json!(st);
        }
        call(&mut s, "number_line_jump", a).unwrap();
        s
    };
    let (a, f) = (mk(None), mk(Some("flat")));
    assert!(obj(&a, "j").unwrap()["style"].get("shadow").is_some(), "2.5D: no shadow on the arc");
    assert!(obj(&f, "j").unwrap()["style"].get("shadow").is_none(), "flat: shadow on the arc");
    let strip = |s: &Session| -> Vec<Value> { s.scene()["objects"].as_array().unwrap().iter().map(|o| { let mut o = o.clone(); o.as_object_mut().unwrap().remove("style"); o }).collect() };
    assert_eq!(strip(&a), strip(&f));
}

#[test]
fn primitives() {
    both(None, "grid_of_squares", json!({"rows": 3, "cols": 4, "at": [640, 360], "highlight": {"row": 0, "col": 0, "rows": 3, "cols": 2}, "row_labels": ["3"], "col_labels": ["4"], "id": "g"}), Some("g_plate"), &["g_r0c0", "g_r2c3"]);
    // moving parts (the beam turns, pans swing): shadows and lit weights, no panel
    both(None, "balance_scale", json!({"left": [1, 1, "x"], "right": [3], "at": [640, 360], "id": "b"}), None, &["b_L0", "b_base"]);
    both(None, "function_box", json!({"expression": "x+2", "inputs": ["1", "2"], "id": "f"}), None, &["f_box"]);
}

#[test]
fn math_marks() {
    let ax = Some(json!({"id": "ax", "x_range": [-4, 4, 1], "y_range": [-3, 6, 1], "rect": [190, 80, 900, 540], "reveal": true}));
    // the dots are marks of the tool, so they are lit beads on the panel; the function itself is drawn by graph_function (own batch)
    both(ax.clone(), "math_roots", json!({"of": "x^2-2", "on": "ax", "mark": true, "x_range": [-3, 3]}), Some("ax_plate"), &["pt1"]);
    both(ax, "math_extrema", json!({"of": "x^3-3*x", "on": "ax", "mark": true, "x_range": [-3, 3]}), Some("ax_plate"), &["pt1"]);
}

#[test]
fn recipes_on_axes() {
    both(None, "recipe_derivative_slope", json!({"f": "sin(x)"}), Some("ds_ax1_plate"), &["ds_f", "ds_pt"]);
    both(None, "recipe_unit_circle", json!({}), Some("uc_axl_plate"), &["uc_dot", "uc_strace"]);
    both(None, "recipe_riemann_convergence", json!({}), Some("rc_ax_plate"), &["rc_f"]);
    both(None, "recipe_function_transform", json!({"f": "x^2", "x_range": [-4, 4]}), Some("ft_ax_plate"), &["ft_g"]);
    both(None, "recipe_limit_approach", json!({"f": "(x^2-1)/(x-1)", "a": 1}), Some("li_axz_plate"), &["li_f", "li_pl"]);
    both(None, "recipe_vector_addition", json!({}), Some("va_ax_plate"), &["va_u", "va_w"]);
}

#[test]
fn recipes_on_the_canvas() {
    // pieces slide and turn, so there is no panel: gradients and shadows only
    both(None, "recipe_pythagoras", json!({}), None, &["poly1", "py_t0"]);
    both(None, "recipe_number_line_arithmetic", json!({}), None, &["nl_dot"]);
    both(None, "recipe_fraction_compare", json!({}), None, &["fc_f0"]);
    both(None, "recipe_angle_sum_triangle", json!({}), None, &["as_wA_fill"]);
    both(None, "recipe_area_of_circle", json!({}), None, &["ac_s0_fill"]);
}

// ---- M3 leftovers

fn num_of(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap()
}

#[test]
fn inequality_objective_label_is_not_crossed_by_a_line() {
    let mut s = session();
    call(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-1, 8, 1], "y_range": [-1, 8, 1], "rect": [190, 80, 900, 540]})).unwrap();
    call(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "constraints": ["x+y<=7", "x>=1", "y>=1", "y<=2*x+1"], "objective": "3*x+2*y", "goal": "max", "id": "iq"})).unwrap();
    let t = obj(&s, "iq_obj").unwrap();
    let txt = t["text"].as_str().unwrap();
    let (ax, ay) = (num_of(&t["at"][0]), num_of(&t["at"][1]));
    // data units -> pixels (axes rect 190,80,900x540; x -1..8, y -1..8)
    let (px, py) = (|x: f64| 190.0 + (x + 1.0) / 9.0 * 900.0, |y: f64| 80.0 + (8.0 - y) / 9.0 * 540.0);
    let w = 0.6 * 24.0 * txt.chars().count() as f64;
    let (l, r) = match t["align"].as_str() {
        Some("right") => (px(ax) - w, px(ax)),
        _ => (px(ax), px(ax) + w),
    };
    let (top, bot) = (py(ay) - 12.0, py(ay) + 12.0);
    // boundaries as segments in data space, sampled
    let lines: [Box<dyn Fn(f64) -> f64>; 4] = [Box::new(|x| 7.0 - x), Box::new(|_| f64::NAN), Box::new(|_| 1.0), Box::new(|x| 2.0 * x + 1.0)];
    for (i, f) in lines.iter().enumerate() {
        for k in 0..=900 {
            let x = -1.0 + 9.0 * k as f64 / 900.0;
            let y = if i == 1 { f64::NAN } else { f(x) };
            if y.is_finite() {
                let (qx, qy) = (px(x), py(y));
                assert!(!(qx >= l && qx <= r && qy >= top && qy <= bot), "constraint {i} crosses the objective label `{txt}` at ({qx:.0},{qy:.0})");
            }
        }
    }
    // x >= 1 is a vertical line
    assert!(!(px(1.0) >= l && px(1.0) <= r), "x = 1 crosses the objective label");
    // the iso-line 3x+2y=20
    for k in 0..=900 {
        let x = -1.0 + 9.0 * k as f64 / 900.0;
        let y = (20.0 - 3.0 * x) / 2.0;
        let (qx, qy) = (px(x), py(y));
        assert!(!(qx >= l && qx <= r && qy >= top && qy <= bot), "the iso-line crosses the objective label");
    }
}

#[test]
fn grid_transform_lines_carry_no_shadow() {
    let mut s = session();
    call(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-3, 3, 1], "y_range": [-3, 3, 1], "rect": [190, 80, 900, 540]})).unwrap();
    call(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [[1, 1], [0, 1]], "id": "gt"})).unwrap();
    let has = |id: &str| obj(&s, id).unwrap_or_else(|| panic!("no {id}")).get("style").is_some_and(|st| st.get("shadow").is_some());
    assert!(!has("gt_h1") && !has("gt_v1"), "the transformed grid lines keep a shadow");
    assert!(has("gt_e1"), "the basis arrow lost its shadow");
}

#[test]
fn algebra_tiles_panel_fits_the_drawing() {
    let mut s = session();
    call(&mut s, "algebra_tiles", json!({"mode": "factor", "b": 5, "c": 6, "id": "at"})).unwrap();
    let p = obj(&s, "at_plate").unwrap()["points"].as_array().unwrap().clone();
    let xs: Vec<f64> = p.iter().map(|q| num_of(&q[0])).collect();
    let w = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!(w < 800.0, "the tiles panel is {w} px wide: it should fit the drawing, not the whole default rect");
}

/// Screen-pixel bounding box [x0, y0, x1, y1] of a frame item's `points` (or its centre `c` and size when it has no points).
fn item_box(it: &Value) -> Option<[f64; 4]> {
    let pts = it.get("points")?.as_array()?;
    let (mut b, mut any) = ([f64::MAX, f64::MAX, f64::MIN, f64::MIN], false);
    for p in pts {
        let (x, y) = (p[0].as_f64()?, p[1].as_f64()?);
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        any = true;
    }
    any.then_some(b)
}

#[test]
fn algebra_tiles_start_inside_the_panel_and_canvas() {
    for (b, c) in [(5, 6), (-1, -6), (3, -4)] {
        let mut s = session();
        let o = call(&mut s, "algebra_tiles", json!({"mode": "factor", "b": b, "c": c, "id": "at"})).unwrap();
        let sc: prayog_core::Scene = serde_json::from_value(s.scene().clone()).unwrap();
        let plate = obj(&s, "at_plate").unwrap()["points"].as_array().unwrap().clone();
        let xs: Vec<f64> = plate.iter().map(|q| num_of(&q[0])).collect();
        let ys: Vec<f64> = plate.iter().map(|q| -num_of(&q[1])).collect();
        let pb = [xs.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MAX, f64::min), xs.iter().cloned().fold(f64::MIN, f64::max), ys.iter().cloned().fold(f64::MIN, f64::max)];
        let (t0, t1) = (o.data["start"].as_f64().unwrap(), o.data["end"].as_f64().unwrap());
        let mut seen = 0;
        let mut t = t0;
        while t <= t1 {
            for it in prayog_core::frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()) {
                let id = it["id"].as_str().unwrap_or("");
                let is_tile = id == "at_s" || id.starts_with("at_x") || id.starts_with("at_u");
                if !is_tile || it["opacity"].as_f64().unwrap_or(0.0) < 0.01 {
                    continue;
                }
                let Some(bx) = item_box(&it) else { continue };
                seen += 1;
                let eps = 1.0;
                assert!(bx[0] >= pb[0] - eps && bx[1] >= pb[1] - eps && bx[2] <= pb[2] + eps && bx[3] <= pb[3] + eps, "b {b} c {c} t {t:.2}: tile {id} box {bx:?} is outside the panel {pb:?}");
                assert!(bx[0] >= 0.0 && bx[1] >= 0.0 && bx[2] <= 1280.0 && bx[3] <= 720.0, "tile {id} {bx:?} outside the canvas");
            }
            t += 0.1;
        }
        assert!(seen > 10, "b {b} c {c}: only {seen} visible tile samples");
    }
}
