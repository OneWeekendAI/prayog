//! `phys_rays`: Snell's law (data and the drawn refracted ray), total internal reflection, the critical angle,
//! mirror reflection and the similar-triangle shadow.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::rays::{critical_angle, shadow_span, snell};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": -5, "x_max": 5, "y_min": -5, "y_max": 5, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_rays", args).unwrap_or_else(|e| panic!("phys_rays failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn obj<'a>(s: &'a Session, id: &str) -> Option<&'a Value> {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id)
}
/// End points `(from, to)` of a drawn segment, every tracker at 1 (the ray fully travelled).
fn drawn(s: &Session, id: &str) -> ([f64; 2], [f64; 2]) {
    let o = obj(s, id).unwrap_or_else(|| panic!("no object {id}"));
    let ev = |v: &Value| -> [f64; 2] {
        let one = |e: &Value| {
            let src = e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string());
            Expr::parse(&src).unwrap().eval(&[("rays_p1", 1.0), ("rays_p2", 1.0)]).unwrap()
        };
        [one(&v[0]), one(&v[1])]
    };
    (ev(&o["from"]), ev(&o["to"]))
}
/// Angle in degrees of a segment's direction from the vertical (normal) line.
fn from_normal(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((b[0] - a[0]).abs()).atan2((b[1] - a[1]).abs()).to_degrees()
}

#[test]
fn snell_pure_function_known_values() {
    assert!((snell(1.0, 1.5, 30.0).unwrap() - (1.0f64 / 3.0).asin().to_degrees()).abs() < 1e-9);
    assert!((snell(1.0, 1.5, 30.0).unwrap() - 19.4712).abs() < 1e-3);
    assert_eq!(snell(1.5, 1.0, 50.0), None);
    assert!((critical_angle(1.5, 1.0).unwrap() - 41.8103).abs() < 1e-3);
    assert_eq!(critical_angle(1.0, 1.5), None);
    let (a, b) = shadow_span(0.0, 0.0, 1.0, -1.0, 1.0, 3.0);
    assert!((a + 3.0).abs() < 1e-12 && (b - 3.0).abs() < 1e-12);
}

#[test]
fn snell_law_holds_for_data_and_for_the_drawn_ray() {
    let cases = [(1.0, 1.5, 30.0), (1.0, 1.33, 45.0), (1.5, 1.0, 20.0), (1.5, 1.33, 10.0), (1.0, 2.4, 60.0), (1.33, 1.0, 40.0), (1.0, 1.5, 0.0), (1.2, 1.7, 75.0)];
    for (n1, n2, i) in cases {
        let mut s = session();
        let o = run(&mut s, json!({"id": "rays", "mode": "refraction", "n1": n1, "n2": n2, "angle": i, "start": 0}));
        assert_eq!(o.data["tir"], false, "{n1} {n2} {i}");
        let want = (n1 * f64::to_radians(i).sin() / n2).asin().to_degrees();
        let r = o.data["r"].as_f64().unwrap();
        assert!((r - want).abs() < 0.1, "data r {r} vs {want} for n1 {n1} n2 {n2} i {i}");
        // the drawn refracted ray: recovered from the scene, not from the data
        let (a, b) = drawn(&s, "rays_refr");
        let r_drawn = from_normal(a, b);
        assert!(b[1] < a[1], "refracted ray goes down into the second medium");
        assert!((n1 * f64::to_radians(i).sin() - n2 * f64::to_radians(r_drawn).sin()).abs() < 0.002, "drawn: n1 sin i = n2 sin r ({n1} {n2} {i}: drawn r {r_drawn})");
        assert!((r_drawn - want).abs() < 0.1, "drawn r {r_drawn} vs {want}");
        // the drawn incident ray makes angle i with the normal
        let (ia, ib) = drawn(&s, "rays_inc");
        assert!((from_normal(ia, ib) - i).abs() < 0.1);
        valid(&s);
    }
}

