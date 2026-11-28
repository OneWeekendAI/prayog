//! Q3d: balance_scale and function_box sizing, reveal, packing, grouping and chaining.
use prayog_core::Compiled;
use prayog_tools::geometry::{placed_at, Rect};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({"title": "Q3d"})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}")).clone()
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
/// Drawn rect of object `id` at time t (None while hidden).
fn rect(s: &Session, id: &str, t: f64) -> Option<Rect> {
    let cp = Compiled::new(s.typed().unwrap());
    let mut ids = vec![];
    leaves(s, id, &mut ids);
    let parts: Vec<Rect> = placed_at(&cp, t).into_iter().filter(|p| ids.contains(&p.id) && p.opacity > 0.05).map(|p| p.rect).collect();
    parts.iter().skip(1).fold(parts.first().copied(), |u, r| u.map(|u| u.union(r)))
}
fn leaves(s: &Session, id: &str, out: &mut Vec<String>) {
    let o = obj(s, id);
    match o["children"].as_array() {
        Some(kids) => kids.iter().for_each(|k| leaves(s, k.as_str().unwrap(), out)),
        None => out.push(id.to_string()),
    }
}
fn cx(r: &Rect) -> f64 {
    (r.x0 + r.x1) / 2.0
}
fn lint_clean(s: &mut Session) {
    let c = run(s, "text_caption", json!({"text": "A caption under the picture."}));
    run(s, "anim_fade_in", json!({"target": c.created[0]}));
    run(s, "anim_wait", json!({"seconds": 2.5}));
    let l = run(s, "lint_scene", json!({}));
    assert_eq!(l.data["clean"], true, "lint: {}", l.data["issues"]);
}

// ------------------------------------------------------------ reveal

#[test]
fn figures_are_hidden_until_revealed() {
    for (tool, args) in [
        ("balance_scale", json!({"left": ["x", 3], "right": [7], "id": "f", "steps": [{"remove": {"both": 3}}]})),
        ("function_box", json!({"expression": "2*x+1", "inputs": ["3"], "id": "f", "animate": false})),
    ] {
        let mut s = all_on();
        run(&mut s, tool, args.clone());
        run(&mut s, "anim_wait", json!({"seconds": 6}));
        for t in [0.0, 1.0, 4.0] {
            assert!(rect(&s, "f", t).is_none(), "{tool}: shown at {t} without a reveal");
        }
        // a plain fade-in of the returned group shows every part
        run(&mut s, "anim_fade_in", json!({"target": "f", "start": 2, "duration": 0.5}));
        let r = rect(&s, "f", 3.0).unwrap_or_else(|| panic!("{tool}: group fade_in shows nothing"));
        assert!(r.x1 - r.x0 > 400.0, "{tool}: only part of the figure is back ({r:?})");
        // reveal + start puts the appearance at that time
        let mut s = all_on();
        run(&mut s, tool, json!({"reveal": true, "start": 2.0}).as_object().unwrap().iter().fold(args.clone(), |mut a, (k, v)| {
            a[k] = v.clone();
            a
        }));
        assert!(rect(&s, "f", 1.9).is_none(), "{tool}: visible before start");
        assert!(rect(&s, "f", 3.0).is_some(), "{tool}: not visible after start");
    }
}

#[test]
fn group_fade_in_reveals_items_that_leave_later() {
    let mut s = all_on();
    run(&mut s, "balance_scale", json!({"left": ["x", 3], "right": [7], "id": "sc", "steps": [{"remove": {"both": 3}}]}));
    run(&mut s, "anim_fade_in", json!({"target": "sc", "start": 0.0, "duration": 0.2}));
    // the unit weights that are removed in step 1 are on the pan before they leave
    let o = obj(&s, "sc_L1");
    assert_eq!(o["type"], "point");
    assert!(rect(&s, "sc_L1", 0.5).is_some(), "a weight that leaves later must be visible at the start");
}

// ------------------------------------------------------------ size

