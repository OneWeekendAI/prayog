//! P6: lesson_storyboard (rollback, validation, composition), lesson_autofix, lesson_retime, WebVTT.
use lemma_tools::registry::{find_tool, registry};
use lemma_tools::scene::{action_kind, action_span, action_target, arr, find_object, is_reveal};
use lemma_tools::tools::output::{cues, vtt};
use lemma_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = lemma_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}

fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}

fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}

fn lint(s: &mut Session) -> Value {
    run(s, "lint_scene", json!({})).data
}

/// The tangent-steps beat: axes, a parabola, a moving point and its tangent, all from tier-1 tools.
fn tangent_steps() -> Value {
    json!([
        {"tool": "var_add", "args": {"name": "tx", "value": -2}},
        {"tool": "layout_axes", "args": {"id": "tax", "x_range": [-3, 3, 1], "y_range": [-1, 9, 1], "rect": [380, 150, 520, 400], "reveal": true}},
        {"tool": "graph_function", "args": {"on": "tax", "expr": "x^2", "id": "tpar", "reveal": true}},
        {"tool": "graph_point_on", "args": {"graph": "tpar", "x": "tx", "id": "tpt", "reveal": true}},
        {"tool": "graph_tangent", "args": {"graph": "tpar", "x": "tx", "length": 240, "id": "ttan", "reveal": true}},
        {"tool": "anim_tween_var", "args": {"var": "tx", "to": 2, "duration": 3}, "at": 3.7}
    ])
}

fn derivative_lesson() -> Value {
    json!({
        "title": "What is a derivative?",
        "beats": [
            {"caption": "The slope of a curve", "recipe": {"name": "derivative_slope"}},
            {"caption": "The tangent slides along the curve, and its slope changes.", "steps": tangent_steps()},
            {"caption": "Zooming in on a limit", "recipe": {"name": "limit_approach"}}
        ]
    })
}

// ------------------------------------------------------------ registry

#[test]
fn p6_counts_help_and_examples() {
    let n = |set: &str| registry().iter().filter(|t| t.toolset == set).count();
    assert_eq!((n("lesson"), n("output")), (3, 4));
    let mut s = all_on();
    for t in registry().iter().filter(|t| ["lesson", "output"].contains(&t.toolset)) {
        assert_eq!(t.tier, 5, "{} tier", t.name);
        let h = run(&mut s, "help", json!({"topic": t.name}));
        assert!(h.data["schema"].is_object(), "{} help has a schema", t.name);
        assert!(t.description.len() > 40, "{} has help text", t.name);
        let ex: Value = serde_json::from_str(t.example).unwrap();
        (t.check_args)(ex).unwrap_or_else(|e| panic!("{} example: {e}", t.name));
    }
    for t in ["export_png", "export_contact_sheet", "export_vtt", "export_video"] {
        assert!(find_tool(t).unwrap().run.is_none(), "{t} is run by the host");
    }
}

