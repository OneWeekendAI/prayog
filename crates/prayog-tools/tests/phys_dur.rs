//! `duration` and `fade_out` on the direct motion tools (same behaviour as phys_collision / phys_wave).
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

struct Case {
    tool: &'static str,
    world: Value,
    args: Value,
    /// key of the motion's start time in the returned data
    start_key: &'static str,
    /// an object this tool creates (must fade with `fade_out`)
    main: &'static str,
}

fn cases() -> Vec<Case> {
    let big = json!({"x_max": 20, "y_max": 8, "start": 0});
    let short = json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0});
    let sq = json!({"x_min": -5, "x_max": 5, "y_min": -5, "y_max": 5, "start": 0});
    vec![
        Case { tool: "phys_projectile", world: big.clone(), args: json!({"id": "proj", "speed": 12, "angle": 45}), start_key: "flight_starts", main: "proj" },
        Case { tool: "phys_kinematics", world: short.clone(), args: json!({"id": "kin", "u": 1, "a": 1, "time": 3}), start_key: "motion_starts", main: "kin" },
        Case { tool: "phys_shm", world: short, args: json!({"id": "spring", "mass": 1, "k": 4, "amplitude": 1}), start_key: "motion_starts", main: "spring" },
        Case {
            tool: "phys_pendulum",
            world: json!({"x_min": -3, "x_max": 3, "y_min": 0, "y_max": 4, "start": 0}),
            args: json!({"id": "pend", "length": 1.5, "angle": 30, "periods": 1}),
            start_key: "swing_starts",
            main: "pend",
        },
        Case { tool: "phys_orbit", world: sq, args: json!({"id": "orbit", "a": 3, "e": 0.5, "orbits": 1}), start_key: "motion_starts", main: "orbit" },
        Case { tool: "phys_lens", world: json!({"x_min": -45, "x_max": 45, "y_min": -20, "y_max": 20, "start": 0}), args: json!({"id": "lens", "f": 10, "u": -30}), start_key: "motion_starts", main: "lens_elem" },
        Case { tool: "phys_doppler", world: json!({"x_min": 0, "x_max": 20, "y_min": -5, "y_max": 5, "start": 0}), args: json!({"id": "dop", "f0": 100, "c": 340, "vs": 34}), start_key: "motion_starts", main: "dop_source" },
        Case { tool: "phys_rotation", world: json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), args: json!({"id": "rot", "mode": "rolling", "angle": 0}), start_key: "motion_starts", main: "rot_body" },
        Case { tool: "phys_free_body", world: big, args: json!({"id": "fbd", "mass": 2, "angle": 30, "slide": 2}), start_key: "start", main: "fbd_plane" },
    ]
}

fn build(c: &Case, extra: Value) -> (Session, Result<prayog_tools::Outcome, prayog_tools::ToolError>) {
    let mut s = all_on();
    call(&mut s, "phys_world", c.world.clone()).unwrap();
    let mut args = c.args.clone();
    args["start"] = json!(0);
    for (k, v) in extra.as_object().unwrap() {
        args[k] = v.clone();
    }
    let r = call(&mut s, c.tool, args);
    (s, r)
}

fn fade_actions(s: &Session) -> Vec<(String, f64, f64)> {
    s.scene()["timeline"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["action"] == "fade_out")
        .map(|a| (a["target"].as_str().unwrap().to_string(), a["start"].as_f64().unwrap(), a["duration"].as_f64().unwrap()))
        .collect()
}

#[test]
fn duration_sets_the_motion_length() {
    for c in cases() {
        for dd in [4.0, 7.5] {
            let (_s, r) = build(&c, json!({"duration": dd}));
            let o = r.unwrap_or_else(|e| panic!("{}: {e}", c.tool));
            let (end, st) = (o.data["end"].as_f64().unwrap(), o.data[c.start_key].as_f64().unwrap());
            assert!((end - st - dd).abs() < 1e-2, "{}: end {end} - start {st} != {dd}", c.tool);
        }
    }
}

