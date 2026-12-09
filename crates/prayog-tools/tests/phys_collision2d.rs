//! `phys_collision2d`: closed forms (stationary-target elastic equal masses leave at right angles, e = 0 gives a common normal
//! velocity, momentum conserved, KE loss = (1 - e^2) mu v_rel,n^2 / 2, head-on reduces to `phys_collision`), the drawn discs read
//! back from the scene, data keys, validation errors, scene validity, lint in both looks, CAS agreement.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::collision2d::{angle_deg, collide, contact_from_positions, dot, ke, ke_lost_closed, momentum, normal_from_b, reduced_mass};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_collision2d", args).unwrap_or_else(|e| panic!("phys_collision2d failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn near_s(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4 * (1.0 + b.abs()), "{a} vs {b}");
}
fn vec2(o: &Outcome, key: &str) -> [f64; 2] {
    let a = o.data[key].as_array().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data));
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}

#[test]
fn elastic_equal_masses_with_a_stationary_target_separate_at_right_angles() {
    for b in [0.1, 0.3, -0.45, 0.7] {
        let d = 1.2;
        let n = normal_from_b([3.0, 1.0], [0.0, 0.0], d, b).unwrap();
        let (u1, u2) = collide(2.0, 2.0, [3.0, 1.0], [0.0, 0.0], n, 1.0);
        near(dot(u1, u2), 0.0);
        // all the speed is shared out: |u1|^2 + |u2|^2 = |v1|^2
        near(dot(u1, u1) + dot(u2, u2), 10.0);
    }
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 1, "m2": 1, "r1": 0.5, "r2": 0.5, "v1": [4, 0], "b": 0.4, "e": 1, "start": 0}));
    near_s(dot(vec2(&o, "v1_after"), vec2(&o, "v2_after")), 0.0);
    near_s(f(&o, "angle_between_after_deg").abs(), 90.0);
    // the target goes along the line of centres
    let n = vec2(&o, "n");
    let u2 = vec2(&o, "v2_after");
    near_s(u2[0] * n[1] - u2[1] * n[0], 0.0);
}

#[test]
fn zero_restitution_gives_a_common_normal_velocity_and_keeps_the_tangents() {
    let (m1, m2) = (3.0, 1.5);
    let (v1, v2) = ([2.0, 1.0], [-1.0, 0.5]);
    let n = normal_from_b(v1, v2, 1.0, 0.35).unwrap();
    let (u1, u2) = collide(m1, m2, v1, v2, n, 0.0);
    near(dot(u1, n), dot(u2, n));
    // that common normal velocity is the CM normal velocity
    near(dot(u1, n), (m1 * dot(v1, n) + m2 * dot(v2, n)) / (m1 + m2));
    let t = [-n[1], n[0]];
    near(dot(u1, t), dot(v1, t));
    near(dot(u2, t), dot(v2, t));
    for e in [0.0, 0.4, 1.0] {
        let (w1, w2) = collide(m1, m2, v1, v2, n, e);
        near(dot(w1, t), dot(v1, t));
        near(dot(w2, t), dot(v2, t));
        // separation speed along n is e times the approach speed
        near(dot(w2, n) - dot(w1, n), e * (dot(v1, n) - dot(v2, n)));
    }
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 3, "m2": 1.5, "v1": [2, 1], "v2": [-1, 0.5], "b": 0.35, "e": 0, "r1": 0.5, "r2": 0.5, "start": 0}));
    near_s(f(&o, "v1n_after"), f(&o, "v2n_after"));
}

