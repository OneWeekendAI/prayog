//! `phys_gas`: PV = nRT at every sampled state, P V^gamma constant on adiabats, isothermal work against the
//! numeric integral of the sampled path, cycle work as the enclosed (shoelace) area, and a piston that really moves.
use prayog_core::{frame, Scene};
use prayog_tools::tools::physics_gas::*;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

const N: f64 = 1.3;
const G: f64 = 5.0 / 3.0;

fn all_kinds() -> Vec<Seg> {
    vec![
        Seg::new(Kind::Isothermal, N, G, 10.0, 300.0, 25.0),
        Seg::new(Kind::Isobaric, N, G, 10.0, 300.0, 18.0),
        Seg::new(Kind::Isochoric, N, G, 10.0, 300.0, 750.0),
        Seg::new(Kind::Adiabatic, N, G, 10.0, 300.0, 22.0),
        Seg::new(Kind::Adiabatic, N, 1.4, 4.0, 450.0, 9.0),
    ]
}

#[test]
fn ideal_gas_law_holds_at_every_sampled_state() {
    for sg in all_kinds() {
        for st in sg.sample(200) {
            let lhs = st.p * st.v;
            let rhs = N * R * st.t;
            assert!((lhs - rhs).abs() / rhs < 1e-9, "{:?}: PV {lhs} vs nRT {rhs}", sg.kind);
        }
    }
}

#[test]
fn adiabat_keeps_p_v_gamma_constant_and_matches_p2() {
    for (g, v1, t1, v2) in [(G, 10.0, 300.0, 25.0), (1.4, 4.0, 450.0, 9.0), (1.3, 8.0, 280.0, 5.0)] {
        let sg = Seg::new(Kind::Adiabatic, N, g, v1, t1, v2);
        let p0 = sg.at(0.0).p;
        let k0 = p0 * v1.powf(g);
        for st in sg.sample(200) {
            assert!((st.p * st.v.powf(g) - k0).abs() / k0 < 1e-6, "gamma {g}: {}", st.v);
        }
        assert!((sg.at(1.0).p - adiabatic_p2(p0, v1, v2, g)).abs() / sg.at(1.0).p < 1e-9);
        // the work from the closed form equals the loss of internal energy n Cv dT = n R (T1 - T2) / (gamma - 1)
        assert!((sg.work() - N * R * (t1 - sg.t2) / (g - 1.0)).abs() < 1e-6 * sg.work().abs().max(1.0));
    }
}

fn trapezoid_work(path: &[GasState]) -> f64 {
    path.windows(2).map(|w| 0.5 * (w[0].p + w[1].p) * (w[1].v - w[0].v)).sum()
}

#[test]
fn isothermal_and_isobaric_work_match_the_numeric_integral_of_the_path() {
    for (v1, v2) in [(10.0, 20.0), (10.0, 4.0), (5.0, 9.0)] {
        let sg = Seg::new(Kind::Isothermal, N, G, v1, 300.0, v2);
        let num = trapezoid_work(&sg.sample(1000));
        let want = work_isothermal(N, 300.0, v1, v2);
        assert!((num - want).abs() / want.abs() < 1e-3, "{v1}->{v2}: {num} vs {want}");
        assert!((sg.work() - want).abs() < 1e-9);
        let sb = Seg::new(Kind::Isobaric, N, G, v1, 300.0, v2);
        let p = sb.at(0.0).p;
        assert!((trapezoid_work(&sb.sample(100)) - work_isobaric(p, v1, v2)).abs() < 1e-6);
    }
    assert!(work_isothermal(1.0, 300.0, 10.0, 20.0) > 0.0 && work_isothermal(1.0, 300.0, 20.0, 10.0) < 0.0);
}

