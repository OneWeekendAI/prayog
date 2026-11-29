//! 0f: period mark on the SHM graph, wavelength / amplitude marks and harmonics on waves, signed energy bars.
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(&i).unwrap()).collect()
}

fn find<'a>(its: &'a [Value], id: &str) -> &'a Value {
    its.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("no item `{id}` in the display list"))
}

/// (min, max) screen y of a path item.
fn y_range(v: &Value) -> (f64, f64) {
    let ys: Vec<f64> = v["points"].as_array().unwrap().iter().map(|p| p[1].as_f64().unwrap()).collect();
    (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max))
}

fn texts(its: &[Value]) -> Vec<String> {
    its.iter().filter(|i| i["type"] == "text" && i["opacity"].as_f64().unwrap_or(1.0) > 0.05).map(|i| i["text"].as_str().unwrap_or("").to_string()).collect()
}

fn lint_clean(s: &mut Session) {
    let o = call(s, "lint_scene", json!({})).unwrap();
    let iss = o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "not lint clean: {iss:#?}");
}

#[test]
fn energy_bars_go_below_a_zero_line_for_a_negative_channel() {
    let mut s = all_on();
    call(&mut s, "phys_energy_bars", json!({"id": "eb", "ke": "3", "pe": "-5", "allow_negative": true, "start": 0})).unwrap();
    let its = items(&s, 4.0);
    let ax = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "eb").unwrap().clone();
    let (ry, rh) = (ax["rect"][1].as_f64().unwrap(), ax["rect"][3].as_f64().unwrap());
    let (lo, hi) = (ax["y_range"][0].as_f64().unwrap(), ax["y_range"][1].as_f64().unwrap());
    assert!(lo < 0.0 && hi > 0.0, "axis must straddle zero: {lo}..{hi}");
    let zero_y = ry + rh * hi / (hi - lo);
    let (_, pe_bottom) = y_range(find(&its, "eb_pe"));
    assert!(pe_bottom > zero_y + 10.0, "the PE = -5 J bar must hang below zero: bottom {pe_bottom} vs zero {zero_y}");
    let (ke_top, _) = y_range(find(&its, "eb_ke"));
    assert!(ke_top < zero_y - 10.0, "the KE bar must stand above zero");
    let z = find(&its, "eb_zero");
    assert!((y_range(z).0 - zero_y).abs() < 1.5, "a zero line is drawn at zero");
    // and the default axis is unchanged: no zero line, bars clamp at 0
    let mut s2 = all_on();
    call(&mut s2, "phys_energy_bars", json!({"id": "eb", "ke": "3", "pe": "-5", "e_max": 6, "start": 0})).unwrap();
    assert!(!items(&s2, 4.0).iter().any(|i| i["id"] == "eb_zero"));
}

#[test]
fn e_min_below_zero_alone_also_turns_negative_on() {
    let mut s = all_on();
    call(&mut s, "phys_energy_bars", json!({"id": "eb", "ke": "3", "pe": "-5", "e_max": 6, "e_min": -6, "start": 0})).unwrap();
    assert!(items(&s, 4.0).iter().any(|i| i["id"] == "eb_zero"));
}

#[test]
fn shm_period_mark_is_labelled_with_the_true_period() {
    // m = 1, k = 4: T = 2 pi sqrt(1/4) = pi = 3.14 s
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 12, "y_max": 2.4, "rect": [80, 90, 1120, 224], "scale_bar": false, "start": 0})).unwrap();
    call(&mut s, "phys_shm", json!({"id": "sp", "mass": 1, "k": 4, "amplitude": 1, "graph_rect": [80, 400, 1120, 200], "start": 0})).unwrap();
    let its = items(&s, 30.0);
    assert!(texts(&its).iter().any(|t| t == "T = 3.14 s"), "{:?}", texts(&its));
    find(&its, "sp_period");
    // off: no mark
    let mut s2 = all_on();
    call(&mut s2, "phys_world", json!({"x_max": 12, "y_max": 2.4, "rect": [80, 90, 1120, 224], "scale_bar": false, "start": 0})).unwrap();
    call(&mut s2, "phys_shm", json!({"id": "sp", "mass": 1, "k": 4, "amplitude": 1, "graph_rect": [80, 400, 1120, 200], "period_mark": false, "start": 0})).unwrap();
    assert!(!items(&s2, 30.0).iter().any(|i| i["id"] == "sp_period"));
}

#[test]
fn shm_recipe_marks_pass_lint() {
    let mut s = all_on();
    call(&mut s, "recipe_shm_spring", json!({"mass": 1, "k": 4, "amplitude": 1, "id": "m"})).unwrap();
    let its = items(&s, 30.0);
    assert!(texts(&its).iter().any(|t| t.starts_with("T = ")));
    lint_clean(&mut s);
}