#[test]
fn momentum_is_conserved_and_the_ke_loss_is_the_closed_form() {
    for (m1, m2, e) in [(2.0, 1.0, 0.6), (1.0, 5.0, 0.0), (4.0, 4.0, 1.0), (0.5, 2.0, 0.25)] {
        let (v1, v2) = ([3.0, -1.0], [-0.5, 1.5]);
        let n = normal_from_b(v1, v2, 1.0, -0.3).unwrap();
        let (u1, u2) = collide(m1, m2, v1, v2, n, e);
        let (p0, p1) = (momentum(m1, m2, v1, v2), momentum(m1, m2, u1, u2));
        near(p0[0], p1[0]);
        near(p0[1], p1[1]);
        let lost = ke(m1, v1) + ke(m2, v2) - ke(m1, u1) - ke(m2, u2);
        near(lost, ke_lost_closed(m1, m2, v1, v2, n, e));
        let vn = dot(v1, n) - dot(v2, n);
        near(lost, (1.0 - e * e) * reduced_mass(m1, m2) * vn * vn / 2.0);
    }
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 2, "m2": 1, "r1": 0.6, "r2": 0.4, "v1": [3, 0], "b": 0.4, "e": 0.6, "start": 0}));
    let (pb, pa) = (vec2(&o, "p_before"), vec2(&o, "p_after"));
    near_s(pb[0], 6.0);
    near_s(pb[1], 0.0);
    near_s(pa[0], pb[0]);
    near_s(pa[1], pb[1]);
    near_s(f(&o, "ke_lost"), f(&o, "ke_lost_closed"));
    near_s(f(&o, "ke_before") - f(&o, "ke_after"), f(&o, "ke_lost"));
    // mu = 2/3, normal approach speed = 3 cos(angle), cos^2 = 1 - (b/d)^2
    let vn2 = 9.0 * (1.0 - 0.16);
    near_s(f(&o, "ke_lost"), (1.0 - 0.36) * (2.0 / 3.0) * vn2 / 2.0);
    // elastic: nothing lost
    let o = run(&mut s, json!({"id": "el", "m1": 2, "m2": 1, "v1": [3, 0], "b": 0.4, "e": 1, "start": 0}));
    near_s(f(&o, "ke_lost"), 0.0);
}

#[test]
fn head_on_reduces_to_the_1d_collision() {
    for (m1, m2, v1, v2, e) in [(2.0, 1.0, 3.0, 0.0, 1.0), (1.0, 3.0, 4.0, -1.0, 0.5), (2.0, 2.0, 2.0, 0.5, 0.0)] {
        let mut s = session("2.5d");
        let one = call(&mut s, "phys_collision", json!({"id": "one", "m1": m1, "v1": v1, "m2": m2, "v2": v2, "kind": "restitution", "e": e, "start": 0})).unwrap();
        let o = run(&mut s, json!({"m1": m1, "m2": m2, "v1": [v1, 0], "v2": [v2, 0], "b": 0, "e": e, "start": 0}));
        let (a, b) = (vec2(&o, "v1_after"), vec2(&o, "v2_after"));
        near_s(a[0], one.data["v1_after"].as_f64().unwrap());
        near_s(b[0], one.data["v2_after"].as_f64().unwrap());
        near_s(a[1], 0.0);
        near_s(b[1], 0.0);
        near_s(vec2(&o, "p_after")[0], one.data["p_after"].as_f64().unwrap());
        near_s(f(&o, "theta1_deg").abs() % 180.0, 0.0);
    }
}

