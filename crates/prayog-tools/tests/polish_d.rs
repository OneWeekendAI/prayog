//! Polish D: auto-duration tail option, phase cross-fades with no blank frame, and `size` honoured
//! (or reduced with a warning naming the size that fits) by phys_induction, phys_maxwell, phys_wavefield and phys_rotation.
use prayog_core::Compiled;
use prayog_tools::geometry::placed_at;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on(world: Value) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", world).unwrap();
    s
}
fn world16() -> Value {
    json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})
}
fn world_c() -> Value {
    json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0})
}

/// Width and height of the union of the non-text items whose id starts with `prefix` and not with any of `skip`, at `t`.
fn extent(s: &Session, t: f64, prefix: &str, skip: &[&str]) -> (f64, f64) {
    let sc = serde_json::from_value(s.scene().clone()).unwrap();
    let cp = Compiled::new(sc);
    let ps: Vec<_> = placed_at(&cp, t).into_iter().filter(|p| !p.is_text && p.opacity > 0.05 && p.id.starts_with(prefix) && !skip.iter().any(|k| p.id.starts_with(k))).collect();
    assert!(!ps.is_empty(), "nothing visible for `{prefix}` at {t}");
    let (x0, x1) = ps.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.rect.x0), a.1.max(p.rect.x1)));
    let (y0, y1) = ps.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.rect.y0), a.1.max(p.rect.y1)));
    (x1 - x0, y1 - y0)
}

/// Largest opacity of any one non-text item of the scene (the world axes excluded) at `t`.
fn visible_mass(s: &Session, t: f64) -> f64 {
    let sc = serde_json::from_value(s.scene().clone()).unwrap();
    let cp = Compiled::new(sc);
    placed_at(&cp, t).into_iter().filter(|p| !p.is_text && !p.id.is_empty() && !p.id.starts_with("world")).map(|p| p.opacity as f64).fold(0.0, f64::max)
}

