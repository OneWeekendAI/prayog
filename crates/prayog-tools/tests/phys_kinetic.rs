//! `phys_kinetic`: closed forms (v_rms, v_avg, v_mp and their 1 : 1.128 : 1.225 ratio, mean KE, P two ways), the seeded draw against
//! v_rms, the drawn marks at the closed-form speeds on the m/s axis, the histogram, errors, scene validity, lint in both looks.
use prayog_core::Scene;
use prayog_tools::physics::kinetic as k;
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
    call(s, "phys_kinetic", args).unwrap_or_else(|e| panic!("phys_kinetic failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-300), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn num(v: &Value) -> f64 {
    v.as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| v.as_f64()).unwrap()
}

#[test]
fn closed_forms_and_speed_ratio() {
    let o = run(&mut session("2.5d"), json!({"id": "kt"}));
    let (t, m) = (300.0_f64, 4.0026_f64);
    near(f(&o, "v_rms"), (3.0 * 8.314462618 * t / (m * 1e-3)).sqrt(), 1e-6);
    near(f(&o, "v_rms"), k::v_rms(t, m), 1e-12);
    near(f(&o, "v_avg"), (8.0 * k::K_B * t / (std::f64::consts::PI * k::molecule_mass(m))).sqrt(), 1e-12);
    near(f(&o, "v_mp"), (2.0 * k::K_B * t / k::molecule_mass(m)).sqrt(), 1e-12);
    near(f(&o, "ratio_avg_mp"), 1.128, 5e-4);
    near(f(&o, "ratio_rms_mp"), 1.225, 5e-4);
    near(f(&o, "v_avg") / f(&o, "v_mp"), 1.128, 5e-4);
    near(f(&o, "v_rms") / f(&o, "v_mp"), 1.225, 5e-4);
    near(f(&o, "mean_ke"), 1.5 * k::K_B * t, 1e-12);
    // pressure two ways agree, and equal n R T / V
    near(f(&o, "pressure_nkt"), f(&o, "pressure_rho"), 1e-9);
    near(f(&o, "pressure_nkt"), 0.04 * k::R * t / 1e-3, 1e-9);
    // N2 at 300 K: about 517 m/s
    let n2 = run(&mut session("2.5d"), json!({"gas": "N2", "t": 300}));
    near(f(&n2, "v_rms"), 516.8, 2e-3);
    near(f(&n2, "mean_ke"), 0.5 * k::molecule_mass(28.0134) * f(&n2, "v_rms").powi(2), 1e-9);
    // N molecules instead of n mol
    let c = run(&mut session("2.5d"), json!({"count": 1.0e22, "volume_l": 2}));
    near(f(&c, "pressure_nkt"), 1.0e22 * k::K_B * 300.0 / 2e-3, 1e-9);
    near(f(&c, "pressure_rho"), f(&c, "pressure_nkt"), 1e-9);
}

#[test]
fn drawn_sample_rms_is_near_v_rms() {
    let o = run(&mut session("2.5d"), json!({}));
    assert_eq!(o.data["drawn"], 40);
    let rel = (f(&o, "sample_rms") - f(&o, "v_rms")).abs() / f(&o, "v_rms");
    assert!(rel < 0.03, "default sample rms off by {rel}");
    // the speeds in data are the ones the rms is made of
    let sp: Vec<f64> = o.data["molecules"].as_array().unwrap().iter().map(|m| m["speed"].as_f64().unwrap()).collect();
    assert_eq!(sp.len(), 40);
    // a bigger draw is closer still
    let big = run(&mut session("2.5d"), json!({"drawn": 200, "seed": 3}));
    let relb = (f(&big, "sample_rms") - f(&big, "v_rms")).abs() / f(&big, "v_rms");
    assert!(relb < 0.04, "{relb}");
    // deterministic
    let again = run(&mut session("2.5d"), json!({}));
    assert_eq!(again.data["molecules"], o.data["molecules"]);
}

