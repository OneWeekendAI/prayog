//! Physics lints `ray_snell` and `junction_current`: silent on scenes the tools make, firing on corrupted records.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})).unwrap();
    s
}
fn codes(s: &mut Session) -> Vec<String> {
    let o = call(s, "lint_scene", json!({})).unwrap();
    o.data.get("issues").and_then(Value::as_array).map(|a| a.iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()).unwrap_or_default()
}
fn set(s: &mut Session, name: &str, v: f64) {
    s.edit(|d| {
        assert!(d.trackers_mut().contains_key(name), "no tracker {name}");
        d.trackers_mut().insert(name.into(), json!(v));
        Ok(())
    })
    .unwrap();
}

#[test]
fn ray_snell_silent_on_correct_scenes() {
    for (n1, n2, ang) in [(1.0, 1.5, 30.0), (1.0, 1.33, 62.0), (1.5, 1.0, 20.0)] {
        let mut s = session();
        call(&mut s, "phys_rays", json!({"id": "rays", "mode": "refraction", "n1": n1, "n2": n2, "angle": ang, "start": 0})).unwrap();
        assert!(!codes(&mut s).contains(&"ray_snell".to_string()));
    }
    // total internal reflection records no refracted angle: nothing to check
    let mut s = session();
    call(&mut s, "phys_rays", json!({"id": "rays", "n1": 1.5, "n2": 1.0, "angle": 60, "start": 0})).unwrap();
    assert!(!codes(&mut s).contains(&"ray_snell".to_string()));
}

#[test]
fn ray_snell_fires_on_a_wrong_angle_and_respects_the_tolerance() {
    let mut s = session();
    let o = call(&mut s, "phys_rays", json!({"id": "rays", "n1": 1, "n2": 1.5, "angle": 30, "start": 0})).unwrap();
    let r = o.data["r"].as_f64().unwrap();
    set(&mut s, "rays_snell_r", r + 0.15); // inside 0.2 deg
    assert!(!codes(&mut s).contains(&"ray_snell".to_string()));
    set(&mut s, "rays_snell_r", r + 1.0); // a 1 deg slip
    assert!(codes(&mut s).contains(&"ray_snell".to_string()));
    set(&mut s, "rays_snell_r", r);
    assert!(!codes(&mut s).contains(&"ray_snell".to_string()));
    set(&mut s, "rays_snell_n2", 1.33); // wrong index with the right angles
    assert!(codes(&mut s).contains(&"ray_snell".to_string()));
}

#[test]
fn junction_current_silent_on_correct_scenes() {
    for (v, r1, r2) in [(9.0, 6.0, 3.0), (12.0, 5.0, 20.0), (3.3, 1.0, 1.0)] {
        let mut s = session();
        call(&mut s, "phys_circuit", json!({"layout": "parallel", "v": v, "resistors": [r1, r2], "start": 0})).unwrap();
        assert!(!codes(&mut s).contains(&"junction_current".to_string()));
    }
}

#[test]
fn junction_current_fires_on_a_wrong_current() {
    let mut s = session();
    let o = call(&mut s, "phys_circuit", json!({"id": "ckt", "layout": "parallel", "v": 9, "resistors": [6, 3], "start": 0})).unwrap();
    let i = o.data["i_total"].as_f64().unwrap();
    set(&mut s, "ckt_junction_b_out", i + 5e-7); // inside 1e-6 A
    assert!(!codes(&mut s).contains(&"junction_current".to_string()));
    set(&mut s, "ckt_junction_b_out", i + 0.5);
    assert!(codes(&mut s).contains(&"junction_current".to_string()));
    set(&mut s, "ckt_junction_b_out", i);
    assert!(!codes(&mut s).contains(&"junction_current".to_string()));
}