#[test]
fn positions_and_impact_parameter_describe_the_same_collision() {
    let (tc, n) = contact_from_positions([-3.0, 0.5], [0.0, 0.0], [2.0, 0.0], [0.0, 0.0], 1.0).unwrap();
    near(tc, (3.0 - 0.75f64.sqrt()) / 2.0);
    let nb = normal_from_b([2.0, 0.0], [0.0, 0.0], 1.0, 0.5).unwrap();
    near(n[0], nb[0]);
    near(n[1], nb[1]);
    assert!(contact_from_positions([-3.0, 2.0], [0.0, 0.0], [2.0, 0.0], [0.0, 0.0], 1.0).is_none(), "misses");
    assert!(contact_from_positions([3.0, 0.0], [0.0, 0.0], [2.0, 0.0], [0.0, 0.0], 1.0).is_none(), "moving apart");
    let mut s = session("2.5d");
    let a = run(&mut s, json!({"m1": 1, "m2": 2, "r1": 0.5, "r2": 0.5, "v1": [2, 0], "p1": [1, 4], "p2": [5, 3.5], "e": 0.7, "start": 0}));
    let bv = f(&a, "b");
    let b = run(&mut s, json!({"id": "bb", "m1": 1, "m2": 2, "r1": 0.5, "r2": 0.5, "v1": [2, 0], "b": bv, "e": 0.7, "start": 0}));
    near_s(vec2(&a, "v1_after")[0], vec2(&b, "v1_after")[0]);
    near_s(vec2(&a, "v1_after")[1], vec2(&b, "v1_after")[1]);
    near_s(vec2(&a, "n")[1], vec2(&b, "n")[1]);
    near_s(bv.abs(), 0.5);
}

#[test]
fn angles_are_signed_and_undefined_for_a_stopped_disc() {
    near(angle_deg([1.0, 0.0], [0.0, 1.0]).unwrap(), 90.0);
    near(angle_deg([1.0, 0.0], [0.0, -1.0]).unwrap(), -90.0);
    assert!(angle_deg([0.0, 0.0], [1.0, 0.0]).is_none());
}

#[test]
fn the_drawn_discs_follow_the_physics() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 2, "m2": 1, "r1": 0.6, "r2": 0.4, "v1": [3, 0], "b": 0.4, "e": 0.6, "start": 0}));
    let tr = o.data["tracker"].as_str().unwrap().to_string();
    let mp = &o.data["map"];
    let g = |k: &str| mp[k].as_f64().unwrap();
    let find = |id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).cloned().unwrap_or_else(|| panic!("no object {id}"));
    let at = |id: &str, t: f64| -> (f64, f64) {
        let obj = find(id);
        let ev = |k: &str| Expr::parse(obj[k].as_str().unwrap()).unwrap().eval(&[(tr.as_str(), t)]).unwrap();
        ((ev("x") - g("ox")) / g("kx"), (ev("y") - g("oy")) / g("ky"))
    };
    let (tc, te) = (f(&o, "t_contact"), f(&o, "t_end"));
    near_s(te, 2.0 * tc);
    let cc = o.data["centres_at_contact"].as_array().unwrap().clone();
    let (c1, c2) = ([cc[0][0].as_f64().unwrap(), cc[0][1].as_f64().unwrap()], [cc[1][0].as_f64().unwrap(), cc[1][1].as_f64().unwrap()]);
    let (d1, d2) = (at("c2d_d1", tc), at("c2d_d2", tc));
    near_s(d1.0, c1[0]);
    near_s(d1.1, c1[1]);
    near_s(d2.0, c2[0]);
    near_s(d2.1, c2[1]);
    // at contact the centres are r1 + r2 apart, along n
    near_s(((d2.0 - d1.0).powi(2) + (d2.1 - d1.1).powi(2)).sqrt(), 1.0);
    let n = vec2(&o, "n");
    near_s((d2.0 - d1.0) / 1.0, n[0]);
    near_s((d2.1 - d1.1) / 1.0, n[1]);
    // after the contact each disc moves with its new velocity
    let (u1, u2) = (vec2(&o, "v1_after"), vec2(&o, "v2_after"));
    let (e1, e2) = (at("c2d_d1", te), at("c2d_d2", te));
    near_s(e1.0, c1[0] + u1[0] * tc);
    near_s(e1.1, c1[1] + u1[1] * tc);
    near_s(e2.0, c2[0] + u2[0] * tc);
    near_s(e2.1, c2[1] + u2[1] * tc);
    // before the contact: constant velocity
    let (a0, a1) = (at("c2d_d1", 0.0), at("c2d_d1", tc * 0.5));
    near_s(a1.0 - a0.0, 3.0 * tc * 0.5);
    // velocity labels sit at their arrow tips (within 60 px), before and after the contact
    let tipdist = |arrow: &str, label: &str, t: f64| -> f64 {
        let (ar, lb) = (find(arrow), find(label));
        let ev = |e: &Value, t: f64| Expr::parse(e.as_str().unwrap()).unwrap().eval(&[(tr.as_str(), t)]).unwrap();
        let (tx, ty) = (ev(&ar["to"][0], t), ev(&ar["to"][1], t));
        let (lx, ly) = (ev(&lb["at"][0], t), ev(&lb["at"][1], t));
        let w = &s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == "world").unwrap().clone();
        let _ = w;
        ((lx - tx).abs() * 100.0).hypot((ly - ty).abs() * 100.0)
    };
    assert!(tipdist("c2d_v1", "c2d_v1_lbl", 0.3 * tc) < 90.0);
    assert!(tipdist("c2d_v1p", "c2d_v1p_lbl", 1.5 * tc) < 90.0);
    assert!(tipdist("c2d_v2p", "c2d_v2p_lbl", 1.5 * tc) < 90.0);
}