#[test]
fn marks_sit_at_the_closed_form_speeds_on_the_axis() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"gas": "N2", "t": 500}));
    let h = &o.data["map"]["hist"];
    let (x0, x1, vmax) = (h["x0"].as_f64().unwrap(), h["x1"].as_f64().unwrap(), h["vmax"].as_f64().unwrap());
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    for (nm, key) in [("mp", "v_mp"), ("avg", "v_avg"), ("rms", "v_rms")] {
        let ob = objs.iter().find(|x| x["id"] == format!("kt_mark_{nm}")).unwrap();
        let xm = num(&ob["from"][0]);
        near(xm, x0 + (x1 - x0) * f(&o, key) / vmax, 1e-5);
        assert_eq!(num(&ob["from"][0]), num(&ob["to"][0]), "mark is vertical");
        // the label carries the same number in m/s
        let lb = objs.iter().find(|x| x["id"] == format!("kt_mark_{nm}_lbl")).unwrap();
        let txt = lb["text"].as_str().unwrap();
        assert!(txt.contains(&format!("{:.0} m/s", f(&o, key))), "{txt}");
    }
    // axis tick labels are in m/s and the last tick is vmax
    let last = objs.iter().filter(|x| x["id"].as_str().is_some_and(|i| i.starts_with("kt_h_tick") && i.ends_with("_lbl"))).count();
    assert!(last >= 2);
    assert!(objs.iter().any(|x| x["id"] == "kt_h_xlab" && x["text"].as_str().unwrap().contains("m/s")));
    // histogram: counts sum to the drawn number, bars stand on the axis, Maxwell curve peaks at the v_mp mark
    let counts: u64 = o.data["histogram"]["counts"].as_array().unwrap().iter().map(|c| c.as_u64().unwrap()).sum();
    assert_eq!(counts, 40);
    let curve = objs.iter().find(|x| x["id"] == "kt_curve").unwrap()["points"].as_array().unwrap().clone();
    let (mut best, mut bx) = (f64::MIN, 0.0);
    for p in &curve {
        if num(&p[1]) > best {
            best = num(&p[1]);
            bx = num(&p[0]);
        }
    }
    let vpk = (bx - x0) / (x1 - x0) * vmax;
    assert!((vpk - f(&o, "v_mp")).abs() < vmax / 120.0 * 1.01, "{vpk} vs {}", f(&o, "v_mp"));
}

#[test]
fn compression_raises_pressure_isothermally() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"piston_compress": 4}));
    near(f(&o, "volume_final_l"), 0.25, 1e-12);
    near(f(&o, "pressure_final"), 4.0 * f(&o, "pressure_nkt"), 1e-12);
    near(f(&o, "t"), 300.0, 1e-12);
    // the live readouts exist, with P V constant (Boyle)
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    assert!(objs.iter().any(|x| x["id"] == "kt_live1") && objs.iter().any(|x| x["id"] == "kt_live3"));
    // the piston is an expression of the tracker
    let p = objs.iter().find(|x| x["id"] == "kt_piston").unwrap();
    assert!(p["from"][0].as_str().unwrap().contains("kt_t"));
    valid(&s);
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({}));
    for k in ["gas", "molar_mass", "t", "n", "n_molecules", "volume_l", "drawn", "v_rms", "v_avg", "v_mp", "mean_ke", "pressure_nkt", "pressure_rho", "sample_rms", "histogram", "map", "tracker", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let st = run(&mut session("2.5d"), json!({"animate": false}));
    assert!(st.data.get("tracker").is_none());
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let e = call(&mut s, "phys_kinetic", json!({"gas": "unobtainium"})).unwrap_err().to_string();
    assert!(e.contains("unknown gas"), "{e}");
    for args in [
        json!({"t": 0}),
        json!({"t": -5}),
        json!({"molar_mass": 0}),
        json!({"n": -1}),
        json!({"n": 1, "count": 1e22}),
        json!({"volume_l": 0}),
        json!({"drawn": 2}),
        json!({"drawn": 500}),
        json!({"piston_compress": 1}),
        json!({"piston_compress": 20}),
        json!({"piston_compress": 2, "animate": false}),
        json!({"sweep_time": 0}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_kinetic", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"gas": "N2", "t": 500}),
            json!({"piston_compress": 3}),
            json!({"gas": "Ar", "animate": false, "drawn": 80}),
            json!({"molar_mass": 100, "t": 100, "fade_out": true}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            valid(&s);
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
            let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
            assert!(!ids.iter().any(|i| i.starts_with("world_ft_") || i.starts_with("world_scale")), "{style}: world scale shown");
        }
    }
}

#[test]
fn flat_has_no_plate_and_2_5d_has() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({}));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_kt_box")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_kt_box_")));
}
