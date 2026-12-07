//! `phys_lens`: thin-lens and mirror image distance and magnification (exact values), the principal rays drawn by the
//! tool really meeting at the image, the sweep, the readouts and the error paths.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::lens::{is_real, lens_image, mirror_image};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": -50, "x_max": 50, "y_min": -30, "y_max": 30, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_lens", args).unwrap_or_else(|e| panic!("phys_lens failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn obj<'a>(s: &'a Session, id: &str) -> Option<&'a Value> {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id)
}
fn pt(v: &Value) -> [f64; 2] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]
}
/// Intersection of the lines through (a, b) and (c, d).
fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> [f64; 2] {
    let (r, t) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let den = r[0] * t[1] - r[1] * t[0];
    assert!(den.abs() > 1e-9, "the two rays are parallel");
    let k = ((c[0] - a[0]) * t[1] - (c[1] - a[1]) * t[0]) / den;
    [a[0] + k * r[0], a[1] + k * r[1]]
}
fn eval(e: &Value, tracker: &str, u: f64) -> f64 {
    let src = e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string());
    Expr::parse(&src).unwrap().eval(&[(tracker, u)]).unwrap()
}

#[test]
fn pure_lens_and_mirror_known_values() {
    // converging lens, object outside f: real, inverted, half size
    assert_eq!(lens_image(-30.0, 10.0), (15.0, -0.5));
    // object inside f: virtual, upright, magnified
    assert_eq!(lens_image(-5.0, 10.0), (-10.0, 2.0));
    // diverging lens: always virtual, upright, reduced
    assert_eq!(lens_image(-30.0, -10.0), (-7.5, 0.25));
    // concave mirror (f > 0 = concave): real image in front (v < 0), inverted
    assert_eq!(mirror_image(-30.0, 10.0), (-15.0, -0.5));
    // concave, inside f: virtual image behind the mirror (v > 0), upright, magnified
    assert_eq!(mirror_image(-5.0, 10.0), (10.0, 2.0));
    // convex mirror (f < 0): virtual, behind, upright, reduced
    assert_eq!(mirror_image(-30.0, -10.0), (7.5, 0.25));
    // at the focal point the image is at infinity
    assert!(lens_image(-10.0, 10.0).0.is_infinite() && mirror_image(-10.0, 10.0).0.is_infinite());
    assert!(is_real(false, 15.0) && !is_real(false, -10.0) && is_real(true, -15.0) && !is_real(true, 7.5));
}

#[test]
fn tool_reports_the_image_and_draws_the_object_and_image_arrows() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "lens", "f": 10, "u": -30, "object_height": 4, "start": 0}));
    assert_eq!(o.data["v"], 15.0);
    assert_eq!(o.data["m"], -0.5);
    assert_eq!(o.data["real"], true);
    assert_eq!(o.data["inverted"], true);
    assert_eq!(pt(&o.data["image"]), [15.0, -2.0]);
    // drawn arrows follow the tracker
    let img = obj(&s, "lens_image").unwrap();
    let tip = [eval(&img["to"][0], "lens_u", -30.0), eval(&img["to"][1], "lens_u", -30.0)];
    assert!((tip[0] - 15.0).abs() < 1e-9 && (tip[1] + 2.0).abs() < 1e-9, "{tip:?}");
    let ob = obj(&s, "lens_object").unwrap();
    assert!((eval(&ob["from"][0], "lens_u", -30.0) + 30.0).abs() < 1e-9 && (eval(&ob["to"][1], "lens_u", -30.0) - 4.0).abs() < 1e-9);
    // inside f
    let mut s = session();
    let o = run(&mut s, json!({"f": 10, "u": -5, "object_height": 2, "start": 0}));
    assert_eq!((o.data["v"].as_f64().unwrap(), o.data["m"].as_f64().unwrap()), (-10.0, 2.0));
    assert_eq!((o.data["real"].clone(), o.data["inverted"].clone()), (json!(false), json!(false)));
    assert!(obj(&s, "lens_image").unwrap().get("dash").is_some(), "a virtual image is dashed");
    valid(&s);
    // mirror
    let mut s = session();
    let o = run(&mut s, json!({"kind": "mirror", "f": 10, "u": -30, "object_height": 4, "start": 0}));
    assert_eq!((o.data["v"].as_f64().unwrap(), o.data["m"].as_f64().unwrap()), (-15.0, -0.5));
    assert_eq!(o.data["real"], true);
    valid(&s);
}