fn wave_world(s: &mut Session) {
    call(s, "phys_world", json!({"x_max": 12, "y_min": -2.5, "y_max": 2.5, "ground": false, "scale_bar": false, "start": 0})).unwrap();
}

#[test]
fn travelling_wave_marks_lambda_and_amplitude() {
    let mut s = all_on();
    wave_world(&mut s);
    call(&mut s, "phys_wave", json!({"id": "w", "mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "start": 0})).unwrap();
    let its = items(&s, 6.0);
    let t = texts(&its);
    assert!(t.iter().any(|x| x == "λ = 4 m"), "{t:?}");
    assert!(t.iter().any(|x| x == "A = 1 m"), "{t:?}");
    // the lambda line is as long as the wavelength on screen: 4 m of a 12 m world over 1120 px
    let lam = find(&its, "w_lam");
    let xs: Vec<f64> = lam["points"].as_array().map(|a| a.iter().map(|p| p[0].as_f64().unwrap()).collect()).unwrap_or_else(|| panic!("{lam}"));
    let span = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    let w = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "world").unwrap().clone();
    let want = w["rect"][2].as_f64().unwrap() * 4.0 / 12.0;
    assert!((span - want).abs() < 30.0, "lambda line spans {span} px, a wavelength is {want} px");
    lint_clean(&mut s);
    let mut s2 = all_on();
    wave_world(&mut s2);
    call(&mut s2, "phys_wave", json!({"id": "w", "mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "marks": false, "start": 0})).unwrap();
    assert!(!texts(&items(&s2, 6.0)).iter().any(|x| x.starts_with("A = ")));
}

#[test]
fn standing_wave_marks_and_first_harmonic() {
    // n = 1 on a 6 m string: lambda = 12 m = 2 L, a half wavelength fits the world; nodes at both ends only
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 6, "y_min": -4, "y_max": 4, "ground": false, "scale_bar": false, "start": 0})).unwrap();
    let o = call(&mut s, "phys_wave", json!({"id": "w", "mode": "standing", "amplitude": 1, "n": 1, "length": 6, "frequency": 0.5, "start": 0})).unwrap();
    assert_eq!(o.data["wavelength"].as_f64().unwrap(), 12.0);
    assert_eq!(o.data["nodes"], json!([0.0, 6.0]));
    assert_eq!(o.data["antinodes"], json!([3.0]));
    let t = texts(&items(&s, 8.0));
    // two crests 12 m apart do not fit a 6 m world: no lambda line (the info line still says it), but 2A is marked
    assert!(!t.iter().any(|x| x == "λ = 12 m"), "{t:?}");
    assert!(t.iter().any(|x| x.starts_with("λ = 12 m,")), "{t:?}");
    assert!(t.iter().any(|x| x == "2A = 2 m"), "{t:?}");
    // n = 3 -> lambda = 4 m, four nodes
    let mut s3 = all_on();
    call(&mut s3, "phys_world", json!({"x_max": 6, "y_min": -4, "y_max": 4, "ground": false, "scale_bar": false, "start": 0})).unwrap();
    let o3 = call(&mut s3, "phys_wave", json!({"id": "w", "mode": "standing", "amplitude": 1, "n": 3, "length": 6, "frequency": 0.5, "start": 0})).unwrap();
    assert_eq!(o3.data["wavelength"].as_f64().unwrap(), 4.0);
    assert_eq!(o3.data["nodes"].as_array().unwrap().len(), 4);
    assert!(texts(&items(&s3, 8.0)).iter().any(|x| x == "λ = 4 m"), "{:?}", texts(&items(&s3, 8.0)));
    // both n and wavelength is ambiguous
    let mut s4 = all_on();
    call(&mut s4, "phys_world", json!({"x_max": 6, "y_min": -4, "y_max": 4, "start": 0})).unwrap();
    assert!(call(&mut s4, "phys_wave", json!({"id": "w", "mode": "standing", "amplitude": 1, "n": 2, "wavelength": 4, "frequency": 0.5, "start": 0})).is_err());
}

#[test]
fn standing_recipe_takes_n_and_length_and_keeps_the_old_call() {
    let mut s = all_on();
    let o = call(&mut s, "recipe_standing_wave", json!({"amplitude": 1, "n": 2, "length": 6, "frequency": 0.5, "id": "st"})).unwrap();
    assert_eq!(o.data["node_spacing"].as_f64().unwrap(), 1.5 * 2.0);
    assert_eq!(o.data["nodes"].as_array().unwrap().len(), 3);
    lint_clean(&mut s);
    let mut s2 = all_on();
    let o2 = call(&mut s2, "recipe_standing_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5, "id": "st"})).unwrap();
    assert_eq!(o2.data["node_spacing"].as_f64().unwrap(), 2.0);
    lint_clean(&mut s2);
}