#[test]
fn cycle_work_is_the_enclosed_area() {
    // rectangle: P1 = n R T / V1 held while V1 -> V2, then P2 = P1 / 2 back again: area = (P1 - P2) (V2 - V1)
    let (v1, v2, t1) = (10.0, 20.0, 300.0);
    let p1 = pressure_kpa(N, t1, v1);
    let s1 = Seg::new(Kind::Isobaric, N, G, v1, t1, v2);
    let t_low = 0.5 * p1 * v2 / (N * R);
    let s2 = Seg::new(Kind::Isochoric, N, G, v2, s1.t2, t_low);
    let s3 = Seg::new(Kind::Isobaric, N, G, v2, t_low, v1);
    let s4 = Seg::new(Kind::Isochoric, N, G, v1, s3.t2, t1);
    assert!((s4.t2 - t1).abs() < 1e-9, "the rectangle closes");
    let area = cycle_work(&sample_path(&[s1, s2, s3, s4], 20));
    assert!((area - 0.5 * p1 * (v2 - v1)).abs() < 1e-9 * area, "{area}");
    assert!((s1.work() + s2.work() + s3.work() + s4.work() - area).abs() < 1e-9 * area);
    // Carnot: work = n R (Th - Tc) ln(Vb / Va)
    let (th, tc, va, vb): (f64, f64, f64, f64) = (400.0, 250.0, 6.0, 11.0);
    let k = (th / tc).powf(1.0 / (G - 1.0));
    let segs = [
        Seg::new(Kind::Isothermal, N, G, va, th, vb),
        Seg::new(Kind::Adiabatic, N, G, vb, th, vb * k),
        Seg::new(Kind::Isothermal, N, G, vb * k, tc, va * k),
        Seg::new(Kind::Adiabatic, N, G, va * k, tc, va),
    ];
    assert!((segs[3].t2 - th).abs() < 1e-6, "the Carnot cycle closes");
    let w = cycle_work(&sample_path(&segs, 2000));
    let want = N * R * (th - tc) * (vb / va).ln();
    assert!((w - want).abs() / want < 1e-3, "{w} vs {want}");
    let sum: f64 = segs.iter().map(Seg::work).sum();
    assert!((sum - want).abs() / want < 1e-9);
    // a counter-clockwise loop is negative work
    let rev: Vec<GasState> = sample_path(&segs, 200).into_iter().rev().collect();
    assert!(cycle_work(&rev) < 0.0);
    // shoelace on a unit square
    assert!((shoelace(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]) - 1.0).abs() < 1e-15);
}

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0})).unwrap();
    s
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn find<'a>(its: &'a [Value], id: &str) -> &'a Value {
    its.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("no item {id}"))
}
fn vis(its: &[Value], pre: &str) -> usize {
    its.iter().filter(|i| i["id"].as_str().unwrap_or("").starts_with(pre) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01).count()
}
fn piston_x(its: &[Value]) -> f64 {
    find(its, "gas_piston")["points"][0][0].as_f64().unwrap()
}
fn texts(its: &[Value]) -> Vec<String> {
    its.iter().filter(|i| i["type"] == "text").map(|i| i["text"].as_str().unwrap_or("").to_string()).collect()
}
fn num_after(t: &str, key: &str) -> f64 {
    t.split(key).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn every_process_draws_at_t0_and_the_piston_moves() {
    for (proc_, moves) in [("isothermal", true), ("isobaric", true), ("adiabatic", true), ("isochoric", false), ("cycle", true)] {
        let mut s = session();
        let o = call(&mut s, "phys_gas", json!({"id": "gas", "process": proc_, "start": 0})).unwrap_or_else(|e| panic!("{proc_}: {e}"));
        let its = items(&s, 0.0);
        for pre in ["gas_p0", "gas_piston", "gas_rP", "gas_pv_axes", "gas_pv_dot"] {
            assert!(vis(&its, pre) >= 1, "{proc_}: {pre} invisible at t=0");
        }
        let (t0, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
        let x0 = piston_x(&items(&s, t0));
        let xs: Vec<f64> = (1..=8).map(|k| piston_x(&items(&s, t0 + (end - t0) * k as f64 / 8.0 - 1e-6))).collect();
        let moved = xs.iter().any(|x| (x - x0).abs() > 1.0);
        assert_eq!(moved, moves, "{proc_}: piston x {x0} -> {xs:?}");
        // every particle stays between the fixed wall and the piston at all times
        for k in 0..=24 {
            let its = items(&s, t0 + (end - t0) * k as f64 / 24.0);
            let (wall, pist) = (find(&its, "gas_wall")["points"][0][0].as_f64().unwrap(), piston_x(&its));
            for j in 0..o.data["particles"].as_u64().unwrap() {
                let c = find(&its, &format!("gas_p{j}"))["c"][0].as_f64().unwrap();
                assert!(c > wall && c < pist, "{proc_} t {k}: particle {j} at {c} outside ({wall}, {pist})");
            }
        }
    }
}

#[test]
fn readouts_follow_the_ideal_gas_law_and_work() {
    let mut s = session();
    let o = call(&mut s, "phys_gas", json!({"id": "gas", "process": "isothermal", "v1": 10, "v2": 20, "n": 2, "t": 300, "start": 0})).unwrap();
    let (t0, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
    for k in 0..=10 {
        let tx = texts(&items(&s, t0 + (end - t0) * k as f64 / 10.0 - if k == 10 { 1e-6 } else { 0.0 }));
        let get = |p: &str, key: &str| num_after(tx.iter().find(|t| t.starts_with(p)).unwrap(), key);
        let (pp, vv, tt) = (get("P = ", "= "), get("V = ", "= "), get("T = ", "= "));
        assert!((pp * vv - 2.0 * R * tt).abs() / (2.0 * R * tt) < 1e-3, "k {k}: {pp} {vv} {tt}");
        let ww = get("W = ", "= ");
        let want = work_isothermal(2.0, 300.0, 10.0, vv);
        assert!((ww - want).abs() < 0.06 + 1e-3 * want.abs(), "k {k}: W {ww} vs {want}");
    }
    assert!((o.data["work_total_j"].as_f64().unwrap() - work_isothermal(2.0, 300.0, 10.0, 20.0)).abs() < 1e-9);
    assert_eq!(o.data["particles"].as_u64().unwrap(), 60);
}

#[test]
fn cycle_shows_the_area_and_the_work_and_closes() {
    for cyc in ["rectangle", "carnot"] {
        let mut s = session();
        let o = call(&mut s, "phys_gas", json!({"id": "gas", "process": "cycle", "cycle": cyc, "start": 0})).unwrap();
        let area = o.data["area_j"].as_f64().unwrap();
        assert!(area > 0.0);
        assert!((o.data["work_total_j"].as_f64().unwrap() - area).abs() / area < 2e-3, "{cyc}: {} vs {area}", o.data["work_total_j"]);
        let its = items(&s, 0.0);
        assert!(vis(&its, "gas_area") >= 2, "{cyc}: shaded area and its label");
        let end = o.data["motion_end"].as_f64().unwrap();
        let tx = texts(&items(&s, end + 0.1));
        let w = tx.iter().find(|t| t.starts_with("W = ") && t.ends_with("(done by the gas)")).unwrap();
        assert!((num_after(w, "= ") - area).abs() < 0.01 * area, "{cyc}: live net work {w} vs area {area}");
    }
    let mut s = session();
    let o = call(&mut s, "phys_gas", json!({"id": "c", "process": "cycle", "cycle": "custom", "start": 0,
        "steps": [{"process": "isothermal", "v": 20}, {"process": "isochoric", "t": 200}, {"process": "isothermal", "v": 10}, {"process": "isochoric", "t": 300}]})).unwrap();
    assert_eq!(o.data["segments"].as_array().unwrap().len(), 4);
}

#[test]
fn particles_speed_up_when_the_gas_is_heated() {
    let mut s = session();
    let o = call(&mut s, "phys_gas", json!({"id": "gas", "process": "isochoric", "t": 200, "t2": 800, "start": 0})).unwrap();
    let (t0, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
    let step = |t: f64| -> f64 {
        let (a, b) = (items(&s, t), items(&s, t + 0.01));
        (0..30).map(|j| {
            let (p, q) = (find(&a, &format!("gas_p{j}")), find(&b, &format!("gas_p{j}")));
            (p["c"][0].as_f64().unwrap() - q["c"][0].as_f64().unwrap()).hypot(p["c"][1].as_f64().unwrap() - q["c"][1].as_f64().unwrap())
        }).sum::<f64>()
    };
    let (cold, hot) = (step(t0 + 0.1), step(end - 0.3));
    assert!(hot > 1.4 * cold, "hot {hot} vs cold {cold} (expect about 2x)");
}

#[test]
fn units_errors_duration_and_fade_out() {
    let mut s = session();
    let o = call(&mut s, "phys_gas", json!({"id": "gas", "pressure_unit": "atm", "start": 0})).unwrap();
    assert_eq!(o.data["p_unit"], "atm");
    assert!(texts(&items(&s, 0.0)).iter().any(|t| t.starts_with("P = ") && t.ends_with(" atm")));
    for bad in [json!({"process": "x"}), json!({"gamma": 0.9}), json!({"n": 0}), json!({"v2": 10}), json!({"v2": 200}), json!({"process": "cycle", "cycle": "custom"}),
        json!({"process": "cycle", "cycle": "carnot", "t2": 400}), json!({"pressure_unit": "bar"}), json!({"duration": 0})] {
        assert!(call(&mut session(), "phys_gas", bad.clone()).is_err(), "{bad}");
    }
    let mut s = session();
    let o = call(&mut s, "phys_gas", json!({"id": "f", "start": 0, "duration": 4, "fade_out": true, "pv": false, "size": [6, 2.5]})).unwrap();
    let (st, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
    assert!((end - st - 4.0).abs() < 1e-2);
    assert!(o.data["fade_out_at"].as_f64().unwrap() > st);
}