#[test]
fn the_traced_principal_rays_meet_at_the_image() {
    // (kind, f, u, h, at): converging real, converging virtual, diverging, concave real, concave virtual, convex
    let cases = [
        ("lens", 10.0, -30.0, 4.0, [0.0, 0.0]),
        ("lens", 10.0, -5.0, 2.0, [0.0, 0.0]),
        ("lens", -10.0, -30.0, 4.0, [0.0, 0.0]),
        ("lens", 8.0, -12.0, 3.0, [5.0, 1.0]),
        ("mirror", 10.0, -30.0, 4.0, [0.0, 0.0]),
        ("mirror", 10.0, -5.0, 2.0, [0.0, 0.0]),
        ("mirror", -10.0, -30.0, 4.0, [0.0, 0.0]),
        ("mirror", 12.0, -20.0, 3.0, [10.0, -2.0]),
    ];
    for (kind, f, u, h, at) in cases {
        let mut s = session();
        let o = run(&mut s, json!({"kind": kind, "f": f, "u": u, "object_height": h, "at": at, "start": 0}));
        let (v, m) = if kind == "lens" { lens_image(u, f) } else { mirror_image(u, f) };
        let want = [at[0] + v, at[1] + m * h];
        // the outgoing legs, as the tool computed their end points (not through lens_image)
        let rays = o.data["rays"].as_array().unwrap();
        assert_eq!(rays.len(), 3);
        let out: Vec<([f64; 2], [f64; 2])> = rays.iter().map(|r| (pt(&r["outgoing"]["from"]), pt(&r["outgoing"]["to"]))).collect();
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            let x = cross(out[i].0, out[i].1, out[j].0, out[j].1);
            assert!((x[0] - want[0]).abs() < 1e-6 && (x[1] - want[1]).abs() < 1e-6, "{kind} f {f} u {u}: rays {i},{j} meet at {x:?}, image at {want:?}");
        }
        assert!((pt(&o.data["image"])[0] - want[0]).abs() < 1e-6 && (pt(&o.data["image"])[1] - want[1]).abs() < 1e-6);
        // the rays all start at the object's tip and the incoming ones hit the element's plane
        for r in rays {
            assert_eq!(pt(&r["incoming"]["from"]), [at[0] + u, at[1] + h]);
            assert!((pt(&r["incoming"]["to"])[0] - at[0]).abs() < 1e-9);
        }
        // and the drawn segment objects carry the same end points
        let drawn = obj(&s, "lens_ray1b").unwrap();
        let to = [eval(&drawn["to"][0], "lens_u", u), eval(&drawn["to"][1], "lens_u", u)];
        assert!((to[0] - out[0].1[0]).abs() < 1e-5 && (to[1] - out[0].1[1]).abs() < 1e-5, "{to:?} vs {:?}", out[0].1);
        // a virtual image is reached by dashed construction lines, a real one by the rays themselves
        let virt = o.data["virtual"] == true;
        assert_eq!(obj(&s, "lens_ray1v").is_some(), virt, "{kind} f {f} u {u}");
        valid(&s);
    }
}

#[test]
fn sweep_moves_the_image_with_the_object() {
    let mut s = session();
    let o = run(&mut s, json!({"f": 10, "sweep": [-40, -20], "object_height": 3, "duration": 6, "start": 0}));
    // one tracker, tweened from u1 to u2
    let tw = s.scene()["timeline"].as_array().unwrap().iter().find(|a| a["action"] == "tween" && a["tracker"] == "lens_u").cloned().expect("a tween of the object distance");
    assert_eq!((tw["from"].as_f64().unwrap(), tw["to"].as_f64().unwrap()), (-40.0, -20.0));
    assert!(tw["start"].as_f64().unwrap() + tw["duration"].as_f64().unwrap() <= o.data["end"].as_f64().unwrap() + 1e-6);
    // the drawn image tip equals the thin-lens image at every u on the way
    let img = obj(&s, "lens_image").unwrap().clone();
    for u in [-40.0, -33.0, -27.5, -22.0, -20.0] {
        let (v, m) = lens_image(u, 10.0);
        let tip = [eval(&img["to"][0], "lens_u", u), eval(&img["to"][1], "lens_u", u)];
        assert!((tip[0] - v).abs() < 1e-9 && (tip[1] - m * 3.0).abs() < 1e-9, "u {u}: {tip:?}");
    }
    // image moves away from the lens as the object comes closer
    assert!((o.data["v"].as_f64().unwrap() - lens_image(-40.0, 10.0).0).abs() < 1e-6 && (o.data["v_end"].as_f64().unwrap() - 20.0).abs() < 1e-6);
    valid(&s);
    // crossing the focal point is refused; so is a sweep that leaves the world
    let mut s = session();
    assert!(call(&mut s, "phys_lens", json!({"f": 10, "sweep": [-30, -5], "start": 0})).is_err());
    assert!(call(&mut s, "phys_lens", json!({"f": 10, "sweep": [-40, -10.5], "start": 0})).is_err(), "the image runs off the world");
}