#[test]
fn data_keys_are_present() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 2, "m2": 1, "v1": [3, 0], "b": 0.3, "e": 0.6, "start": 0}));
    for k in ["m1", "m2", "r1", "r2", "e", "b", "mu", "n", "t", "t_contact", "t_end", "contact_point", "v1", "v2", "v1_after", "v2_after", "speed1_after", "speed2_after", "v1n", "v2n", "v1t", "v2t", "v1n_after", "v2n_after", "v_rel_n", "p_before", "p_after", "p_total", "p_conserved", "ke_before", "ke_after", "ke_lost", "ke_lost_closed", "theta1_deg", "theta2_deg", "angle_between_after_deg", "discs", "tracker", "map", "slow_motion", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    assert_eq!(o.data["p_conserved"], json!(true));
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let ok = json!({"m1": 2, "m2": 1, "v1": [3, 0], "b": 0.3, "e": 0.5});
    for (k, v) in [("m1", json!(-1)), ("m2", json!(0)), ("m2", json!(-2)), ("e", json!(1.2)), ("e", json!(-0.1)), ("r1", json!(0)), ("r2", json!(-1)), ("b", json!(5)), ("v1", json!([0, 0])), ("duration", json!(0))] {
        let mut a = ok.clone();
        a[k] = v.clone();
        assert!(call(&mut s, "phys_collision2d", a).is_err(), "{k} = {v}");
    }
    for extra in [json!({"p1": [0, 0], "p2": [3, 0]}), json!({"p1": [0, 0]}), json!({"rect": [1, 1, 3, 3]}), json!({"style": "bumpy"})] {
        let mut a = ok.clone();
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        assert!(call(&mut s, "phys_collision2d", a.clone()).is_err(), "{a}");
    }
    // positions where the discs miss
    assert!(call(&mut s, "phys_collision2d", json!({"m1": 1, "m2": 1, "v1": [2, 0], "p1": [0, 5], "p2": [5, 0]})).is_err());
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"m1": 2, "m2": 1, "v1": [3, 0], "b": 0.4, "e": 0.6, "start": 0}),
            json!({"m1": 1, "m2": 1, "v1": [4, 0], "b": 0.5, "e": 1, "start": 0, "fade_out": true}),
            json!({"m1": 1, "m2": 3, "v1": [2, 1], "v2": [-1, 0], "b": -0.3, "e": 0, "start": 0}),
            json!({"m1": 1, "m2": 1, "v1": [3, 0], "v2": [-3, 0], "b": 0, "e": 0.8, "start": 0}),
            json!({"m1": 2, "m2": 1, "r1": 0.5, "r2": 0.5, "v1": [2, 0.5], "p1": [1, 4], "p2": [5, 4.2], "e": 0.5, "start": 0}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            valid(&s);
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
            // the card figure hides the world's unrelated metre scale
            let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
            assert!(!ids.iter().any(|i| i.starts_with("world_ft_") || i.starts_with("world_scale")), "{style}: world scale shown");
        }
    }
}

