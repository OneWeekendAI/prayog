//! P6: lesson_storyboard (rollback, validation, composition), lesson_autofix, lesson_retime, WebVTT.
use prayog_tools::registry::{find_tool, registry};
use prayog_tools::scene::{action_kind, action_span, action_target, arr, find_object, is_reveal};
use prayog_tools::tools::output::{cues, vtt};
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
    assert_eq!((n("lesson"), n("output")), (3, 8));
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
    let dir = format!("{}/src/tools/lesson", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")).collect();
    files.sort();
    let src: String = files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect::<Vec<_>>().join("\n");
    let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for bad in ["objects_mut", "add_object(", "\"type\":", "timeline_mut", "trackers_mut", "s.edit("] {
        assert!(!code.contains(bad), "the lesson module must only call lower-tier tools, but contains `{bad}`");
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
    use prayog_core::{frame_compiled, Compiled, Item};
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
    let d2_before = arr(s.scene(), "timeline").iter().find(|a| action_target(a) == Some("d2")).map(action_span).unwrap();
    let rel_before = d2_before.0 - before[1].0;

    // slow reading: 7.5 chars/s
    let o = run(&mut s, "lesson_retime", json!({"chars_per_sec": 7.5}));
    s.typed().unwrap();
    for (i, id) in ids.iter().enumerate() {
        let (a, b) = caption_span(&s, id);
        let chars = [c1, c2][i].chars().count() as f64;
        let want = chars / 7.5 + 0.6;
        // Retime also closes the dead time its slower pace would leave (nothing moves while a caption is held), by the lint's
        // reading rule of 15 chars/s: so a caption is shown for at least that reading time and at most the requested hold.
        assert!(b - a <= want + 0.05, "beat {i}: shown {:.2}s, more than the requested {want:.2}s", b - a);
        assert!(b - a >= chars / 15.0, "beat {i}: shown {:.2}s, less than its reading time", b - a);
        assert!(b - a > (before[i].1 - before[i].0) - 0.05, "slower pace does not shorten beat {i}");
    }
    assert!(prayog_tools::tools::lint::dead_gaps(s.scene()).is_empty(), "no dead time left behind");
    assert!(o.data["duration_after"].as_f64().unwrap() > o.data["duration_before"].as_f64().unwrap());
    // the step 1 s into beat 2 is still in proportion
    let a2 = caption_span(&s, &ids[1]).0;
    let d2 = arr(s.scene(), "timeline").iter().find(|a| action_target(a) == Some("d2")).map(action_span).unwrap();
    // the pace factor the step was scaled by is the requested one (the hold after the step may then be trimmed)
    let factor = (c2.chars().count() as f64 / 7.5 + 0.6) / (before[1].1 - before[1].0);
    assert!(((d2.0 - a2) - rel_before * factor).abs() < 0.02, "relative timing kept: {} vs {}", d2.0 - a2, rel_before * factor);
    assert!(((d2.1 - d2.0) - 0.5 * factor).abs() < 0.02, "action durations scale too");
    // beat 2 starts after beat 1 ends, as before
    assert!(caption_span(&s, &ids[1]).0 > caption_span(&s, &ids[0]).1);

    // the same pace again changes nothing; wpm 150 is 15 chars/s
    // Below the lint's reading rate (15 chars/s) a silent hold is trimmed back to its reading time (see above), so a slower pace
    // cannot be a fixed point: that holds from the lint's own pace upwards.
    run(&mut s, "lesson_retime", json!({"chars_per_sec": 15}));
    let again = run(&mut s, "lesson_retime", json!({"chars_per_sec": 15}));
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

// ------------------------------------------------------------ wrapping, beat titles, transitions, recap

use prayog_core::{frame_compiled, Compiled, Item};

/// Ids of the objects that are only chrome: axes frames and titles.
fn is_chrome(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| o["type"] == "axes" || o.get("role").and_then(Value::as_str) == Some("title"))
}

/// Longest run (seconds, 0.05 s steps from `from`) with axes visible and nothing but axes and titles.
fn longest_bare_axes(s: &Session, from: f64, to: f64) -> f64 {
    let cp = Compiled::new(s.typed().unwrap());
    let (mut best, mut cur, mut t) = (0.0f64, 0.0f64, from);
    while t < to {
        let items = frame_compiled(&cp, t);
        let vis: Vec<&str> = items
            .iter()
            .filter_map(|i| match i {
                Item::Path { id, opacity, .. } | Item::Circle { id, opacity, .. } | Item::Text { id, opacity, .. } if *opacity > 0.05 && !id.is_empty() => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let axes = vis.iter().any(|id| find_object(s.scene(), id).is_some_and(|o| o["type"] == "axes"));
        let content = vis.iter().any(|id| !is_chrome(s.scene(), id) && find_object(s.scene(), id).is_some_and(|o| o.get("role").and_then(Value::as_str) != Some("caption")));
        if axes && !content {
            cur += 0.05;
            best = best.max(cur);
        } else {
            cur = 0.0;
        }
        t += 0.05;
    }
    best
}

#[test]
fn text_max_width_wraps_in_the_engine() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Wrap"}));
    let long = "The slope of the tangent line changes as the point moves along the curve";
    run(&mut s, "text_add", json!({"text": long, "at": [360, 100], "size": 28, "max_width": 300, "id": "w"}));
    run(&mut s, "anim_fade_in", json!({"target": "w", "start": 0, "duration": 0.1}));
    assert!(fail(&mut s, "text_add", json!({"text": "x", "at": [1, 1], "max_width": 5})).contains("max_width"));
    let cp = Compiled::new(s.typed().unwrap());
    let lines: Vec<(String, f32)> = frame_compiled(&cp, 1.0).into_iter().filter_map(|i| if let Item::Text { text, pos, .. } = i { Some((text, pos[1])) } else { None }).collect();
    assert_eq!(lines.len(), 4, "{lines:?}");
    for (k, (t, y)) in lines.iter().enumerate() {
        assert!(prayog_core::text::text_width(t, 28.0) <= 300.01);
        assert!((y - (100.0 + 35.0 * k as f32)).abs() < 1e-3);
    }
    // the box lint and layout use covers every wrapped line
    let b = prayog_tools::geometry::object_boxes(s.scene()).unwrap();
    let r = b["w"];
    assert!(r.y1 - r.y0 > 3.0 * 35.0, "box height {}", r.y1 - r.y0);
    // captions wrap by default and the last line stays at the bottom margin
    run(&mut s, "text_caption", json!({"text": long.repeat(2), "id": "cap2"}));
    let c = prayog_tools::geometry::object_boxes(s.scene()).unwrap()["cap2"];
    assert!(c.y1 <= 720.0 - 30.0 && c.y0 < 720.0 - 60.0, "{c:?}");
}

#[test]
fn near_empty_frame_lint_fires_and_exempts_the_first_second() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Empty"}));
    run(&mut s, "text_title", json!({"text": "Just a title"}));
    run(&mut s, "anim_fade_in", json!({"target": "title", "start": 0.0, "duration": 0.5}));
    run(&mut s, "text_add", json!({"text": "finally content", "at": [640, 360], "id": "c"}));
    run(&mut s, "anim_fade_in", json!({"target": "c", "start": 6.0, "duration": 0.5}));
    let l = lint(&mut s);
    let near: Vec<&Value> = l["issues"].as_array().unwrap().iter().filter(|i| i["code"] == "near_empty_frame").collect();
    assert_eq!(near.len(), 1, "{l}");
    assert!(near[0]["message"].as_str().unwrap().contains("from 1.0s to 6"), "{}", near[0]);
    // 1.5 s of nothing right at the start is exempt; later content ends the span
    run(&mut s, "scene_new", json!({"title": "Late"}));
    run(&mut s, "text_add", json!({"text": "hello", "at": [640, 360], "id": "h"}));
    run(&mut s, "anim_fade_in", json!({"target": "h", "start": 0.0, "duration": 0.3}));
    run(&mut s, "text_add", json!({"text": "again", "at": [640, 200], "id": "g"}));
    run(&mut s, "anim_fade_in", json!({"target": "g", "start": 1.0, "duration": 0.3}));
    assert!(!lint(&mut s)["issues"].as_array().unwrap().iter().any(|i| i["code"] == "near_empty_frame"));
}

#[test]
fn every_storyboard_beat_has_a_title_and_no_near_empty_spans() {
    let mut s = all_on();
    let o = run(&mut s, "lesson_storyboard", derivative_lesson());
    let n = o.data["beats"].as_array().unwrap().len() - 1;
    assert_eq!(n, 3);
    for k in 1..=n {
        let t = find_object(s.scene(), &format!("l{k}_title")).unwrap_or_else(|| panic!("beat {k} has no title"));
        assert_eq!(t["role"], "title", "beat {k}");
        let revealed = arr(s.scene(), "timeline").iter().any(|a| action_target(a) == Some(&format!("l{k}_title")) && is_reveal(a));
        assert!(revealed, "beat {k}'s title is revealed");
        let b = &o.data["beats"][k - 1];
        assert!(!b["title"].as_str().unwrap().is_empty());
    }
    let l = lint(&mut s);
    assert!(!l["issues"].as_array().unwrap().iter().any(|i| i["code"] == "near_empty_frame"), "{l}");
    // finer than the lint: after the title card nothing is empty for even 0.7 s, and at every beat boundary old and new overlap
    let cp = Compiled::new(s.typed().unwrap());
    let dur = s.scene()["duration"].as_f64().unwrap();
    let card_end = o.data["beats"][0]["start"].as_f64().unwrap();
    let (mut empty, mut worst, mut t) = (0.0f64, 0.0f64, card_end + 0.3);
    while t < dur - 0.6 {
        let any = frame_compiled(&cp, t).iter().any(|i| matches!(i, Item::Path { opacity, .. } | Item::Circle { opacity, .. } | Item::Text { opacity, .. } if *opacity > 0.05));
        if any { empty = 0.0 } else { empty += 0.05; worst = worst.max(empty) }
        t += 0.05;
    }
    assert!(worst < 0.15, "a blank frame run of {worst:.2}s between beats");
    let beats = o.data["beats"].as_array().unwrap();
    for b in &beats[..n] {
        // the content of a beat is still fading out when the next beat has begun
        let end = b["end"].as_f64().unwrap();
        let outs: Vec<f64> = arr(s.scene(), "timeline").iter().filter(|a| action_kind(a) == "fade_out" && (action_span(a).0 - end).abs() < 0.6).map(|a| action_span(a).1).collect();
        assert!(outs.iter().any(|e| *e > end + 0.05), "beat ending at {end}: fade-outs end at {outs:?}");
    }
}

#[test]
fn recipes_do_not_show_bare_axes_for_long() {
    for name in ["derivative_slope", "pythagoras", "unit_circle", "riemann_convergence", "function_transform", "vector_addition", "number_line_arithmetic", "fraction_compare", "linear_equation", "angle_sum_triangle", "limit_approach", "area_of_circle"] {
        let mut s = all_on();
        run(&mut s, "scene_new", json!({"title": name}));
        run(&mut s, &format!("recipe_{name}"), json!({}));
        let dur = s.scene()["duration"].as_f64().unwrap();
        let bare = longest_bare_axes(&s, 0.0, dur);
        assert!(bare <= 0.55, "{name}: axes stand bare for {bare:.2}s");
    }
}

#[test]
fn recap_lasts_reading_time_plus_a_short_tail_and_reveals_item_by_item() {
    let mut s = all_on();
    let o = run(&mut s, "lesson_storyboard", derivative_lesson());
    let recap = o.data["beats"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(recap["kind"], "recap");
    let reading: f64 = ["The slope of a curve", "The tangent slides along the curve, and its slope changes.", "Zooming in on a limit"].iter().map(|c| (c.chars().count() as f64 / 15.0).max(1.0)).sum();
    assert!((recap["reading_time"].as_f64().unwrap() - reading).abs() < 0.01);
    let d = recap["duration"].as_f64().unwrap();
    assert!(d >= reading + 1.5 - 1e-6 && d <= reading + 1.5 + 0.15, "recap shows for {d:.2}s, reading time {reading:.2}s");
    // items appear one after another, each at least its reading time apart; the last stays for its reading time
    let st = recap["start"].as_f64().unwrap();
    let tl = arr(s.scene(), "timeline");
    let at: Vec<f64> = (0..3).map(|k| tl.iter().filter(|a| action_target(a) == Some(&format!("recap_list_i{k}")) && is_reveal(a)).map(|a| action_span(a).0).fold(f64::MAX, f64::min)).collect();
    assert!(at[0] > st && at[1] > at[0] + 1.0 && at[2] > at[1] + 1.0, "{at:?}");
    let fade = tl.iter().filter(|a| action_target(a) == Some("recap_head") || action_kind(a) == "fade_out").map(|a| action_span(a).0).filter(|t| *t > at[2]).fold(f64::MAX, f64::min);
    assert!(fade - at[2] >= 21.0 / 15.0 - 1e-6, "last item readable for {:.2}s", fade - at[2]);
    // the whole lesson ends right after the recap (caption fade 0.4 s + the scene's 1 s hold), no long empty tail
    let dur = s.scene()["duration"].as_f64().unwrap();
    assert!(dur - (st + d) < 1.6, "scene ends {:.2}s after the recap", dur - (st + d));
}

#[test]
fn portrait_storyboard_with_long_text_has_no_overflow_after_autofix() {
    let mut s = all_on();
    let mut portrait_steps = tangent_steps();
    portrait_steps[1]["args"]["rect"] = json!([100, 420, 520, 400]);
    run(
        &mut s,
        "lesson_storyboard",
        json!({"title": "A rather long lesson title about derivatives and tangents", "aspect": "9:16", "beats": [
            {"caption": "The derivative of a function at a point is the slope of the tangent line to its graph there.", "recipe": {"name": "derivative_slope"}},
            {"caption": "Watch the tangent slide along the parabola while its slope changes from negative to positive.", "steps": portrait_steps},
            {"caption": "Zooming in on a limit shows the values approaching a single number from both sides.", "recipe": {"name": "limit_approach"}},
            {"caption": "Only words here, but a lot of them, so that the caption has to wrap onto several lines."}
        ]}),
    );
    let o = run(&mut s, "lesson_autofix", json!({}));
    let l = lint(&mut s);
    let overflow: Vec<&Value> = l["issues"].as_array().unwrap().iter().filter(|i| i["code"] == "off_canvas").collect();
    assert!(overflow.is_empty(), "overflow left: {overflow:?}; fixed: {}", o.data["fixed"]);
    assert_eq!(l["clean"], json!(true), "{}", l["issues"]);
    // no text on the canvas is wider than the canvas
    let b = prayog_tools::geometry::object_boxes(s.scene()).unwrap();
    for (id, r) in b {
        if find_object(s.scene(), &id).is_some_and(|o| o["type"] == "text") {
            assert!(r.x0 >= -2.0 && r.x1 <= 722.0, "{id} spans {:.0}..{:.0}", r.x0, r.x1);
        }
    }
}

#[test]
fn autofix_wraps_wide_text_before_moving_it() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Wide"}));
    run(&mut s, "text_add", json!({"text": "This sentence is much too wide to fit on one line of the canvas at this size, even once shrunk to its floor, so it must wrap onto several lines.", "at": [640, 300], "size": 40, "id": "wide"}));
    run(&mut s, "anim_fade_in", json!({"target": "wide", "start": 0.0}));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(o.data["clean"], json!(true), "{}", o.data);
    let t = find_object(s.scene(), "wide").unwrap();
    assert!(t["max_width"].as_f64().unwrap() <= 1268.0, "{t}");
    assert!(t.get("transform").is_none(), "wrapped, not moved: {t}");
    // wrapped text that is still too wide gets a smaller max_width
    run(&mut s, "object_set", json!({"id": "wide", "fields": {"max_width": 1500, "pos": [100, 300], "align": "left"}}));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(o.data["clean"], json!(true), "{}", o.data);
    assert!(find_object(s.scene(), "wide").unwrap()["max_width"].as_f64().unwrap() < 1200.0);
}