#[test]
fn readouts_show_u_v_f_m_with_cm_and_lint_is_clean() {
    let mut s = session();
    run(&mut s, json!({"f": 10, "u": -30, "object_height": 4, "start": 0}));
    let tx = |id: &str| obj(&s, id).unwrap()["text"].as_str().unwrap().to_string();
    assert!(tx("lens_readout_u").starts_with("u = {lens_u:.1f} cm"));
    assert!(tx("lens_readout_v").contains("cm") && tx("lens_readout_f") == "f = 10 cm");
    assert!(tx("lens_readout_m").contains("real") && tx("lens_readout_m").contains("inverted"));
    // rendered at t = 0 the readouts read the numbers
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let items: Vec<Value> = prayog_core::frame(&sc, 0.0).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
    let text_of = |id: &str| items.iter().find(|i| i["id"] == id).map(|i| i.to_string()).unwrap_or_default();
    assert!(text_of("lens_readout_u").contains("u = -30.0 cm"), "{}", text_of("lens_readout_u"));
    assert!(text_of("lens_readout_v").contains("v = 15.0 cm"), "{}", text_of("lens_readout_v"));
    assert!(text_of("lens_readout_m").contains("m = -0.50"), "{}", text_of("lens_readout_m"));
    let o = call(&mut s, "lint_scene", json!({})).unwrap();
    let iss = o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(!iss.iter().any(|i| i["code"] == "missing_units"), "{iss:#?}");
    // the world's own axis labels now read cm
    assert_eq!(obj(&s, "world_xlab").unwrap()["text"], "x (cm)");
}

#[test]
fn bad_input_errors() {
    let mut s = session();
    for args in [
        json!({"kind": "prism"}),
        json!({"f": 0}),
        json!({"u": 5}),
        json!({"u": 0}),
        json!({"f": 10, "u": -10}),
        json!({"u": -30, "sweep": [-40, -20]}),
        json!({"sweep": [-30, -30]}),
        json!({"size": 2}),
        json!({"duration": 0}),
        json!({"object_height": -1}),
        json!({"f": 10, "u": -200}),
    ] {
        assert!(call(&mut s, "phys_lens", args.clone()).is_err(), "{args}");
    }
    assert!(call(&mut s, "phys_lens", json!({"world": "nope"})).is_err());
    assert!(obj(&s, "lens_axis").is_none(), "nothing half-built is left behind");
}

#[test]
fn fade_out_reports_times() {
    let mut s = session();
    let o = run(&mut s, json!({"fade_out": true, "start": 0}));
    assert!(o.data["fade_out_at"].is_number() && o.data["end"].is_number());
    valid(&s);
}

// ---- the picture itself: layout of the final frame (hero defects: title on a y tick, tick labels on a ray, image arrow)
type Bx = [f64; 4]; // x0, y0, x1, y1 in scene px
fn final_items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    prayog_core::frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn text_box(i: &Value) -> Bx {
    let (x, y, sz) = (i["pos"][0].as_f64().unwrap(), i["pos"][1].as_f64().unwrap(), i["size"].as_f64().unwrap());
    let w = prayog_core::text::text_width(i["text"].as_str().unwrap(), sz as f32) as f64;
    let (x0, x1) = match i["align"].as_str().unwrap() {
        "left" => (x, x + w),
        "right" => (x - w, x),
        _ => (x - w / 2.0, x + w / 2.0),
    };
    [x0, y - 0.9 * sz, x1, y + 0.2 * sz]
}
fn overlap(a: Bx, b: Bx) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
fn seg_hits(p: [f64; 2], q: [f64; 2], b: Bx) -> bool {
    (0..=200).any(|k| {
        let t = k as f64 / 200.0;
        let (x, y) = (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t);
        x > b[0] && x < b[2] && y > b[1] && y < b[3]
    })
}
fn hero_session(kind: &str, f: f64) -> (Session, Outcome) {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": -40, "x_max": 40, "y_min": -22.5, "y_max": 22.5, "ground": false, "start": 0})).unwrap();
    // the showcase scene uses the default object height; a diverging lens / convex mirror needs a smaller one to fit
    let mut args = json!({"id": "lens", "kind": kind, "f": f, "u": -30, "start": 0});
    if f < 0.0 {
        args["object_height"] = json!(2.5);
    }
    let o = run(&mut s, args);
    (s, o)
}