#[test]
fn balance_scale_default_fills_the_frame_and_scales() {
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": ["x", 3], "right": [7], "id": "a", "reveal": true}));
    let _ = o;
    let end = 200.0;
    let w = |s: &Session, id: &str| rect(s, id, end).map(|r| r.x1 - r.x0).unwrap();
    assert!(w(&s, "a") >= 1000.0, "default width {}", w(&s, "a"));
    // unit weights and the labelled box are big enough to read
    let r = rect(&s, "a_R0", end).unwrap();
    assert!(r.x1 - r.x0 >= 36.0, "weight is {} px", r.x1 - r.x0);
    assert!(obj(&s, "a_L0_t")["size"].as_f64().unwrap() >= 28.0);
    run(&mut s, "balance_scale", json!({"left": ["x", 3], "right": [7], "id": "b", "reveal": true, "width": 600}));
    assert!((w(&s, "b") - 600.0).abs() < 40.0 || (w(&s, "b") - 600.0).abs() / 600.0 < 0.08, "width {}", w(&s, "b"));
    run(&mut s, "balance_scale", json!({"left": [1], "right": [1], "id": "c", "reveal": true, "scale": 0.5}));
    assert!(w(&s, "c") < 0.6 * w(&s, "a"));
    assert!(fail(&mut s, "balance_scale", json!({"left": [1], "right": [1], "scale": -1})).contains("scale"));
}

#[test]
fn function_box_default_is_large_and_scales() {
    let mut s = all_on();
    run(&mut s, "function_box", json!({"expression": "2*x+1", "id": "a", "reveal": true}));
    assert!(obj(&s, "a_rule")["size"].as_f64().unwrap() >= 40.0);
    let t = 30.0;
    let b = rect(&s, "a_box", t).unwrap();
    assert!(b.x1 - b.x0 >= 400.0 && b.y1 - b.y0 >= 280.0, "box {b:?}");
    run(&mut s, "function_box", json!({"expression": "2*x+1", "id": "b", "reveal": true, "scale": 0.5}));
    let b2 = rect(&s, "b_box", 60.0).unwrap();
    assert!((b2.x1 - b2.x0) < 0.6 * (b.x1 - b.x0));
    assert!(fail(&mut s, "function_box", json!({"expression": "x", "width": 0})).contains("width"));
}

// ------------------------------------------------------------ balance_scale packing

#[test]
fn balance_scale_takes_many_items_and_repacks_after_removals() {
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": [30], "right": [29], "id": "sc", "reveal": true}));
    assert_eq!(o.data["left"].as_array().unwrap().len(), 30);
    assert!(s.typed().unwrap().validate().is_empty());
    assert!(fail(&mut s, "balance_scale", json!({"left": [81], "right": [1]})).contains("at most"));
    // five weights, two leave: the three that stay are centred on the pan again
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": [5], "right": [3], "id": "sc", "reveal": true, "steps": [{"remove": {"left": 2}}]}));
    let end = o.data["end"].as_f64().unwrap() + 0.1;
    let xs: Vec<f64> = (0..3).map(|k| cx(&rect(&s, &format!("sc_L{k}"), end).unwrap())).collect();
    let pan = cx(&rect(&s, "sc_Ldish", end).unwrap());
    let mean = xs.iter().sum::<f64>() / 3.0;
    assert!((mean - pan).abs() < 3.0, "remaining weights centred at {mean}, pan at {pan}");
    assert!(rect(&s, "sc_L4", end).is_none());
}

#[test]
fn balance_scale_tilts_visibly_for_a_difference_of_one() {
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": [8], "right": [9], "id": "sc"}));
    let e = prayog_core::expr::Expr::parse(o.data["tilt_expr"].as_str().unwrap()).unwrap();
    let a = e.eval(&[("sc_wl", 8.0), ("sc_wr", 9.0)]).unwrap();
    assert!(a >= 0.15, "8 vs 9 turns the beam only {a} rad");
    assert!(e.eval(&[("sc_wl", 9.0), ("sc_wr", 9.0)]).unwrap().abs() < 1e-9);
    assert!(e.eval(&[("sc_wl", 0.0), ("sc_wr", 50.0)]).unwrap() < 0.3, "the tilt saturates");
}