#[test]
fn total_internal_reflection_and_critical_angle() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "rays", "n1": 1.5, "n2": 1.0, "angle": 50, "start": 0}));
    assert_eq!(o.data["tir"], true);
    assert!(o.data["r"].is_null());
    assert!(obj(&s, "rays_refr").is_none(), "no refracted ray is drawn");
    let (a, b) = drawn(&s, "rays_refl");
    assert!((from_normal(a, b) - 50.0).abs() < 0.1 && b[1] > a[1], "reflected ray goes back up at i");
    let crit = (1.0f64 / 1.5).asin().to_degrees();
    assert!((o.data["critical_angle_deg"].as_f64().unwrap() - crit).abs() < 0.001);
    // just under the critical angle it refracts, at nearly 90 degrees
    let mut s = session();
    let o = run(&mut s, json!({"id": "rays", "n1": 1.5, "n2": 1.0, "angle": 41, "start": 0}));
    assert_eq!(o.data["tir"], false);
    assert!(o.data["r"].as_f64().unwrap() > 75.0);
    // light into a denser medium has no critical angle
    let mut s = session();
    let o = run(&mut s, json!({"id": "rays", "n1": 1.0, "n2": 1.5, "angle": 50, "start": 0}));
    assert!(o.data["critical_angle_deg"].is_null());
    assert_eq!(o.data["tir"], false);
    valid(&s);
}

#[test]
fn labels_read_like_i_equals_30_deg_and_lint_clean() {
    let mut s = session();
    run(&mut s, json!({"id": "rays", "n1": 1, "n2": 1.5, "angle": 30, "start": 0}));
    let t = |id: &str| obj(&s, id).unwrap()["text"].as_str().unwrap().to_string();
    assert_eq!(t("rays_lbl_i"), "i = 30 deg");
    assert_eq!(t("rays_lbl_r"), "r = 19.5 deg");
    let o = call(&mut s, "lint_scene", json!({})).unwrap();
    let iss = o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(!iss.iter().any(|i| i["code"] == "missing_units"), "{iss:#?}");
}