#[test]
fn lesson_module_never_writes_ir_directly() {
    let src = std::fs::read_to_string(format!("{}/src/tools/lesson.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for bad in ["objects_mut", "add_object(", "\"type\":", "timeline_mut", "trackers_mut", "s.edit("] {
        assert!(!code.contains(bad), "lesson.rs must only call lower-tier tools, but contains `{bad}`");
    }
}

// ------------------------------------------------------------ lesson_storyboard

#[test]
fn storyboard_builds_a_whole_lesson_from_lower_tiers() {
    let mut s = all_on();
    s.take_trace();
    let o = run(&mut s, "lesson_storyboard", derivative_lesson());
    let trace = s.take_trace();
    s.typed().unwrap();
    // only lower tiers, and the recipes and timeline_beat did the work
    for c in &trace {
        let (caller, callee) = (find_tool(&c.caller).unwrap(), find_tool(&c.callee).unwrap());
        assert!(callee.tier < caller.tier, "{} called {}", c.caller, c.callee);
    }
    for want in ["scene_new", "recipe_derivative_slope", "recipe_limit_approach", "timeline_beat", "text_list", "timeline_parallel"] {
        assert!(trace.iter().any(|c| c.callee == want), "storyboard should call {want}");
    }
    for id in &o.created {
        let var = s.scene()["trackers"].get(id).is_some();
        assert!(var || trace.iter().any(|c| c.created.contains(id)), "created `{id}` came from no nested tool");
    }
    // beats are in order and do not overlap
    let beats = o.data["beats"].as_array().unwrap();
    assert_eq!(beats.len(), 4, "3 beats + recap");
    assert_eq!(beats[3]["kind"], "recap");
    let mut prev = 0.0;
    for b in beats {
        let (st, en) = (b["start"].as_f64().unwrap(), b["end"].as_f64().unwrap());
        assert!(st >= prev - 1e-9 && en > st, "beat span {b}");
        prev = en;
    }
    assert!(o.data["duration"].as_f64().unwrap() > 30.0);
    // title card first, recap caption last
    assert!(find_object(s.scene(), "card_title").is_some() && find_object(s.scene(), "recap_list").is_some());
    let first_reveal = arr(s.scene(), "timeline").iter().filter(|a| is_reveal(a)).map(|a| (action_span(a).0, action_target(a).unwrap_or("").to_string())).fold((f64::MAX, String::new()), |a, b| if b.0 < a.0 { b } else { a });
    assert_eq!(first_reveal.1, "card_title");
    // the whole thing is ONE undo step
    run(&mut s, "undo", json!({}));
    assert!(arr(s.scene(), "objects").is_empty(), "undo removes the whole storyboard");
    assert!(!s.can_undo());
}

#[test]
fn recipe_groups_are_visible_during_their_beat_and_gone_after_it() {
    use lemma_core::{frame_compiled, Compiled, Item};
    let mut s = all_on();
    let o = run(&mut s, "lesson_storyboard", json!({"title": "Visible", "beats": [{"caption": "Pythagoras in one picture.", "recipe": {"name": "pythagoras"}}]}));
    let b = &o.data["beats"][0];
    let (st, en) = (b["start"].as_f64().unwrap(), b["end"].as_f64().unwrap());
    let cp = Compiled::new(s.typed().unwrap());
    let drawn = |t: f64| frame_compiled(&cp, t).iter().filter(|i| matches!(i, Item::Path { opacity, .. } if *opacity > 0.5)).count();
    assert!(drawn(en - 1.0) > 5, "the recipe's shapes are on screen near the end of their beat ({} paths)", drawn(en - 1.0));
    assert!(drawn(st + 0.2) <= drawn(en - 1.0), "and are built up during it");
    let after = en + 0.8;
    assert_eq!(drawn(after), 0, "everything has faded out right after the beat, before the recap shows");
}

#[test]
fn storyboard_then_autofix_is_lint_clean() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", derivative_lesson());
    let fix = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(fix.data["clean"], json!(true), "{}", fix.data);
    let l = lint(&mut s);
    assert_eq!(l["clean"], json!(true), "{}", l["issues"]);
}

#[test]
fn a_bad_step_rolls_back_the_whole_storyboard() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Keep me"}));
    run(&mut s, "text_add", json!({"text": "keep", "at": [100, 100], "id": "keep"}));
    let before = s.scene().clone();
    // the first beat builds a recipe; the second fails while RUNNING (the target does not exist)
    let e = fail(
        &mut s,
        "lesson_storyboard",
        json!({"title": "Doomed", "beats": [
            {"caption": "A fine recipe", "recipe": {"name": "pythagoras"}},
            {"caption": "A broken step", "steps": [{"tool": "anim_draw", "args": {"target": "no_such_object"}}]}
        ]}),
    );
    assert!(e.contains("beat 2") && e.contains("nothing was changed"), "{e}");
    assert_eq!(s.scene(), &before, "the scene is exactly as before");
    // history is untouched too: one undo goes back past text_add, not into a half-built lesson
    run(&mut s, "undo", json!({}));
    assert!(find_object(s.scene(), "keep").is_none() && s.scene()["title"] == "Keep me");
}