#[test]
fn balance_scale_group_splits_a_pan_into_equal_clusters() {
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": ["3x"], "right": [12], "id": "sc", "reveal": true,
        "steps": [{"group": {"side": "right", "into": 3}}, {"remove": {"left": "2x", "right": 8}}]}));
    assert!(s.typed().unwrap().validate().is_empty());
    // after the group step (0.8 s reveal, 0.9 s hold, 1 s to group) and before the removal
    let t_mid = 3.0;
    let xs: Vec<f64> = (0..12).map(|k| cx(&rect(&s, &format!("sc_R{k}"), t_mid).unwrap())).collect();
    let mut cols: Vec<i64> = xs.iter().map(|x| x.round() as i64).collect();
    cols.sort_unstable();
    cols.dedup();
    assert_eq!(cols.len(), 3, "three clusters in a column each: {cols:?}");
    // each group is the 4 consecutive items
    assert!((xs[0] - xs[3]).abs() < 1.0 && (xs[4] - xs[7]).abs() < 1.0 && (xs[0] - xs[4]).abs() > 20.0);
    // two of the groups leave, one stays; the scale ends level
    let end = o.data["end"].as_f64().unwrap() + 0.1;
    assert_eq!(o.data["level_at_end"], true);
    assert!(rect(&s, "sc_R0", end).is_some() && rect(&s, "sc_R5", end).is_none());
    // errors
    assert!(fail(&mut s, "balance_scale", json!({"left": [5], "right": [1], "steps": [{"group": {"side": "left", "into": 2}}]})).contains("equal groups"));
    assert!(fail(&mut s, "balance_scale", json!({"left": [4], "right": [1], "steps": [{"group": {"side": "up", "into": 2}}]})).contains("left"));
    assert!(fail(&mut s, "balance_scale", json!({"left": [4], "right": [1], "steps": [{"group": {"side": "left", "into": 2}}, {"add": {"left": 1}}]})).contains("split into groups"));
}

// ------------------------------------------------------------ function_box chaining

#[test]
fn function_box_chain_runs_machines_in_series() {
    let mut s = all_on();
    let o = run(&mut s, "function_box", json!({"id": "fm", "chain": [{"expression": "2*x"}, {"expression": "x+3"}], "inputs": ["4", "5"], "reveal": true}));
    assert!(s.typed().unwrap().validate().is_empty());
    assert_eq!(o.data["outputs"], json!(["11", "13"]));
    assert_eq!(o.data["stages"], json!([["4", "8", "11"], ["5", "10", "13"]]));
    for id in ["fm_box", "fm_box1", "fm_rule1", "fm_machine1", "fm_link1", "fm_mid0_0", "fm_mid1_0", "fm_out1"] {
        assert!(has(&s, id), "{id}");
    }
    assert_eq!(obj(&s, "fm_rule1")["tex"], "x+3");
    // the second machine is to the right of the first and both are inside the frame
    let (b0, b1) = (rect(&s, "fm_box", 60.0).unwrap(), rect(&s, "fm_box1", 60.0).unwrap());
    assert!(b1.x0 > b0.x1 && b1.x1 < 1280.0 && b0.x0 > 0.0);
    // the intermediate value is on screen between the machines at some moment
    let cp = Compiled::new(s.typed().unwrap());
    let end = o.data["end"].as_f64().unwrap();
    let seen = (0..(end * 20.0) as i32).any(|i| placed_at(&cp, i as f64 / 20.0).iter().any(|p| p.id.starts_with("fm_mid0_0") && p.opacity > 0.5));
    assert!(seen, "the first input's intermediate value never shows");
    // an explicit output on one machine feeds the next
    let o = run(&mut s, "function_box", json!({"id": "g", "chain": [{"outputs": ["2a"], "rule": "\\times 2"}, {"outputs": ["2a+1"], "rule": "+1"}], "inputs": ["a"]}));
    assert_eq!(o.data["outputs"], json!(["2a+1"]));
    assert!(fail(&mut s, "function_box", json!({"chain": [{"expression": "x"}], "expression": "x"})).contains("not both"));
    assert!(fail(&mut s, "function_box", json!({"chain": []})).contains("1 to 5"));
    assert!(fail(&mut s, "function_box", json!({"chain": [{"outputs": ["b"]}, {"expression": "x+1"}], "inputs": ["a"]})).contains("not a number"));
}