#[test]
fn duration_and_time_scale_together_is_an_error() {
    for c in cases() {
        if ["phys_free_body", "phys_lens", "phys_doppler", "phys_rotation"].contains(&c.tool) {
            continue; // no time_scale
        }
        let (_s, r) = build(&c, json!({"duration": 4, "time_scale": 1}));
        let e = r.err().unwrap_or_else(|| panic!("{} should fail", c.tool)).0;
        assert!(e.contains("`duration` or `time_scale`"), "{}: {e}", c.tool);
    }
}

#[test]
fn nonpositive_duration_is_an_error() {
    for c in cases() {
        let (_s, r) = build(&c, json!({"duration": 0}));
        assert!(r.is_err(), "{} accepted duration 0", c.tool);
    }
}

#[test]
fn fade_out_fades_created_objects_at_the_end_and_not_the_world() {
    for c in cases() {
        let (s, r) = build(&c, json!({"duration": 5, "fade_out": true}));
        let o = r.unwrap_or_else(|e| panic!("{}: {e}", c.tool));
        let end = o.data["end"].as_f64().unwrap();
        let at = o.data["fade_out_at"].as_f64().unwrap_or_else(|| panic!("{}: no fade_out_at", c.tool));
        assert!((at - (end - 0.45)).abs() < 1e-2, "{}: fade at {at}, end {end}", c.tool);
        let fades = fade_actions(&s);
        let mine: Vec<_> = fades.iter().filter(|f| f.0 == c.main).collect();
        assert_eq!(mine.len(), 1, "{}: `{}` should fade exactly once: {fades:?}", c.tool, c.main);
        assert!((mine[0].1 - (end - 0.45)).abs() < 1e-2 && (mine[0].2 - 0.45).abs() < 1e-9, "{}: {:?}", c.tool, mine[0]);
        assert!(fades.iter().all(|f| !f.0.starts_with("world")), "{}: the world must stay: {fades:?}", c.tool);
        // every created id that is not a group child fades
        let kids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().flat_map(|o| o["children"].as_array().cloned().unwrap_or_default()).filter_map(|v| v.as_str().map(String::from)).collect();
        for id in &o.created {
            if !kids.contains(id) && !id.starts_with("world") {
                assert!(fades.iter().any(|f| &f.0 == id), "{}: created `{id}` never fades", c.tool);
            }
            assert!(!kids.contains(id) || !fades.iter().any(|f| &f.0 == id), "{}: group child `{id}` faded on its own", c.tool);
        }
    }
}

#[test]
fn without_fade_out_nothing_fades_at_the_end() {
    for c in cases() {
        let (s, r) = build(&c, json!({"duration": 5}));
        let o = r.unwrap_or_else(|e| panic!("{}: {e}", c.tool));
        assert!(o.data.get("fade_out_at").is_none(), "{}", c.tool);
        let end = o.data["end"].as_f64().unwrap();
        for f in fade_actions(&s) {
            assert!(f.0 != c.main, "{}: `{}` faded without fade_out: {f:?}", c.tool, c.main);
            assert!(f.0 != "world" && f.0 != format!("{}_ground", "world"), "{}: world faded: {f:?} (end {end})", c.tool);
        }
    }
}

#[test]
fn kinematics_time_label_clears_a_curve_that_ends_on_the_baseline() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 22, "y_max": 3, "rect": [60, 100, 1160, 250], "start": 0})).unwrap();
    // braking to rest: v-t ends at 0, the axis baseline
    call(&mut s, "phys_kinematics", json!({"id": "kin", "u": 6, "a": -1.5, "time": 4, "x0": 4, "size": 2, "graph_rect": [60, 372, 700, 240], "start": 0})).unwrap();
    let find = |s: &Session, id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).cloned().unwrap();
    let y = |o: &Value| o["at"][1].as_str().unwrap().parse::<f64>().unwrap();
    let (vt, xt) = (find(&s, "kin_vt_xlab"), find(&s, "kin_xt_xlab"));
    assert!(y(&vt) > 6.0, "v-t label must leave the baseline where the curve ends (y = {})", y(&vt));
    // x-t keeps rising, so its label stays on the baseline
    assert!(y(&xt) < 6.0, "x-t label stays at the bottom (y = {})", y(&xt));
}