#[test]
fn storyboard_steps_are_validated_before_anything_runs() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Keep me"}));
    let before = s.scene().clone();
    let good = json!({"caption": "ok", "recipe": {"name": "pythagoras"}});
    let cases = [
        (json!({"caption": "x", "steps": [{"tool": "no_such_tool"}]}), "not a registered tool"),
        (json!({"caption": "x", "steps": [{"tool": "recipe_pythagoras"}]}), "tier 4"),
        (json!({"caption": "x", "steps": [{"tool": "anim_draw", "args": {"bogus": 1}}]}), "invalid arguments"),
        (json!({"caption": "x", "recipe": {"name": "no_such_recipe"}}), "no recipe"),
        (json!({"caption": "x", "recipe": {"name": "pythagoras", "args": {"a": "three"}}}), "invalid arguments"),
        (json!({"caption": "  "}), "caption is empty"),
    ];
    for (beat, want) in cases {
        let e = fail(&mut s, "lesson_storyboard", json!({"title": "T", "beats": [good.clone(), beat]}));
        assert!(e.contains(want) && e.contains("beat 2"), "wanted `{want}`: {e}");
        assert_eq!(s.scene(), &before, "validation happens before the scene is touched");
    }
    assert!(fail(&mut s, "lesson_storyboard", json!({"title": "T", "beats": []})).contains("1 to 12"));
    assert!(fail(&mut s, "lesson_storyboard", json!({"title": "T", "pace": 9, "beats": [good.clone()]})).contains("pace"));
    assert_eq!(s.scene(), &before);
}

#[test]
fn storyboard_works_in_portrait_and_a_caption_only_beat() {
    let mut s = all_on();
    let o = run(&mut s, "lesson_storyboard", json!({"title": "Portrait", "aspect": "9:16", "beats": [
        {"caption": "Pythagoras in one picture.", "recipe": {"name": "recipe_pythagoras"}},
        {"caption": "Only words here, no pictures."}
    ]}));
    assert_eq!(s.scene()["viewport"]["h"], 1280.0);
    assert_eq!(o.data["beats"][1]["kind"], "caption");
    // recipe captions do not wrap, so a few overflow a 720-wide canvas; nothing else may be wrong
    let l = lint(&mut s);
    let bad: Vec<&Value> = l["issues"].as_array().unwrap().iter().filter(|i| i["severity"] == "error" || i["code"] != "off_canvas").collect();
    assert!(bad.is_empty(), "{bad:?}");
}

// ------------------------------------------------------------ lesson_autofix