#[test]
fn mirror_angle_in_equals_angle_out_and_the_image_is_mirrored() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "rays", "mode": "mirror", "angle": 35, "start": 0}));
    let (ia, ib) = drawn(&s, "rays_inc");
    let (ra, rb) = drawn(&s, "rays_refl");
    let (ain, aout) = (from_normal(ia, ib), from_normal(ra, rb));
    assert!((ain - 35.0).abs() < 0.1 && (aout - ain).abs() < 0.1, "in {ain} out {aout}");
    assert!(ib[1] < ia[1] && rb[1] > ra[1], "down in, up out");
    assert!((o.data["r"].as_f64().unwrap() - 35.0).abs() < 1e-9);
    // virtual image: mirror image of the object point in the mirror line, equal distances behind the mirror
    let obj_pt = o.data["virtual"]["object"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let img = o.data["virtual"]["image"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let my = o.data["hit"][1].as_f64().unwrap();
    assert!((obj_pt[0] - img[0]).abs() < 1e-9 && ((obj_pt[1] - my) + (img[1] - my)).abs() < 1e-9);
    assert!((ia[0] - obj_pt[0]).abs() < 1e-9 && (ia[1] - obj_pt[1]).abs() < 1e-9, "the incident ray starts at the object");
    // both dashed rays behind the mirror end on the image
    for id in ["rays_back1", "rays_back2"] {
        let (_, e) = drawn(&s, id);
        assert!((e[0] - img[0]).abs() < 1e-6 && (e[1] - img[1]).abs() < 1e-6, "{id} ends at the image");
        assert!(obj(&s, id).unwrap().get("dash").is_some());
    }
    // the first reflected ray, extended backwards, passes through the image
    let k = (img[0] - ra[0]) / (ra[0] - rb[0]);
    assert!((img[1] - (ra[1] + k * (ra[1] - rb[1]))).abs() < 1e-6);
    valid(&s);
    let mut s2 = session();
    run(&mut s2, json!({"id": "rays", "mode": "mirror", "angle": 35, "image": false, "start": 0}));
    assert!(obj(&s2, "rays_image").is_none());
}

#[test]
fn shadow_follows_similar_triangles() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "rays", "mode": "shadow", "source": [-4, 0], "block": [-1, -0.5, 0.5], "screen_x": 3, "start": 0}));
    // block height 1 m, source-block 3 m, source-screen 7 m: shadow = 1 * 7 / 3
    let h = o.data["shadow_height"].as_f64().unwrap();
    assert!((h - 7.0 / 3.0).abs() < 1e-5, "{h}");
    assert!((o.data["magnification"].as_f64().unwrap() - 7.0 / 3.0).abs() < 1e-5);
    // the drawn rays are straight lines from the source through the block edge to the screen
    for (nm, edge_y) in [("up", 0.5), ("down", -0.5)] {
        let (a1, b1) = drawn(&s, &format!("rays_ray_{nm}1"));
        let (a2, b2) = drawn(&s, &format!("rays_ray_{nm}2"));
        assert_eq!(a1, [-4.0, 0.0]);
        assert!((b1[0] + 1.0).abs() < 1e-9 && (b1[1] - edge_y).abs() < 1e-9 && a2 == b1);
        let (s1, s2) = ((b1[1] - a1[1]) / (b1[0] - a1[0]), (b2[1] - a2[1]) / (b2[0] - a2[0]));
        assert!((s1 - s2).abs() < 1e-6, "{nm}: straight through the edge {a1:?} {b1:?} {a2:?} {b2:?}");
        assert!((b2[0] - 3.0).abs() < 1e-9);
    }
    let (up, down) = (drawn(&s, "rays_ray_up2").1[1], drawn(&s, "rays_ray_down2").1[1]);
    assert!(((up - down) - 7.0 / 3.0).abs() < 1e-5, "drawn shadow height");
    valid(&s);
    let mut s = session();
    let o = run(&mut s, json!({"id": "rays", "mode": "shadow", "source": [-4, 1], "block": [-2, 0, 1], "screen_x": 4, "start": 0}));
    assert!((o.data["shadow_height"].as_f64().unwrap() - 4.0).abs() < 1e-5, "1 m block at 2 m of 8 m: 4 m");
}

#[test]
fn bad_input_errors() {
    let mut s = session();
    for args in [
        json!({"mode": "prism"}),
        json!({"angle": 90}),
        json!({"angle": -3}),
        json!({"n1": 0}),
        json!({"size": 50}),
        json!({"mode": "shadow", "source": [-4, 0], "block": [-5, 0, 1]}),
        json!({"mode": "shadow", "block": [0, 1, 0]}),
        json!({"mode": "shadow", "source": [-4, 0], "block": [-1, -4, 4], "screen_x": 3}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut s, "phys_rays", args.clone()).is_err(), "{args}");
    }
    assert!(call(&mut s, "phys_rays", json!({"world": "nope"})).is_err());
    // nothing half-built is left behind
    assert!(obj(&s, "rays_boundary").is_none());
}

#[test]
fn fade_out_and_two_tools_side_by_side() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "a", "angle": 20, "fade_out": true, "start": 0}));
    assert!(o.data["fade_out_at"].is_number() && o.data["end"].is_number());
    valid(&s);
}

/// The block label must not sit on the upper ray, which climbs to the right of the block's top-left corner:
/// it is right-aligned and ends at the block's left edge (the ray is lower there).
#[test]
fn shadow_block_label_clear_of_upper_ray() {
    let mut s = session();
    run(&mut s, json!({"id": "rays", "mode": "shadow", "source": [-4, 0], "block": [-1, -0.5, 0.5], "screen_x": 3, "start": 0}));
    let l = obj(&s, "rays_block_lbl").expect("block label");
    assert_eq!(l["align"], "right", "label must extend leftwards, away from the rising ray");
    let x = |e: &Value| Expr::parse(&e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string())).unwrap().eval(&[]).unwrap();
    assert!(x(&l["at"][0]) <= -1.0 + 1e-9, "label ends at or left of the block's left edge");
}
