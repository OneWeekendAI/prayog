//! Q3a: lesson_storyboard steps accept creators, rearrange and the new primitives; their actions sit inside the beat.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}

fn lesson() -> Value {
    json!({
        "title": "Q3a lesson", "recap": false,
        "beats": [
            {"id": "cut", "caption": "Cut the strip into two pieces and slide them together.", "steps": [
                {"tool": "shape_rect", "args": {"id": "pa", "at": [300, 300], "width": 120, "height": 80, "reveal": true}},
                {"tool": "shape_rect", "args": {"id": "pb", "at": [500, 300], "width": 120, "height": 80, "reveal": true}},
                {"tool": "rearrange", "args": {"pieces": ["pa", "pb"], "layout": "row", "at": [640, 400]}, "at": 1.5}
            ]},
            {"id": "mach", "caption": "A function machine doubles and adds one.", "steps": [
                {"tool": "function_box", "args": {"id": "fm", "expression": "2*x+1", "inputs": ["3"], "reveal": true}}
            ]},
            {"id": "bal", "caption": "Take three off both sides and the scale stays level.", "steps": [
                {"tool": "balance_scale", "args": {"id": "sc", "left": ["x", 3], "right": [7], "steps": [{"remove": {"both": 3}}], "reveal": true}}
            ]},
            {"id": "mat", "caption": "A matrix moves every grid line.", "steps": [
                {"tool": "layout_axes", "args": {"id": "ax", "x_range": [-3, 3, 1], "y_range": [-3, 3, 1], "rect": [340, 160, 600, 400]}},
                {"tool": "text_math", "args": {"id": "tm", "tex": "A=\\begin{pmatrix}2&0\\\\0&1\\end{pmatrix}", "at": [640, 120], "reveal": true}},
                {"tool": "grid_transform", "args": {"id": "gt", "axes": "ax", "matrix": [[2, 0], [0, 1]], "reveal": true}}
            ]}
        ]
    })
}

/// (start, end) of the beat from the caption's own fade in / fade out.
fn beat_span(s: &Session, id: &str) -> (f64, f64) {
    let rows: Vec<&Value> = s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["target"] == format!("{id}_caption")).collect();
    let st = rows.iter().map(|a| a["start"].as_f64().unwrap()).fold(f64::MAX, f64::min);
    let en = rows.iter().map(|a| a["start"].as_f64().unwrap() + a["duration"].as_f64().unwrap()).fold(0.0, f64::max);
    (st, en)
}
fn tagged(s: &Session, id: &str) -> Vec<Value> {
    s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["tags"].as_array().is_some_and(|t| t.iter().any(|x| x == id))).cloned().collect()
}
fn inside(s: &Session, id: &str) {
    inside_by(s, id, 1e-6, 0.0)
}
fn inside_by(s: &Session, id: &str, tol: f64, end_slack: f64) {
    let (b0, b1) = beat_span(s, id);
    let acts = tagged(s, id);
    assert!(acts.len() > 2, "{id}: {} actions", acts.len());
    for a in &acts {
        let (t0, t1) = (a["start"].as_f64().unwrap(), a["start"].as_f64().unwrap() + a["duration"].as_f64().unwrap());
        assert!(t0 >= b0 - tol && t1 <= b1 + tol.max(end_slack), "{id}: action {a} outside the beat {b0}..{b1}");
    }
}
/// Start times of the tweens that anim_move made for `id` (action ids `move_<id>_x` / `_y`).
fn moves_of(s: &Session, id: &str) -> Vec<f64> {
    let p = format!("move_{id}");
    s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["id"].as_str().is_some_and(|i| i.starts_with(&p))).map(|a| a["start"].as_f64().unwrap()).collect()
}
fn actions_on(s: &Session, prefix: &str) -> Vec<Value> {
    s.scene()["timeline"].as_array().unwrap().iter().filter(|a| ["target", "tracker"].iter().any(|k| a[*k].as_str().is_some_and(|t| t.starts_with(prefix)))).cloned().collect()
}