#[test]
fn autofix_separates_overlapping_labels_and_lengthens_a_short_caption() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Planted"}));
    run(&mut s, "text_add", json!({"text": "Label one", "at": [400, 300], "size": 30, "id": "l1"}));
    run(&mut s, "text_add", json!({"text": "Label two", "at": [420, 310], "size": 30, "id": "l2"}));
    run(&mut s, "anim_fade_in", json!({"target": "l1", "start": 0.0, "duration": 0.5}));
    run(&mut s, "anim_fade_in", json!({"target": "l2", "start": 0.0, "duration": 0.5}));
    // a long caption shown for only 0.6 s
    let text = "This caption has far too many words to be read in half a second.";
    run(&mut s, "text_caption", json!({"text": text, "id": "cap"}));
    run(&mut s, "anim_fade_in", json!({"target": "cap", "start": 1.0, "duration": 0.3}));
    run(&mut s, "anim_fade_out", json!({"target": "cap", "start": 1.6, "duration": 0.3}));
    run(&mut s, "text_add", json!({"text": "Later", "at": [640, 200], "size": 30, "id": "later"}));
    run(&mut s, "anim_fade_in", json!({"target": "later", "start": 5.0, "duration": 0.5}));

    let l = lint(&mut s);
    let codes: Vec<&str> = l["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"text_overlap") && codes.contains(&"caption_too_short"), "planted issues: {codes:?}");

    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(o.data["clean"], json!(true), "{}", o.data);
    let fixed: Vec<&str> = o.data["fixed"].as_array().unwrap().iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert!(fixed.contains(&"text_overlap") && fixed.contains(&"caption_too_short"), "{fixed:?}");
    assert_eq!(lint(&mut s)["clean"], json!(true));

    // the caption now lasts its reading time, and the later action moved with it
    let tl = arr(s.scene(), "timeline");
    let fade = tl.iter().find(|a| action_target(a) == Some("cap") && action_kind(a) == "fade_out").unwrap();
    let need = text.chars().count() as f64 / 15.0;
    assert!(action_span(fade).0 - 1.0 + 1e-6 >= need, "fade-out at {} for a {need:.1}s caption", action_span(fade).0);
    let later = tl.iter().find(|a| action_target(a) == Some("later")).unwrap();
    assert!(action_span(later).0 > 5.0, "later actions shifted with the lengthened beat");
    // one undo step
    run(&mut s, "undo", json!({}));
    assert_eq!(lint(&mut s)["clean"], json!(false));
}

#[test]
fn autofix_pulls_text_back_onto_the_canvas_and_reports_what_it_cannot_fix() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Edges"}));
    run(&mut s, "text_add", json!({"text": "Hanging off the left side", "at": [20, 300], "size": 30, "id": "edge"}));
    run(&mut s, "anim_fade_in", json!({"target": "edge", "start": 0.0}));
    run(&mut s, "text_add", json!({"text": "tiny", "at": [600, 400], "size": 10, "id": "small"}));
    run(&mut s, "anim_fade_in", json!({"target": "small", "start": 0.0}));
    run(&mut s, "text_add", json!({"text": "I am never shown", "at": [600, 500], "size": 30, "id": "ghost"}));
    let o = run(&mut s, "lesson_autofix", json!({}));
    let fixed: Vec<&str> = o.data["fixed"].as_array().unwrap().iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert!(fixed.contains(&"off_canvas") && fixed.contains(&"tiny_text"), "{fixed:?}");
    // nothing animates `ghost`, so it is reported with a reason instead of being guessed at
    let rem = o.data["remaining"].as_array().unwrap();
    assert_eq!(rem.len(), 1, "{rem:?}");
    assert_eq!(rem[0]["code"], "never_revealed");
    assert!(rem[0]["reason"].as_str().unwrap().contains("never shown"), "{}", rem[0]);
    assert_eq!(o.data["clean"], json!(false));
}

// ------------------------------------------------------------ lesson_retime

fn caption_span(s: &Session, id: &str) -> (f64, f64) {
    let tl = arr(s.scene(), "timeline");
    let a = tl.iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)).map(|a| action_span(a).0).fold(f64::MAX, f64::min);
    let b = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out").map(|a| action_span(a).0).fold(f64::MAX, f64::min);
    (a, b)
}