#[test]
fn hero_image_arrow_is_drawn_at_v_with_height_m_times_h() {
    let (s, o) = hero_session("lens", 10.0);
    let (h, m, v) = (o.data["object_height"].as_f64().unwrap(), o.data["m"].as_f64().unwrap(), o.data["v"].as_f64().unwrap());
    assert_eq!((v, m), (15.0, -0.5));
    let img = obj(&s, "lens_image").expect("image arrow object");
    let at = |k: &str, i: usize| eval(&img[k][i], "lens_u", -30.0);
    assert!((at("from", 0) - v).abs() < 1e-9 && at("from", 1).abs() < 1e-9);
    assert!((at("to", 0) - v).abs() < 1e-9 && (at("to", 1) - m * h).abs() < 1e-9, "tip ({}, {}) want ({v}, {})", at("to", 0), at("to", 1), m * h);
    // and it is really on screen in the final frame: a path with this id that spans m*h in height
    let items = final_items(&s, o.data["end"].as_f64().unwrap() + 1.0);
    let paths: Vec<&Value> = items.iter().filter(|i| i["id"].as_str().is_some_and(|d| d.starts_with("lens_image") && !d.ends_with("_lbl"))).collect();
    assert!(!paths.is_empty(), "no drawn image arrow in the last frame");
    assert!(paths.iter().all(|p| p["opacity"].as_f64().unwrap_or(1.0) > 0.99));
}

#[test]
fn hero_title_and_axis_labels_do_not_collide() {
    for (kind, f) in [("lens", 10.0), ("lens", -10.0), ("mirror", 10.0), ("mirror", -10.0)] {
        let (s, o) = hero_session(kind, f);
        let items = final_items(&s, o.data["end"].as_f64().unwrap() + 1.0);
        let texts: Vec<&Value> = items.iter().filter(|i| i["type"] == "text").collect();
        let title = texts.iter().find(|t| t["id"] == "lens_name").expect("title");
        let tb = text_box(title);
        for t in &texts {
            if t["id"] == "lens_name" {
                continue;
            }
            assert!(!overlap(tb, text_box(t)), "{kind} f {f}: title overlaps text {:?} {:?}", t["text"], t["id"]);
        }
        // tick labels (numbers) must stay clear of every ray
        let nums: Vec<Bx> = texts.iter().filter(|t| t["text"].as_str().unwrap().trim_start_matches('-').chars().all(|c| c.is_ascii_digit())).map(|t| text_box(t)).collect();
        assert!(nums.len() >= 6, "{kind}: tick labels found: {}", nums.len());
        for p in items.iter().filter(|i| i["type"] == "path" && i["id"].as_str().is_some_and(|d| d.starts_with("lens_ray"))) {
            let pts: Vec<[f64; 2]> = p["points"].as_array().unwrap().iter().map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]).collect();
            for w in pts.windows(2) {
                for b in &nums {
                    assert!(!seg_hits(w[0], w[1], *b), "{kind} f {f}: ray {} runs through a tick label {b:?}", p["id"]);
                }
            }
        }
    }
}

#[test]
fn hero_image_label_is_clear_of_other_labels_and_rays() {
    for (kind, f) in [("lens", 10.0), ("lens", -10.0), ("mirror", 10.0), ("mirror", -10.0)] {
        let (s, o) = hero_session(kind, f);
        let items = final_items(&s, o.data["end"].as_f64().unwrap() + 1.0);
        let texts: Vec<&Value> = items.iter().filter(|i| i["type"] == "text").collect();
        let lbl = texts.iter().find(|t| t["id"] == "lens_image_lbl").expect("image label");
        let lb = text_box(lbl);
        for t in &texts {
            if t["id"] == "lens_image_lbl" {
                continue;
            }
            assert!(!overlap(lb, text_box(t)), "{kind} f {f}: the image label {lb:?} overlaps text {:?} ({:?})", t["text"], t["id"]);
        }
        for p in items.iter().filter(|i| i["type"] == "path" && i["id"].as_str().is_some_and(|d| d.starts_with("lens_ray") || d == "lens_image")) {
            let pts: Vec<[f64; 2]> = p["points"].as_array().unwrap().iter().map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]).collect();
            for w in pts.windows(2) {
                assert!(!seg_hits(w[0], w[1], lb), "{kind} f {f}: {} runs through the image label {lb:?}", p["id"]);
            }
        }
    }
}
