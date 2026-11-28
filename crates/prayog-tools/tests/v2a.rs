//! V2a: `icon_add` / `icon_search`. No test here touches the network: a `MemIconHost` plays files, cache and Iconify.
use prayog_tools::icons::MemIconHost;
use prayog_tools::scene::find_object;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/icons");
fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{DIR}/{name}")).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn session(host: MemIconHost) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s.icons = Box::new(host);
    run(&mut s, "scene_new", json!({"title": "T"}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}

fn iconify() -> MemIconHost {
    let mut h = MemIconHost::default();
    h.responses.insert("https://api.iconify.design/lucide/heart.svg".into(), fixture("lucide-heart.svg"));
    h.responses.insert("https://api.iconify.design/lucide/hart.svg".into(), "404".into());
    h.responses.insert("https://api.iconify.design/collections?prefixes=lucide".into(), r#"{"lucide":{"name":"Lucide","license":{"title":"ISC","spdx":"ISC"}}}"#.into());
    h.responses.insert("https://api.iconify.design/collection?prefix=lucide".into(), r#"{"prefix":"lucide","uncategorized":["hammer","rocket"],"categories":{"Shapes":["heart","hard-drive"]}}"#.into());
    h.responses.insert("https://api.iconify.design/search?query=rocket&limit=3".into(), r#"{"icons":["lucide:rocket","tabler:rocket","mdi:rocket"],"total":9}"#.into());
    h
}

#[test]
fn svg_text_becomes_a_self_contained_icon_that_validates() {
    let mut s = session(MemIconHost::default());
    let o = run(&mut s, "icon_add", json!({"svg": fixture("lucide-heart.svg"), "at": [300, 200], "size": 120, "rotation": 90, "style": {"color": "bad"}, "id": "h"}));
    assert_eq!(o.created, vec!["h".to_string()]);
    let ob = find_object(s.scene(), "h").unwrap();
    assert_eq!(ob["type"], "icon");
    assert_eq!(ob["color"], "#ef5350");
    assert_eq!(ob["pos"], json!(["300", "200"]));
    assert_eq!(ob["size"], "120");
    assert_eq!(ob["paths"][0]["stroke"], "currentColor");
    assert_eq!(ob["paths"][0]["cap"], "round");
    assert!(ob["rotate"].as_str().unwrap().starts_with("1.5707"));
    assert!(ob.get("source").is_none());
    s.typed().unwrap();
}

#[test]
fn exactly_one_source_and_readable_errors() {
    let mut s = session(MemIconHost::default());
    assert!(fail(&mut s, "icon_add", json!({})).contains("exactly one of"));
    assert!(fail(&mut s, "icon_add", json!({"svg": "<svg/>", "name": "lucide:heart"})).contains("exactly one of"));
    assert!(fail(&mut s, "icon_add", json!({"name": "heart"})).contains("prefix:icon"));
    assert!(fail(&mut s, "icon_add", json!({"name": "../etc:passwd"})).contains("prefix:icon"));
    assert!(fail(&mut s, "icon_add", json!({"file": "notes.txt"})).contains("must be a .svg"));
    assert!(fail(&mut s, "icon_add", json!({"file": "missing.svg"})).contains("no such file"));
    assert!(fail(&mut s, "icon_add", json!({"svg": "hello"})).contains("not an SVG"));
    assert!(fail(&mut s, "icon_add", json!({"svg": "<svg xmlns=\"http://www.w3.org/2000/svg\"><text>x</text></svg>"})).contains("nothing drawable"));
    assert!(fail(&mut s, "icon_add", json!({"svg": fixture("lucide-heart.svg"), "size": -5})).contains("positive"));
    assert!(fail(&mut s, "icon_add", json!({"svg": fixture("lucide-heart.svg"), "size": "nope"})).contains("unknown variable"));
    assert!(s.scene()["objects"].as_array().unwrap().is_empty());
}

#[test]
fn file_source_records_where_it_came_from() {
    let mut h = MemIconHost::default();
    h.files.insert("art/rocket.svg".into(), fixture("lucide-rocket.svg"));
    let mut s = session(h);
    let o = run(&mut s, "icon_add", json!({"file": "art/rocket.svg", "id": "r"}));
    assert!(o.summary.contains("file:rocket.svg"), "{}", o.summary);
    let ob = find_object(s.scene(), "r").unwrap();
    assert_eq!(ob["source"], "file:rocket.svg");
    assert_eq!(ob["paths"].as_array().unwrap().len(), 3);
    // the default place is the middle of the canvas
    assert_eq!(ob["pos"], json!(["640", "360"]));
}

#[test]
fn iconify_name_is_fetched_once_cached_and_keeps_its_licence() {
    let h = iconify();
    let requests = h.requests.clone();
    let cache = h.cache.clone();
    let mut s = session(h);
    run(&mut s, "icon_add", json!({"name": "lucide:heart", "id": "a"}));
    let first: Vec<String> = requests.lock().unwrap().clone();
    assert_eq!(first.len(), 2, "{first:?}"); // the svg and the licence
    assert!(first[0].ends_with("/lucide/heart.svg"));
    let ob = find_object(s.scene(), "a").unwrap();
    assert_eq!(ob["source"], "lucide:heart");
    assert_eq!(ob["licence"], "ISC");
    assert!(cache.lock().unwrap().contains_key("lucide/heart.svg"));
    // the second use, even after the network is gone, comes from the cache
    run(&mut s, "icon_add", json!({"name": "lucide:heart", "id": "b"}));
    assert_eq!(requests.lock().unwrap().len(), 2, "no new request");
    assert_eq!(find_object(s.scene(), "b").unwrap()["licence"], "ISC");
    s.typed().unwrap();
}

#[test]
fn unknown_name_suggests_the_near_match_and_offline_points_to_svg_or_file() {
    let mut s = session(iconify());
    let e = fail(&mut s, "icon_add", json!({"name": "lucide:hart"}));
    assert!(e.contains("did you mean `lucide:heart`"), "{e}");
    let e = fail(&mut s, "icon_add", json!({"name": "tabler:rocket"}));
    assert!(e.contains("cache") && e.contains("`svg`") && e.contains("`file`") && e.contains("PRAYOG_ROOT"), "{e}");
    let e = fail(&mut session(MemIconHost::default()), "icon_add", json!({"name": "lucide:heart"}));
    assert!(e.contains("Offline?"), "{e}");
}

#[test]
fn icon_search_lists_names_and_explains_a_network_failure() {
    let mut s = session(iconify());
    let o = run(&mut s, "icon_search", json!({"query": "rocket", "limit": 3}));
    assert_eq!(o.data["icons"], json!(["lucide:rocket", "tabler:rocket", "mdi:rocket"]));
    assert!(o.summary.contains("lucide:rocket"));
    assert!(fail(&mut s, "icon_search", json!({"query": "  "})).contains("empty"));
    let e = fail(&mut session(MemIconHost::default()), "icon_search", json!({"query": "x"}));
    assert!(e.contains("Offline?") && e.contains("`svg`"), "{e}");
}

#[test]
fn creators_style_and_reveal_work_and_unsupported_style_is_flagged() {
    let mut s = session(MemIconHost::default());
    let o = run(&mut s, "icon_add", json!({"svg": fixture("tabler-star-filled.svg"), "id": "st", "reveal": true, "style": {"color": "accent", "preset": "extruded", "width": 4, "corner_radius": 6, "highlight": {"opacity": 0.5}}}));
    let w = o.warnings.join("\n");
    assert!(w.contains("style.width has no effect on a icon"), "{w}");
    assert!(w.contains("corner_radius") && w.contains("highlight"), "{w}");
    assert_eq!(find_object(s.scene(), "st").unwrap()["style"]["preset"], "extruded");
    assert_eq!(s.scene()["timeline"].as_array().unwrap().len(), 1);
    s.typed().unwrap();
}

#[test]
fn lint_reports_tiny_and_off_canvas_icons() {
    let mut s = session(MemIconHost::default());
    run(&mut s, "icon_add", json!({"svg": fixture("lucide-heart.svg"), "id": "tiny", "size": 9, "at": [200, 200], "reveal": true}));
    run(&mut s, "icon_add", json!({"svg": fixture("lucide-heart.svg"), "id": "out", "size": 100, "at": [1270, 360], "reveal": true}));
    run(&mut s, "icon_add", json!({"svg": fixture("lucide-heart.svg"), "id": "fine", "size": 100, "at": [600, 360], "reveal": true}));
    let o = run(&mut s, "lint_scene", json!({}));
    let issues = o.data["issues"].as_array().unwrap();
    let has = |code: &str, id: &str| issues.iter().any(|i| i["code"] == code && i["ids"].as_array().unwrap().iter().any(|x| x == id));
    assert!(has("tiny_icon", "tiny"), "{issues:?}");
    assert!(has("off_canvas", "out"), "{issues:?}");
    assert!(!issues.iter().any(|i| i["ids"].as_array().unwrap().iter().any(|x| x == "fine")), "{issues:?}");
}

/// Builds `projects/maths/v2a-icons/scene.json` (the showcase) through the tools. Run once to (re)write the file:
/// `cargo test -p prayog-tools --test v2a -- --ignored write_showcase`.
#[test]
#[ignore]
fn write_showcase() {
    let mut s = session(MemIconHost::default());
    run(&mut s, "scene_new", json!({"title": "Icons from SVG"}));
    run(&mut s, "text_add", json!({"id": "title", "text": "Icons from SVG: outline, fill, colour, 2.5D", "at": [640, 56], "size": 36, "style": {"color": "primary"}}));
    let icon = |s: &mut Session, id: &str, file: &str, x: f64, y: f64, size: f64, extra: Value| {
        let mut a = json!({"id": id, "svg": fixture(file), "at": [x, y], "size": size});
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        run(s, "icon_add", a);
    };
    let label = |s: &mut Session, id: &str, text: &str, x: f64, y: f64| {
        run(s, "text_add", json!({"id": id, "text": text, "at": [x, y], "size": 22, "style": {"color": "muted"}}));
    };
    run(&mut s, "var_add", json!({"name": "pulse", "value": 0}));
    run(&mut s, "var_add", json!({"name": "turn", "value": 0}));
    let xs = [160.0, 400.0, 640.0, 880.0, 1120.0];
    icon(&mut s, "heart", "lucide-heart.svg", xs[0], 190.0, 110.0, json!({"style": {"color": "bad"}}));
    icon(&mut s, "rocket", "lucide-rocket.svg", xs[1], 190.0, 110.0, json!({"style": {"color": "accent"}}));
    icon(&mut s, "atom", "lucide-atom.svg", xs[2], 190.0, 110.0, json!({"style": {"color": "a"}}));
    icon(&mut s, "star", "tabler-star-filled.svg", xs[3], 190.0, 110.0, json!({"style": {"color": "accent"}}));
    icon(&mut s, "bulb", "tabler-bulb-filled.svg", xs[4], 190.0, 110.0, json!({"style": {"color": "c"}}));
    for (i, t) in ["outline (Lucide)", "round caps and joins", "several strokes", "filled (Tabler)", "filled, many parts"].iter().enumerate() {
        label(&mut s, &format!("l1_{i}"), t, xs[i], 290.0);
    }
    icon(&mut s, "flask", "multicolour-flask.svg", xs[0], 500.0, 150.0, json!({}));
    icon(&mut s, "star3d", "tabler-star-filled.svg", xs[1], 500.0, 150.0, json!({"style": {"color": "accent", "preset": "extruded", "gradient": {"stops": ["lighter:0.35", "darker:0.1"]}, "shadow": {"dy": 12, "blur": 14}}}));
    icon(&mut s, "rocket3d", "lucide-rocket.svg", xs[2], 500.0, 150.0, json!({"stroke_scale": 1.4, "style": {"color": "good", "extrude": {"depth": 14, "angle": 50}, "shadow": {"dy": 8, "blur": 10}}}));
    icon(&mut s, "turned", "lucide-rocket.svg", xs[3], 500.0, 150.0, json!({"rotation": 35, "style": {"color": "warn"}}));
    icon(&mut s, "pulse_heart", "lucide-heart.svg", xs[4], 500.0, 110.0, json!({"style": {"color": "bad", "preset": "raised"}}));
    run(&mut s, "object_set", json!({"id": "pulse_heart", "fields": {"size": "110+50*pulse"}}));
    run(&mut s, "object_set", json!({"id": "turned", "fields": {"rotate": "0.6109+turn"}}));
    for (i, t) in ["several colours", "extruded fill", "extruded outline", "rotated 35 deg", "grows, recolours"].iter().enumerate() {
        label(&mut s, &format!("l2_{i}"), t, xs[i], 640.0);
    }
    run(&mut s, "anim_fade_in", json!({"target": "title", "duration": 0.6, "start": 0}));
    let ids = ["heart", "rocket", "atom", "star", "bulb", "flask", "star3d", "rocket3d", "turned", "pulse_heart"];
    for (i, id) in ids.iter().enumerate() {
        run(&mut s, "anim_draw", json!({"target": id, "duration": 0.9, "start": 0.4 + 0.3 * i as f64}));
    }
    for i in 0..5 {
        run(&mut s, "anim_fade_in", json!({"target": format!("l1_{i}"), "duration": 0.5, "start": 0.9 + 0.3 * i as f64}));
        run(&mut s, "anim_fade_in", json!({"target": format!("l2_{i}"), "duration": 0.5, "start": 2.4 + 0.3 * i as f64}));
    }
    run(&mut s, "anim_tween_var", json!({"var": "pulse", "from": 0, "to": 1, "duration": 1.2, "start": 4.6}));
    run(&mut s, "anim_tween_var", json!({"var": "turn", "from": 0, "to": 1.2, "duration": 1.2, "start": 4.6}));
    run(&mut s, "anim_recolor", json!({"target": "pulse_heart", "from": "#ef5350", "to": "accent", "duration": 1.2, "start": 4.6}));
    run(&mut s, "anim_style", json!({"target": "star3d", "prop": "extrude.depth", "from": 16, "to": 30, "duration": 1.2, "start": 4.6}));
    run(&mut s, "scene_settings", json!({"duration": 7}));
    s.typed().unwrap();
    let json = serde_json::to_string_pretty(s.scene()).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/v2a-icons/scene.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, json + "\n").unwrap();
}
