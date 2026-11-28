//! Voice-over data: TeX to speech, beat narration text, audio durations and retiming that respects them.
use prayog_core::Scene;
use prayog_tools::scene::{action_span, action_target, arr};
use prayog_tools::tools::narration::{beats, tex_to_speech, PAD};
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

#[test]
fn tex_to_speech_common_tokens() {
    assert_eq!(tex_to_speech("The slope is $\\frac{a}{b}$."), "The slope is a over b.");
    assert_eq!(tex_to_speech("Take $x^2$ and $y^3$"), "Take x squared and y cubed");
    assert_eq!(tex_to_speech("Area is $\\pi r^2$"), "Area is pi r squared");
    assert_eq!(tex_to_speech("so $a + b = c$"), "so a plus b equals c");
    assert_eq!(tex_to_speech("$2^{n}$"), "2 to the n");
    assert_eq!(tex_to_speech("$x_{1} - 1$"), "x sub 1 minus 1");
    assert_eq!(tex_to_speech("$\\sqrt{x}$"), "square root of x");
    assert_eq!(tex_to_speech("$\\frac{n(n+1)}{2}$"), "n n plus 1 over 2");
    assert_eq!(tex_to_speech("$\\frac{1}{\\sqrt{2}}$"), "1 over square root of 2");
    assert_eq!(tex_to_speech("$\\theta \\leq \\pi$"), "theta less than or equal to pi");
    assert_eq!(tex_to_speech("$\\id{a}{x}+1$"), "x plus 1");
    assert_eq!(tex_to_speech("$\\text{area}=\\pi r^2$"), "area equals pi r squared");
    // text outside math is untouched, escaped dollars are literal, empty input is empty
    assert_eq!(tex_to_speech("It costs \\$5 or 3^2"), "It costs $5 or 3^2");
    assert_eq!(tex_to_speech(""), "");
}

fn scene_with_beats() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "N"}));
    run(&mut s, "timeline_beat", json!({"caption": "Short one.", "id": "a"}));
    run(&mut s, "timeline_beat", json!({"caption": "Second beat with $x^2$.", "narration": "Second beat with x squared, spoken differently.", "id": "b"}));
    run(&mut s, "timeline_beat", json!({"caption": "Third.", "id": "c"}));
    s
}

fn shown(s: &Session, cap: &str) -> (f64, f64) {
    let sc = s.scene();
    let tl = arr(sc, "timeline");
    let st = tl.iter().filter(|a| action_target(a) == Some(cap) && a["action"] == "fade_in").map(|a| action_span(a).0).fold(f64::MAX, f64::min);
    let en = tl.iter().filter(|a| action_target(a) == Some(cap) && a["action"] == "fade_out").map(|a| action_span(a).0).fold(f64::MAX, f64::min);
    (st, en)
}

#[test]
fn beat_narration_overrides_the_caption_and_old_scenes_still_parse() {
    let s = scene_with_beats();
    let b = beats(s.scene());
    assert_eq!(b.len(), 3);
    assert_eq!(b[0].text, "Short one.");
    assert_eq!(b[1].text, "Second beat with x squared, spoken differently.");
    assert!(b[1].duration.is_none());
    // the typed scene carries the override; a scene without the field parses and round-trips without it
    let sc = s.typed().unwrap();
    assert_eq!(sc.narration.len(), 1);
    let old = r#"{"version":"0.1","duration":1,"objects":[],"timeline":[]}"#;
    let parsed = Scene::from_json(old).unwrap();
    assert!(parsed.narration.is_empty());
    assert!(!serde_json::to_string(&parsed).unwrap().contains("narration"));
}

#[test]
fn durations_stretch_beats_to_their_audio_and_retime_never_shortens_below_it() {
    let mut s = scene_with_beats();
    let (a0, a1) = shown(&s, "a_caption");
    assert!(a1 - a0 < 2.0);
    let dur0 = s.scene()["duration"].as_f64().unwrap();
    run(&mut s, "narration_set", json!({"beats": [{"caption": "a_caption", "duration": 6.0}, {"caption": "b_caption", "duration": 0.5}, {"caption": "c_caption", "duration": 25.0}]}));
    for (cap, audio) in [("a_caption", 6.0), ("b_caption", 0.5), ("c_caption", 25.0)] {
        let (st, en) = shown(&s, cap);
        assert!(en - st + 1e-6 >= audio + PAD, "{cap}: shown {} < audio {audio} + pad", en - st);
    }
    assert!(s.scene()["duration"].as_f64().unwrap() > dur0 + 25.0, "scene grew");
    // a later plain retime (which shrinks beats to reading time) keeps every beat at least as long as its audio
    run(&mut s, "lesson_retime", json!({"wpm": 400}));
    for (cap, audio) in [("a_caption", 6.0), ("b_caption", 0.5), ("c_caption", 25.0)] {
        let (st, en) = shown(&s, cap);
        assert!(en - st + 1e-6 >= audio + PAD, "after retime {cap}: shown {} < audio {audio}", en - st);
    }
    // and the lint agrees: no caption is too short for its audio
    let lint = run(&mut s, "lint_scene", json!({}));
    assert!(!lint.data["issues"].as_array().unwrap().iter().any(|i| i["code"] == "caption_too_short"), "{}", lint.data["issues"]);
    // beats without audio stay free to shrink, with audio they hold
    assert!(call(&mut s, "narration_set", json!({"beats": [{"caption": "nope", "duration": 1.0}]})).is_err());
}

#[test]
fn vtt_cues_follow_the_narration_length() {
    let mut s = scene_with_beats();
    run(&mut s, "narration_set", json!({"beats": [{"caption": "a_caption", "duration": 3.0}]}));
    let (st, _) = shown(&s, "a_caption");
    let cues = prayog_tools::tools::output::cues(s.scene());
    let c = cues.iter().find(|c| c.2 == "Short one.").unwrap();
    assert!((c.0 - st).abs() < 1e-6 && c.1 <= st + 3.0 + PAD + 1e-6);
}

#[test]
fn storyboard_beats_take_a_narration_text() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "SB", "beats": [{"caption": "Pythagoras: $a^2+b^2=c^2$", "narration": "a squared plus b squared equals c squared"}, {"caption": "Done."}], "recap": false}));
    let b = beats(s.scene());
    assert!(b.iter().any(|x| x.text == "a squared plus b squared equals c squared"), "{b:?}");
    assert!(b.iter().any(|x| x.text == "Done."));
}