fn err_of(s: &mut Session, tool: &str, args: Value) -> String {
    match call(s, tool, args) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

// ------------------------------------------------------------------ 1. tail of the automatic duration

fn end_of(s: &Session) -> f64 {
    prayog_tools::scene::arr(s.scene(), "timeline").iter().map(|a| prayog_tools::scene::action_span(a).1).fold(0.0, f64::max)
}

fn lesson(tail: Option<Value>) -> Session {
    let mut s = all_on(world16());
    let mut st = json!({"duration": "auto"});
    if let Some(t) = tail {
        st["tail"] = t;
    }
    call(&mut s, "scene_settings", st).unwrap();
    call(&mut s, "phys_projectile", json!({"id": "p", "speed": 12, "angle": 45, "start": 0})).ok();
    s
}

#[test]
fn auto_duration_tail_is_small_by_default_and_configurable() {
    let s = lesson(None);
    let (end, dur) = (end_of(&s), s.scene()["duration"].as_f64().unwrap());
    assert!(end >= 2.0, "setup: the animation ends at {end}");
    assert!((dur - (end + 0.25)).abs() < 0.03, "default tail is 0.25 s: end {end}, duration {dur}");

    let s = lesson(Some(json!(0)));
    let (end, dur) = (end_of(&s), s.scene()["duration"].as_f64().unwrap());
    assert!((dur - end).abs() < 0.03, "tail 0 ends on the last action: end {end}, duration {dur}");

    let s = lesson(Some(json!(3)));
    let (end, dur) = (end_of(&s), s.scene()["duration"].as_f64().unwrap());
    assert!((dur - (end + 3.0)).abs() < 0.03, "tail 3: end {end}, duration {dur}");
}

#[test]
fn tail_is_kept_by_later_edits_and_checked() {
    let mut s = lesson(Some(json!(0)));
    call(&mut s, "phys_projectile", json!({"id": "q", "speed": 9, "angle": 30, "start": 6})).unwrap();
    let (end, dur) = (end_of(&s), s.scene()["duration"].as_f64().unwrap());
    assert!((dur - end).abs() < 0.03, "later edits keep tail 0: end {end}, duration {dur}");
    let e = err_of(&mut s, "scene_settings", json!({"tail": -1}));
    assert!(e.contains("tail") && e.contains("hint"), "negative tail is refused with a hint: `{e}`");
    let e = err_of(&mut s, "scene_settings", json!({"tail": 99}));
    assert!(e.contains("between 0 and 10"), "`{e}`");
}

// ------------------------------------------------------------------ 2. cross-fades have no empty frame

#[test]
fn a_tool_after_a_fading_one_overlaps_it_so_no_frame_is_empty() {
    for (tool, a) in [("phys_rotation", json!({"mode": "rolling"})), ("phys_projectile", json!({"speed": 12, "angle": 45})), ("phys_induction", json!({"mode": "rc"}))] {
        let mut s = all_on(world16());
        let mut a1 = a.clone();
        a1["id"] = json!("a1");
        a1["fade_out"] = json!(true);
        a1["start"] = json!(0);
        call(&mut s, tool, a1).unwrap();
        let mut a2 = a.clone();
        a2["id"] = json!("a2");
        call(&mut s, tool, a2).unwrap();
        let tl = s.scene()["timeline"].as_array().unwrap().clone();
        let mine = |x: &&Value| x["action"] == "fade_out" && x["target"].as_str().is_some_and(|t| t.starts_with("a1"));
        let fade0 = tl.iter().filter(mine).map(|x| x["start"].as_f64().unwrap()).fold(f64::MAX, f64::min);
        let fade1 = tl.iter().filter(mine).map(|x| prayog_tools::scene::action_span(x).1).fold(0.0, f64::max);
        let mut t = fade0 - 0.2;
        while t < fade1 + 1.0 {
            let m = visible_mass(&s, t);
            assert!(m >= 0.3, "{tool}: empty frame at t={t:.2} (visibility {m:.2}) between the fade-out at {fade0} and the next tool");
            t += 0.05;
        }
    }
}

#[test]
fn an_explicit_start_is_still_obeyed_after_a_fade_out() {
    let mut s = all_on(world16());
    call(&mut s, "phys_projectile", json!({"id": "a1", "speed": 12, "angle": 45, "fade_out": true, "start": 0})).unwrap();
    let o = call(&mut s, "phys_projectile", json!({"id": "a2", "speed": 12, "angle": 45, "start": 20})).unwrap();
    assert_eq!(o.data["start"].as_f64().unwrap(), 20.0);
}

// ------------------------------------------------------------------ 3. `size` is honoured or refused with a hint

fn hinted_max(e: &str) -> f64 {
    assert!(e.contains("use size <= "), "the warning names a size that works: `{e}`");
    e.split("use size <= ").nth(1).unwrap().split(|c: char| !(c.is_ascii_digit() || c == '.')).next().unwrap().trim_end_matches('.').parse().unwrap()
}

fn grows(tool: &str, world: Value, base: Value, prefix: &str, skip: &[&str]) {
    let width = |z: f64| {
        let mut s = all_on(world.clone());
        let mut a = base.clone();
        a["size"] = json!(z);
        a["start"] = json!(0);
        call(&mut s, tool, a).unwrap_or_else(|e| panic!("{tool} size {z}: {e}"));
        {
            let (w, h) = extent(&s, 0.3, prefix, skip);
            w * h
        }
    };
    let (small, mid) = (width(0.5), width(0.9));
    assert!(mid > small * 1.25, "{tool}: size 0.9 (area {mid:.0}) is not clearly bigger than 0.5 ({small:.0})");
    // far beyond what fits: the picture is reduced to what fits and the tool says so, naming a scale that works
    let mut s = all_on(world.clone());
    let mut a = base.clone();
    a["size"] = json!(2.5);
    a["start"] = json!(0);
    let o = call(&mut s, tool, a).unwrap_or_else(|e| panic!("{tool}: {e}"));
    let best = hinted_max(&o.warnings.join(" | "));
    assert!((0.3..2.5).contains(&best), "{tool}: {:?}", o.warnings);
    let capped = extent(&s, 0.3, prefix, skip);
    assert!(capped.0 * capped.1 >= mid, "{tool}: the capped picture is still at least the 0.9 one");
    if best > 0.95 {
        let big = width(best);
        assert!(big > mid * 1.03, "{tool}: size {best} ({big:.0}) is not bigger than 0.9 ({mid:.0})");
        assert!(capped.0 * capped.1 >= big * 0.97, "{tool}: size 2.5 gives at least what size {best} gives");
    }
    // a size that fits has no warning
    let mut s = all_on(world.clone());
    let mut a = base.clone();
    a["size"] = json!(0.9);
    a["start"] = json!(0);
    let o = call(&mut s, tool, a).unwrap();
    assert!(o.warnings.iter().all(|w| !w.contains("does not fit")), "{tool}: {:?}", o.warnings);
}

#[test]
fn induction_size_is_honoured_or_reported() {
    for (mode, motion) in [("loop", "pull_out"), ("loop", "magnet"), ("rc", "x"), ("lc", "x")] {
        for gr in [true, false] {
            let mut base = json!({"id": "ind", "mode": mode, "graphs": gr});
            if motion != "x" {
                base["motion"] = json!(motion);
            }
            grows("phys_induction", world_c(), base, "ind_", &["ind_g", "ind_cap", "ind_emf", "ind_phi"]);
        }
    }
}

#[test]
fn maxwell_size_is_honoured_or_reported() {
    grows("phys_maxwell", world16(), json!({"id": "mx"}), "mx_", &["mx_cap"]);
}

#[test]
fn rotation_size_is_honoured_or_reported() {
    for mode in ["torque", "rolling", "banked"] {
        let id = match mode {
            "torque" => "rot_rod",
            "rolling" => "rot_incline",
            _ => "rot_road",
        };
        let width = |z: f64| {
            let mut s = all_on(world16());
            call(&mut s, "phys_rotation", json!({"id": "rot", "mode": mode, "start": 0, "size": z})).unwrap_or_else(|e| panic!("{mode} size {z}: {e}"));
            let sc = serde_json::from_value(s.scene().clone()).unwrap();
            let cp = Compiled::new(sc);
            let ps: Vec<_> = placed_at(&cp, 0.3).into_iter().filter(|p| p.id.starts_with(id)).collect();
            assert!(!ps.is_empty(), "{mode}: no `{id}` drawn");
            ps.iter().map(|p| p.rect.x1 - p.rect.x0).fold(0.0, f64::max)
        };
        let (small, mid) = (width(0.5), width(0.9));
        assert!(mid > small * 1.3, "{mode}: size 0.9 ({mid:.0}) is not clearly bigger than 0.5 ({small:.0})");
        let o = call(&mut all_on(world16()), "phys_rotation", json!({"id": "rot", "mode": mode, "start": 0, "size": 2.5})).unwrap();
        let best = hinted_max(&o.warnings.join(" | "));
        assert!((0.3..2.5).contains(&best), "{mode}: {:?}", o.warnings);
        if best > 1.0 {
            assert!(width(best) > mid * 1.05, "{mode}: size {best} is not bigger than 0.9");
            assert!((width(2.5) / width(best) - 1.0).abs() < 0.03, "{mode}: size 2.5 gives what size {best} gives");
        }
        assert!(!err_of(&mut all_on(world16()), "phys_rotation", json!({"id": "rot", "mode": mode, "size": 9})).is_empty());
    }
}

#[test]
fn wavefield_size_is_honoured_or_reported() {
    let width = |sz: Value| {
        let mut s = all_on(world16());
        call(&mut s, "phys_wavefield", json!({"id": "wf", "start": 0, "size": sz})).unwrap();
        let sc = serde_json::from_value(s.scene().clone()).unwrap();
        let cp = Compiled::new(sc);
        placed_at(&cp, 1.0).into_iter().filter(|p| p.id == "wf_base").map(|p| p.rect.x1 - p.rect.x0).fold(0.0, f64::max)
    };
    let (a, b) = (width(json!([8, 4])), width(json!([12, 6])));
    assert!((b / a - 1.5).abs() < 0.05, "size [w,h] sets the region: {a} then {b}");
    let e = err_of(&mut all_on(world16()), "phys_wavefield", json!({"id": "wf", "start": 0, "size": [40, 4]}));
    assert!(e.contains("larger than the world") && e.contains("use at most"), "`{e}`");
}