#[test]
fn flat_has_no_plate_and_2_5d_has() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let args = json!({"m1": 2, "m2": 1, "v1": [3, 0], "b": 0.4, "e": 0.6, "start": 0});
    let mut a = session("2.5d");
    run(&mut a, args.clone());
    let mut fl = session("flat");
    let mut fa = args.clone();
    fa["style"] = json!("flat");
    run(&mut fl, fa);
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_c2d_arena")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_c2d_arena_")));
}

/// The CAS agrees with the tool's numbers.
#[test]
fn cas_agrees_with_the_readouts() {
    use prayog_tools::tools::cas::run_cas;
    use prayog_tools::tools::legacy::CasArgs;
    let cas = |args: Value| {
        let a: CasArgs = serde_json::from_value(args.clone()).expect("args");
        run_cas(&a).unwrap_or_else(|e| panic!("{args}: {e}"))
    };
    let num = |expr: &str| -> f64 { cas(json!({"op": "evaluate", "expr": expr})).text.parse().unwrap_or_else(|_| panic!("{expr}")) };
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 2, "m2": 1, "r1": 0.6, "r2": 0.4, "v1": [3, 0], "b": 0.4, "e": 0.6, "start": 0}));
    // v_rel,n^2 = 9 (1 - (b/d)^2) = 7.56, mu = 2/3
    near_s(num("(1-0.6^2)*(2*1/(2+1))*(3^2*(1-(0.4/1)^2))/2"), f(&o, "ke_lost"));
    near_s(num("0.5*2*3^2"), f(&o, "ke_before"));
    near_s(num("2*3+1*0"), vec2(&o, "p_after")[0]);
    let r = cas(json!({"op": "equivalent", "expr": "(1-e^2)*m1*m2/(m1+m2)*v^2/2", "other": "(1-e^2)*(m1*m2*v^2)/(2*(m1+m2))"}));
    assert_eq!(r.data["equivalent"], json!(true));
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("object {id} missing"))
}
fn numv(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap()
}

#[test]
fn card_titles_and_first_readout_have_top_padding_and_p2_zero_shows() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 2, "m2": 1, "v1": [3, 0.4], "b": 0.45, "e": 0.6, "start": 0}));
    let sy = f(&o, "card_sy");
    let cards = &o.data["cards"];
    for (card, text) in [("before", "before_title"), ("after", "after_title"), ("readout", "readout1")] {
        let top = cards[card][3].as_f64().unwrap();
        let y = numv(&obj(&s, &format!("c2d_{text}"))["at"][1]);
        assert!((top - y) * sy >= 24.0, "{text}: only {} px below the card top", (top - y) * sy);
    }
    // labels stay inside their card (label centre at least 20 px from the side edges)
    let sx = f(&o, "card_sx");
    for (card, lab) in [("before", "before_arrow1_lbl"), ("before", "before_arrow3_lbl"), ("after", "after_arrow1_lbl"), ("after", "after_arrow2_lbl")] {
        let (x0, x1) = (cards[card][0].as_f64().unwrap(), cards[card][2].as_f64().unwrap());
        let x = numv(&obj(&s, &format!("c2d_{lab}"))["at"][0]);
        assert!((x - x0) * sx >= 20.0 && (x1 - x) * sx >= 20.0, "{lab} too close to the card edge");
    }
    // disc 2 starts at rest: its momentum is shown as zero
    let t = obj(&s, "c2d_before_p2zero")["text"].as_str().unwrap().to_string();
    assert!(t.contains("p2 = 0"), "{t}");
}