#[test]
fn retime_rescales_beat_durations_and_keeps_relative_timing() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Pace"}));
    run(&mut s, "text_add", json!({"text": "dot", "at": [300, 300], "id": "d"}));
    run(&mut s, "text_add", json!({"text": "dot2", "at": [500, 300], "id": "d2"}));
    let c1 = "Beat one is a short sentence.";
    let c2 = "Beat two is a rather longer sentence, so it needs more time to read out loud.";
    run(&mut s, "timeline_beat", json!({"caption": c1, "steps": [{"tool": "anim_fade_in", "args": {"target": "d", "duration": 0.5}, "at": 1.0}]}));
    run(&mut s, "timeline_beat", json!({"caption": c2, "steps": [{"tool": "anim_fade_in", "args": {"target": "d2", "duration": 0.5}, "at": 1.0}]}));
    let ids: Vec<String> = arr(s.scene(), "objects").iter().filter(|o| o.get("role").and_then(Value::as_str) == Some("caption")).map(|o| o["id"].as_str().unwrap().to_string()).collect();
    let before: Vec<(f64, f64)> = ids.iter().map(|i| caption_span(&s, i)).collect();
    let d2_before = arr(s.scene(), "timeline").iter().find(|a| action_target(a) == Some("d2")).map(|a| action_span(a)).unwrap();
    let rel_before = d2_before.0 - before[1].0;

    // slow reading: 7.5 chars/s
    let o = run(&mut s, "lesson_retime", json!({"chars_per_sec": 7.5}));
    s.typed().unwrap();
    for (i, id) in ids.iter().enumerate() {
        let (a, b) = caption_span(&s, id);
        let chars = [c1, c2][i].chars().count() as f64;
        let want = chars / 7.5 + 0.6;
        assert!(((b - a) - want).abs() < 0.05, "beat {i}: shown {:.2}s, wanted {want:.2}s", b - a);
        assert!(b - a > (before[i].1 - before[i].0), "slower pace lengthens beat {i}");
    }
    assert!(o.data["duration_after"].as_f64().unwrap() > o.data["duration_before"].as_f64().unwrap());
    // the step 1 s into beat 2 is still in proportion
    let (a2, b2) = caption_span(&s, &ids[1]);
    let d2 = arr(s.scene(), "timeline").iter().find(|a| action_target(a) == Some("d2")).map(|a| action_span(a)).unwrap();
    let factor = (b2 - a2) / (before[1].1 - before[1].0);
    assert!(((d2.0 - a2) - rel_before * factor).abs() < 0.02, "relative timing kept: {} vs {}", d2.0 - a2, rel_before * factor);
    assert!(((d2.1 - d2.0) - 0.5 * factor).abs() < 0.02, "action durations scale too");
    // beat 2 starts after beat 1 ends, as before
    assert!(caption_span(&s, &ids[1]).0 > caption_span(&s, &ids[0]).1);

    // the same pace again changes nothing; wpm 150 is 15 chars/s
    let again = run(&mut s, "lesson_retime", json!({"chars_per_sec": 7.5}));
    assert_eq!(again.data["actions_moved"], json!(0), "retime is idempotent");
    let fast = run(&mut s, "lesson_retime", json!({"wpm": 300}));
    assert_eq!(fast.data["chars_per_sec"], json!(30.0));
    assert!(fast.data["duration_after"].as_f64().unwrap() < fast.data["duration_before"].as_f64().unwrap());
}

#[test]
fn retime_errors_are_plain() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    assert!(fail(&mut s, "lesson_retime", json!({})).contains("chars_per_sec"));
    assert!(fail(&mut s, "lesson_retime", json!({"wpm": 100, "chars_per_sec": 10})).contains("not both"));
    assert!(fail(&mut s, "lesson_retime", json!({"wpm": 5})).contains("between 30 and 400"));
    assert!(fail(&mut s, "lesson_retime", json!({"wpm": 150})).contains("no captioned beats"));
}

// ------------------------------------------------------------ export_vtt (pure part)

#[test]
fn vtt_has_one_cue_per_caption() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", derivative_lesson());
    let c = cues(s.scene());
    assert!(c.len() >= 8, "{} cues", c.len());
    for w in c.windows(2) {
        assert!(w[0].0 <= w[1].0 && w[0].1 > w[0].0);
    }
    let v = vtt(s.scene());
    assert!(v.starts_with("WEBVTT\n\n1\n00:00:"), "{}", &v[..40]);
    assert!(v.contains(" --> ") && v.contains("Recap: What is a derivative?"));
}