#[test]
fn rearrange_in_a_step_moves_inside_the_beat() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [
        {"id": "cut", "caption": "Slide the pieces together into a row.", "steps": [
            {"tool": "shape_rect", "args": {"id": "pa", "at": [300, 300], "width": 120, "height": 80, "reveal": true}},
            {"tool": "shape_rect", "args": {"id": "pb", "at": [500, 300], "width": 120, "height": 80, "reveal": true}},
            {"tool": "rearrange", "args": {"pieces": ["pa", "pb"], "layout": "row", "at": [640, 400]}}
        ]}
    ]}));
    let (b0, _) = beat_span(&s, "cut");
    let moves: Vec<f64> = moves_of(&s, "pa");
    assert!(!moves.is_empty());
    assert!(moves.iter().all(|t| *t >= b0), "move starts {moves:?} before the beat start {b0}");
    inside(&s, "cut");
}

#[test]
fn storyboard_beats_with_creators_and_primitives_build_and_stay_inside_their_beats() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", lesson());
    for id in ["cut", "mach", "bal", "mat"] {
        inside(&s, id);
    }
    // the machine's own parts belong to its beat
    let (m0, _) = beat_span(&s, "mach");
    let fm: Vec<Value> = actions_on(&s, "fm").into_iter().filter(|a| a["action"] != "fade_out" || a["tags"].as_array().is_some_and(|t| t.iter().any(|x| x == "mach"))).collect();
    assert!(fm.len() > 2, "{fm:?}");
    for a in &fm {
        assert!(a["tags"].as_array().unwrap().iter().any(|t| t == "mach"), "{a}");
        assert!(a["start"].as_f64().unwrap() >= m0 - 1e-6, "{a}");
    }
    let (b0, _) = beat_span(&s, "bal");
    let w = actions_on(&s, "sc_w");
    assert!(!w.is_empty() && w.iter().all(|a| a["start"].as_f64().unwrap() >= b0 - 1e-6), "{w:?}");
    // the new objects exist and are revealed
    for id in ["pa", "fm", "sc", "tm", "gt"] {
        assert!(s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id), "{id}");
        assert!(actions_on(&s, id).iter().any(|a| a["action"] == "create" || a["action"] == "fade_in"), "{id} is never revealed");
    }
}

#[test]
fn retime_scales_the_step_actions_with_their_beat() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", lesson());
    let off = |s: &Session| {
        let (b0, b1) = beat_span(s, "cut");
        let m = moves_of(s, "pa").into_iter().fold(f64::MAX, f64::min);
        (m - b0, b1 - b0)
    };
    let (o0, l0) = off(&s);
    run(&mut s, "lesson_retime", json!({"wpm": 60}));
    let (o1, l1) = off(&s);
    assert!(l1 > l0 * 1.2, "beat did not stretch: {l0} -> {l1}");
    assert!(o1 > o0 * 1.2, "the rearrange did not scale with its beat: {o0} -> {o1}");
    for id in ["cut", "mach", "bal", "mat"] {
        // after the retime every action still starts inside its beat (lesson_retime's dead-time pass may trim a trailing
        // anim_wait's end past the caption's fade, which is not about steps)
        inside_by(&s, id, 1e-6, 1.0);
    }
}

#[test]
fn lesson_scene_output_and_recipe_tools_are_still_rejected() {
    let mut s = all_on();
    for (tool, args) in [
        ("lesson_autofix", json!({})),
        ("lesson_retime", json!({"wpm": 130})),
        ("export_png", json!({})),
        ("scene_new", json!({"title": "x"})),
        ("scene_save", json!({})),
        ("help", json!({})),
        ("toolsets_list", json!({})),
        ("recipe_pythagoras", json!({})),
        ("timeline_sequence", json!({"steps": []})),
    ] {
        let e = fail(&mut s, "lesson_storyboard", json!({"title": "T", "beats": [{"caption": "A caption.", "steps": [{"tool": tool, "args": args}]}]}));
        assert!(e.contains("cannot be a step"), "{tool}: {e}");
        let e = fail(&mut s, "timeline_beat", json!({"caption": "A caption.", "steps": [{"tool": tool, "args": args}]}));
        assert!(e.contains("cannot be a step"), "{tool}: {e}");
    }
}
