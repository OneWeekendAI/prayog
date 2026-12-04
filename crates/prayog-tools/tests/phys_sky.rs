//! `phys_sky`: Moon phase fractions and names, subsolar latitude over the year, and the drawn scenes.
use prayog_core::{frame, Scene};
use prayog_tools::physics::sky::{daylight_hours, lit_fraction, phase_name, subsolar_lat_deg};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_sky", args).unwrap_or_else(|e| panic!("phys_sky failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn visible(s: &Session, t: f64, id: &str) -> bool {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).any(|v| v["id"] == id && v["opacity"].as_f64().unwrap_or(0.0) > 0.01)
}

#[test]
fn illuminated_fraction() {
    assert!(lit_fraction(0.0).abs() < 1e-12);
    assert!((lit_fraction(90.0) - 0.5).abs() < 1e-12);
    assert!((lit_fraction(270.0) - 0.5).abs() < 1e-12);
    assert!((lit_fraction(180.0) - 1.0).abs() < 1e-12);
}

#[test]
fn subsolar_latitude() {
    assert!((subsolar_lat_deg(90.0) - 23.44).abs() < 1e-9);
    assert!((subsolar_lat_deg(270.0) + 23.44).abs() < 1e-9);
    assert!(subsolar_lat_deg(0.0).abs() < 1e-9);
    assert!(subsolar_lat_deg(180.0).abs() < 1e-9);
    assert!((daylight_hours(40.0, 0.0) - 12.0).abs() < 1e-9);
    assert!(daylight_hours(40.0, 23.44) > 14.0 && daylight_hours(40.0, -23.44) < 10.0);
}

#[test]
fn phase_names_at_quarters() {
    assert_eq!(phase_name(0.0), "New Moon");
    assert_eq!(phase_name(90.0), "First Quarter");
    assert_eq!(phase_name(180.0), "Full Moon");
    assert_eq!(phase_name(270.0), "Last Quarter");
    assert_eq!(phase_name(45.0), "Waxing Crescent");
    assert_eq!(phase_name(315.0), "Waning Crescent");
}

#[test]
fn phases_tool_data_and_scene() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "ph", "mode": "phases", "eclipse": true, "start": 0}));
    valid(&s);
    assert_eq!(o.data["phase_names"].as_array().unwrap().len(), 8);
    assert_eq!(o.data["phase_names"][2], "First Quarter");
    assert!((o.data["illuminated_fraction"][4].as_f64().unwrap() - 1.0).abs() < 1e-12);
    assert!((o.data["illuminated_fraction"][2].as_f64().unwrap() - 0.5).abs() < 1e-12);
    assert!(visible(&s, 0.0, "ph_phase_1") && visible(&s, 0.0, "ph_moon"));
    // the first quarter label is up midway through the orbit (motion 0.8..6.8 s)
    assert!(visible(&s, 0.8 + 6.0 * 0.25, "ph_phase_3"));
    assert!(!visible(&s, 0.8 + 6.0 * 0.25, "ph_phase_1"));
}

#[test]
fn seasons_tool_data() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "se", "mode": "seasons", "start": 0}));
    valid(&s);
    let l = o.data["subsolar_lat_deg"].as_array().unwrap();
    assert!(l[0].as_f64().unwrap().abs() < 1e-9 && (l[1].as_f64().unwrap() - 23.44).abs() < 1e-9 && (l[3].as_f64().unwrap() + 23.44).abs() < 1e-9);
    assert!(visible(&s, 0.0, "se_e1_disc"));
}

#[test]
fn day_night_and_errors() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "dn", "mode": "day_night", "speed": 2, "fade_out": true, "start": 0}));
    valid(&s);
    assert!(visible(&s, 0.0, "dn_observer"));
    assert!((o.data["start_local_hours"].as_f64().unwrap() - 6.0).abs() < 1e-9);
    assert!(call(&mut s, "phys_sky", json!({"id": "x", "mode": "phases", "speed": 2})).is_err());
    assert!(call(&mut s, "phys_sky", json!({"id": "y", "mode": "moon"})).is_err());
}