#[test]
fn function_box_outputs_leave_when_the_next_input_enters_unless_kept() {
    let mut s = all_on();
    let o = run(&mut s, "function_box", json!({"id": "fm", "expression": "x+1", "inputs": ["1", "2"], "reveal": true}));
    let end = o.data["end"].as_f64().unwrap() - 0.1;
    assert!(rect(&s, "fm_out0", end).is_none(), "the first output must be gone at the end");
    assert!(rect(&s, "fm_out1", end).is_some());
    // the old output is already fading while the second input fades in
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    let fo = tl.iter().find(|a| a["target"] == "fm_out0" && a["action"] == "fade_out").unwrap()["start"].as_f64().unwrap();
    let fi = tl.iter().find(|a| a["target"] == "fm_in1" && a["action"] == "fade_in").unwrap()["start"].as_f64().unwrap();
    assert!((fo - fi).abs() < 1e-6);
    let o = run(&mut s, "function_box", json!({"id": "kp", "expression": "x+1", "inputs": ["1", "2"], "reveal": true, "keep_outputs": true}));
    let end = o.data["end"].as_f64().unwrap() - 0.1;
    let (a, b) = (rect(&s, "kp_out0", end).unwrap(), rect(&s, "kp_out1", end).unwrap());
    assert!(cx(&a) > cx(&b) + 40.0, "kept outputs stand side by side");
}

#[test]
fn function_box_after_follows_an_earlier_machine() {
    let mut s = all_on();
    run(&mut s, "function_box", json!({"id": "m1", "expression": "2*x", "inputs": ["3", "4"], "reveal": true}));
    let o = run(&mut s, "function_box", json!({"id": "m2", "after": "m1", "expression": "x+1", "reveal": true}));
    assert_eq!(o.data["inputs"], json!(["6", "8"]));
    assert_eq!(o.data["outputs"], json!(["7", "9"]));
    let (a, b) = (rect(&s, "m1_box", 90.0).unwrap(), rect(&s, "m2_box", 90.0).unwrap());
    assert!(b.y0 >= a.y1, "the second machine sits below the first");
    assert!(b.y1 <= 720.0, "and inside the frame");
    // the second starts after the first has finished
    let t1 = s.scene()["timeline"].as_array().unwrap().iter().filter(|x| x["target"].as_str().is_some_and(|t| t.starts_with("m1"))).map(|x| x["start"].as_f64().unwrap() + x["duration"].as_f64().unwrap()).fold(0.0, f64::max);
    let t2 = s.scene()["timeline"].as_array().unwrap().iter().filter(|x| x["target"].as_str().is_some_and(|t| t.starts_with("m2"))).map(|x| x["start"].as_f64().unwrap()).fold(f64::MAX, f64::min);
    assert!(t2 >= t1 - 1e-6);
    assert!(fail(&mut s, "function_box", json!({"after": "nothing", "expression": "x"})).contains("not a function_box"));
}

#[test]
fn function_box_unanimated_shows_a_column_of_pairs() {
    let mut s = all_on();
    run(&mut s, "function_box", json!({"id": "fm", "expression": "x+1", "inputs": ["1", "2"], "animate": false, "reveal": true}));
    let (a, b) = (rect(&s, "fm_in0", 5.0).unwrap(), rect(&s, "fm_in1", 5.0).unwrap());
    assert!((a.y0 - b.y0).abs() > 40.0, "inputs must not overlap");
}

// ------------------------------------------------------------ lint

#[test]
fn bigger_figures_lint_clean() {
    for (tool, args) in [
        ("function_box", json!({"chain": [{"expression": "2*x"}, {"expression": "x+3"}], "inputs": ["4", "5"], "reveal": true})),
        ("function_box", json!({"expression": "2*x+1", "inputs": ["3", "-2"], "reveal": true, "keep_outputs": true})),
        ("balance_scale", json!({"left": ["3x"], "right": [12], "reveal": true, "steps": [{"group": {"side": "right", "into": 3}}, {"remove": {"left": "2x", "right": 8}}]})),
        ("balance_scale", json!({"left": [20], "right": [19], "reveal": true})),
    ] {
        let mut s = all_on();
        run(&mut s, "text_title", json!({"text": "A figure", "reveal": true}));
        run(&mut s, tool, args);
        lint_clean(&mut s);
    }
}
