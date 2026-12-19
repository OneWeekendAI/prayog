//! One success and one error case per tool, plus undo/redo and shared-type checks.
use prayog_tools::io::MemIo;
use prayog_tools::registry::registry;
use prayog_tools::types::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const DEMO: &str = include_str!("../../../web/src/scenes/derivative-of-sin.json");

fn session() -> Session {
    let mut io = MemIo::default();
    io.0.insert("derivative-of-sin".into(), DEMO.into());
    let mut s = Session::new(Box::new(io));
    s.enabled = ["core", "object", "style", "number"].iter().map(|x| x.to_string()).collect();
    s
}

fn with_demo() -> Session {
    let mut s = session();
    run(&mut s, "scene_open", json!({"name": "derivative-of-sin"}));
    s
}

fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}

fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    prayog_tools::scene::find_object(s.scene(), id).unwrap_or_else(|| panic!("no object {id}"))
}

// ------------------------------------------------------------ every tool covered

#[test]
fn every_registry_tool_has_a_schema_and_a_valid_example() {
    let mut n = 0;
    for t in registry() {
        let schema = (t.schema)();
        assert!(schema.get("type").and_then(Value::as_str) == Some("object"), "{}: schema is an object", t.name);
        let ex: Value = serde_json::from_str(t.example).unwrap_or_else(|e| panic!("{}: example is not JSON: {e}", t.name));
        (t.check_args)(ex).unwrap_or_else(|e| panic!("{}: example does not parse: {e}", t.name));
        assert!(!t.description.is_empty());
        n += 1;
    }
    assert_eq!(n, 300, "tool count (curve3d + net3d + double_integral3d + vector3d + surface3d + revolve3d + solid3d + world3d + algo_trace + combinatorics + number_theory + network + venn + argand + function_map + algebra_tiles + inequality_region + conic + sequence + vector_field + phase_portrait + matrix_grid + matrix_row_op + scatter_fit + distribution + chart + phys_fourier + phys_maxwell + phys_coupled (4d-1) + phys_spacetime (4c) + phys_quantum (4b) + phys_wavefield (4a) + phys_rotation (3f) + phys_lens + phys_doppler (3e) + phys_gas (3d) + phys_induction (3c) + phys_bfield (N7) + phys_field (N6) + phys_sky (N8) + phys_lever (N9) + phys_relative + phys_pulley + phys_vcircle + phys_work + phys_cm + phys_collision2d + phys_angmom + phys_beats + phys_sound + phys_waveoptics + phys_prism + phys_polarisation + phys_bernoulli + phys_heatengine + phys_kinetic + phys_entropy + phys_heat + phys_electrostatics + phys_gauss + phys_capacitor + phys_rl + phys_lc + phys_photoelectric + phys_bohr + phys_debroglie + phys_uncertainty + phys_nuclear + phys_emwave + phys_biot + phys_ac + phys_relativity + phys_semiconductor + phys_astro + chem_periodic + chem_config + chem_reaction + chem_energy + chem_kinetics + chem_equilibrium + chem_acidbase + chem_solutions + chem_cell + chem_molecule + chem_orbital + chem_lattice + chem_isomer + chem_functional + chem_mechanism + chem_bonding + chem_imf + chem_phase + chem_spectra + phys_fluid (N10) + phys_particles (N3) + phys_circuit (N4) + phys_rays (N2) + phys_solve + phys_free_fall + icon_add + icon_search from V2a + anim_style + 3 diagram + 3 field graphs + 1 phys_kinematics + 4 recipes + 4 phys_wave, phys_collision, phys_circular, phys_orbit + 8 physics recipes + 8 physics tools from physics phase 1 + text_math + 33 from P2 + 43 from P3 + 44 from P4 (incl. anim_opacity) + 14 geometry + 12 recipes from P5 + 3 lesson + 4 output from P6 + 2 preview from M3 + 2 linear + 4 primitives from Q2d + check_geometry from Q3f + anim_morph_math from Q4a + narrate and narration_set (voice-over) + ui_quiz)");
}

#[test]
fn tool_counts_per_toolset() {
    let c = prayog_tools::toolsets();
    let get = |n: &str| c.iter().find(|t| t.0 == n).map(|t| t.1).unwrap_or(0);
    assert_eq!(get("core"), 21);
    assert_eq!(get("object"), 6);
    assert_eq!(get("style"), 3);
    assert_eq!(get("number"), 3);
    assert_eq!(get("icon"), 2);
    assert_eq!(get("chemistry"), 19);
}

#[test]
fn calling_a_tool_in_a_disabled_toolset_explains_how_to_enable_it() {
    let mut s = Session::default();
    let e = fail(&mut s, "var_add", json!({"name": "a", "value": 1}));
    assert!(e.contains("toolsets_enable"), "{e}");
}

// ------------------------------------------------------------ core

#[test]
fn scene_new_ok_and_bad_aspect() {
    let mut s = session();
    let o = run(&mut s, "scene_new", json!({"title": "T", "aspect": "9:16"}));
    assert!(o.summary.contains("720x1280"), "{}", o.summary);
    assert_eq!(s.scene()["viewport"]["h"], 1280.0);
    assert!(fail(&mut s, "scene_new", json!({"aspect": "5:3"})).contains("unknown aspect"));
}

#[test]
fn scene_open_ok_and_missing() {
    let mut s = session();
    let o = run(&mut s, "scene_open", json!({"name": "derivative-of-sin"}));
    assert!(o.created.contains(&"pt".to_string()));
    assert!(fail(&mut s, "scene_open", json!({"name": "nope"})).contains("no saved scene"));
    assert!(fail(&mut s, "scene_open", json!({"name": "../x"})).contains("invalid scene name"));
}

#[test]
fn scene_save_sample_ok() {
    let mut s = with_demo();
    run(&mut s, "scene_save", json!({"name": "copy1", "as_sample": true}));
    assert!(run(&mut s, "scene_list", json!({})).data["scenes"].as_array().unwrap().contains(&json!("copy1")));
    let mut s2 = session();
    assert!(fail(&mut s2, "scene_save", json!({"as_sample": true, "path": "a.json"})).contains("drop `path`"));
}

#[test]
fn scene_list_ok_and_rejects_unknown_args() {
    let mut s = session();
    assert_eq!(run(&mut s, "scene_list", json!({})).data["scenes"], json!(["derivative-of-sin"]));
    assert!(fail(&mut s, "scene_list", json!({"bogus": 1})).contains("invalid arguments"));
}

#[test]
fn scene_summary_ok_and_reflects_edits() {
    let mut s = with_demo();
    let o = run(&mut s, "scene_summary", json!({}));
    assert!(o.data["outline"].as_str().unwrap().contains("ax1"));
    assert!(o.summary.contains("Derivative of sin"));
    assert!(fail(&mut s, "scene_summary", json!({"x": 1})).contains("invalid arguments"));
}

#[test]
fn scene_settings_ok_and_errors() {
    let mut s = with_demo();
    run(&mut s, "scene_settings", json!({"title": "New", "duration": 20}));
    assert_eq!(s.scene()["title"], "New");
    assert_eq!(s.scene()["duration"], 20.0);
    let r = run(&mut s, "scene_settings", json!({}));
    assert_eq!(r.data["title"], "New");
    assert!(fail(&mut s, "scene_settings", json!({"duration": -3})).contains("must be > 0"));
    assert!(fail(&mut s, "scene_settings", json!({"background": "red"})).contains("bad background"));
}

#[test]
fn auto_duration_follows_timeline() {
    let mut s = with_demo();
    run(&mut s, "scene_settings", json!({"duration": "auto"}));
    let end = prayog_tools::scene::arr(s.scene(), "timeline").iter().map(|a| prayog_tools::scene::action_span(a).1).fold(0.0, f64::max);
    assert!((s.scene()["duration"].as_f64().unwrap() - (end + 0.25)).abs() < 0.06, "{}", s.scene()["duration"]);
}

#[test]
fn undo_redo_roundtrip() {
    let mut s = with_demo();
    let before = s.scene().clone();
    let sum0 = run(&mut s, "scene_summary", json!({})).summary;
    run(&mut s, "var_add", json!({"name": "k", "value": 2}));
    run(&mut s, "style_set", json!({"ids": ["pt"], "style": {"color": "warn", "width": 4}}));
    run(&mut s, "object_rename", json!({"id": "pt", "new_id": "dot"}));
    let after = s.scene().clone();
    assert_ne!(before, after);
    let o = run(&mut s, "undo", json!({"steps": 3}));
    assert!(o.summary.contains("object_rename"), "{}", o.summary);
    assert_eq!(s.scene(), &before);
    assert_eq!(run(&mut s, "scene_summary", json!({})).summary, sum0);
    run(&mut s, "redo", json!({"steps": 3}));
    assert_eq!(s.scene(), &after);
    assert_eq!(serde_json::to_string(s.scene()).unwrap(), serde_json::to_string(&after).unwrap(), "key order stable");
    // a new edit clears redo
    run(&mut s, "undo", json!({}));
    run(&mut s, "var_add", json!({"name": "z", "value": 0}));
    assert!(fail(&mut s, "redo", json!({})).contains("nothing to redo"));
}

#[test]
fn undo_with_empty_history_errors() {
    let mut s = session();
    assert!(fail(&mut s, "undo", json!({})).contains("nothing to undo"));
    assert!(fail(&mut s, "redo", json!({})).contains("nothing to redo"));
}

#[test]
fn toolsets_list_enable_disable() {
    let mut s = Session::default();
    let l = run(&mut s, "toolsets_list", json!({}));
    let sets = l.data["toolsets"].as_array().unwrap();
    assert!(sets.iter().any(|t| t["name"] == "core" && t["enabled"] == true));
    assert!(sets.iter().any(|t| t["name"] == "object" && t["enabled"] == false));
    run(&mut s, "toolsets_enable", json!({"names": ["object", "style"]}));
    assert!(s.enabled.contains("object") && s.enabled.contains("style"));
    let d = run(&mut s, "toolsets_disable", json!({"names": ["style", "core"]}));
    assert!(!s.enabled.contains("style") && s.enabled.contains("core"));
    assert!(d.warnings.iter().any(|w| w.contains("core")));
    run(&mut s, "toolsets_enable", json!({"names": ["all"]}));
    assert!(s.enabled.contains("number"));
    assert!(fail(&mut s, "toolsets_enable", json!({"names": ["nonsense"]})).contains("unknown toolset"));
    assert!(fail(&mut s, "toolsets_disable", json!({"names": ["nonsense"]})).contains("available"));
}

#[test]
fn help_for_tool_toolset_overview_and_unknown() {
    let mut s = Session::default();
    let h = run(&mut s, "help", json!({"topic": "style_set"}));
    assert_eq!(h.data["toolset"], "style");
    assert!(h.data["example"].is_object() && h.data["schema"].is_object());
    assert_eq!(run(&mut s, "help", json!({"topic": "number"})).data["tools"].as_array().unwrap().len(), 3);
    assert!(run(&mut s, "help", json!({})).summary.contains("toolsets"));
    assert!(fail(&mut s, "help", json!({"topic": "zzz"})).contains("no tool or toolset"));
}

#[test]
fn host_tools_are_listed_but_not_run_by_the_session() {
    let mut s = Session::default();
    assert!(fail(&mut s, "render_frame", json!({"t": 1})).contains("host"));
    assert!(prayog_tools::find_tool("cas").is_some());
}

// ------------------------------------------------------------ lint

#[test]
fn lint_reports_issues_and_clean_scene() {
    let mut s = with_demo();
    let o = run(&mut s, "lint_scene", json!({}));
    assert!(o.data["issues"].is_array());
    // break things on purpose
    run(&mut s, "object_set", json!({"id": "title", "fields": {"size": 10, "pos": [1270, 56]}}));
    let o = run(&mut s, "lint_scene", json!({}));
    let codes: Vec<&str> = o.data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"tiny_text"), "{codes:?}");
    assert!(codes.contains(&"off_canvas"), "{codes:?}");

    // clean: a single axes + visible text
    let mut c = session();
    run(&mut c, "scene_new", json!({}));
    assert_eq!(run(&mut c, "lint_scene", json!({})).data["clean"], true);
}

#[test]
fn lint_finds_unrevealed_overlap_missing_ref_and_short_caption() {
    let mut s = session();
    let scene = json!({
        "version": "0.1", "title": "L", "duration": 4, "viewport": {"w": 1280, "h": 720}, "trackers": {},
        "objects": [
            {"id": "a", "type": "text", "text": "Hello world", "pos": [400, 300], "size": 30, "align": "left"},
            {"id": "b", "type": "text", "text": "Hello world", "pos": [410, 305], "size": 30, "align": "left"},
            {"id": "never", "type": "text", "text": "ghost", "pos": [100, 100], "size": 30},
            {"id": "cap", "type": "text", "text": "This caption is much too long to read in one second", "pos": [640, 600], "size": 28, "align": "center", "role": "caption"}
        ],
        "timeline": [
            {"action": "fade_in", "target": "a", "start": 0, "duration": 0.5},
            {"action": "fade_in", "target": "b", "start": 0, "duration": 0.5},
            {"action": "fade_in", "target": "cap", "start": 1, "duration": 0.3},
            {"action": "fade_out", "target": "cap", "start": 2, "duration": 0.3}
        ]
    });
    // open through storage so the scene is installed as-is
    let mut io = MemIo::default();
    io.0.insert("l".into(), scene.to_string());
    s.io = Box::new(io);
    run(&mut s, "scene_open", json!({"name": "l"}));
    let o = run(&mut s, "lint_scene", json!({}));
    let codes: Vec<&str> = o.data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap()).collect();
    for want in ["never_revealed", "text_overlap", "caption_too_short"] {
        assert!(codes.contains(&want), "{want} in {codes:?}");
    }
    // missing ref via a scene stored with a dangling id (opening it is rejected by validation, as it should be)
    let bad = json!({"version":"0.1","duration":1,"objects":[{"id":"p","type":"point","on":"ghost","x":"0","y":"0"}]});
    let mut io = MemIo::default();
    io.0.insert("bad".into(), bad.to_string());
    s.io = Box::new(io);
    assert!(fail(&mut s, "scene_open", json!({"name": "bad"})).contains("ghost"));
}

// ------------------------------------------------------------ object

#[test]
fn object_delete_ok_and_dependents_refused() {
    let mut s = with_demo();
    let e = fail(&mut s, "object_delete", json!({"ids": ["ax1"]}));
    assert!(e.contains("depend") && e.contains("sin"), "{e}");
    let o = run(&mut s, "object_delete", json!({"ids": ["pt2"]}));
    assert!(obj_gone(&s, "pt2") && o.changed == vec!["pt2".to_string()]);
    assert!(prayog_tools::scene::arr(s.scene(), "timeline").iter().all(|a| prayog_tools::scene::action_target(a) != Some("pt2")));
    let o = run(&mut s, "object_delete", json!({"ids": ["ax1"], "cascade": true}));
    assert!(o.changed.len() > 3);
    assert!(fail(&mut s, "object_delete", json!({"ids": ["nope"]})).contains("no object"));
}

fn obj_gone(s: &Session, id: &str) -> bool {
    prayog_tools::scene::find_object(s.scene(), id).is_none()
}

#[test]
fn object_duplicate_ok_and_errors() {
    let mut s = with_demo();
    let o = run(&mut s, "object_duplicate", json!({"id": "title", "offset": [0, 40]}));
    assert_eq!(o.created.len(), 1);
    let id = &o.created[0];
    assert!(id.starts_with("title"), "{id}");
    assert_eq!(obj(&s, id)["pos"][1], 96.0);
    let o = run(&mut s, "object_duplicate", json!({"id": "pt", "copies": 2}));
    assert_eq!(o.created, vec!["pt1", "pt3"], "pt2 already exists in the demo");
    assert!(prayog_tools::scene::arr(s.scene(), "timeline").iter().any(|a| prayog_tools::scene::action_target(a) == Some("pt1")));
    assert!(fail(&mut s, "object_duplicate", json!({"id": "pt", "copies": 99})).contains("between 1 and 20"));
    assert!(fail(&mut s, "object_duplicate", json!({"id": "pt", "new_id": "title"})).contains("already exists"));
}

#[test]
fn object_rename_updates_references() {
    let mut s = with_demo();
    let o = run(&mut s, "object_rename", json!({"id": "ax1", "new_id": "top_axes"}));
    assert!(o.changed.contains(&"sin".to_string()));
    assert_eq!(obj(&s, "sin")["on"], "top_axes");
    assert!(prayog_tools::scene::arr(s.scene(), "timeline").iter().any(|a| prayog_tools::scene::action_target(a) == Some("top_axes")));
    assert!(s.typed().is_ok());
    assert!(fail(&mut s, "object_rename", json!({"id": "pt", "new_id": "title"})).contains("already exists"));
    assert!(fail(&mut s, "object_rename", json!({"id": "pt", "new_id": "9bad"})).contains("invalid id"));
}

#[test]
fn object_set_ok_and_invalid_edit_rejected() {
    let mut s = with_demo();
    run(&mut s, "object_set", json!({"id": "title", "fields": {"text": "Hi", "size": 40}}));
    assert_eq!(obj(&s, "title")["text"], "Hi");
    run(&mut s, "object_set", json!({"id": "title", "fields": {"align": null}}));
    assert!(obj(&s, "title").get("align").is_none());
    let before = s.scene().clone();
    let e = fail(&mut s, "object_set", json!({"id": "sin", "fields": {"on": "ghost"}}));
    assert!(e.contains("rejected") && e.contains("ghost"), "{e}");
    assert_eq!(s.scene(), &before, "failed edit leaves scene untouched");
    assert!(fail(&mut s, "object_set", json!({"id": "sin", "fields": {"id": "x"}})).contains("object_rename"));
    assert!(fail(&mut s, "object_set", json!({"id": "zzz", "fields": {"a": 1}})).contains("no object"));
}

#[test]
fn object_find_by_kind_text_region() {
    let mut s = with_demo();
    let o = run(&mut s, "object_find", json!({"kind": "axes"}));
    assert_eq!(o.data["matches"].as_array().unwrap().len(), 2);
    let o = run(&mut s, "object_find", json!({"text": "SLOPE"}));
    assert!(!o.data["matches"].as_array().unwrap().is_empty() || o.summary.contains("0 match"));
    let o = run(&mut s, "object_find", json!({"kind": "text", "region": [0, 0, 1280, 90]}));
    assert!(o.data["matches"].as_array().unwrap().iter().any(|m| m["id"] == "title"), "{:?}", o.data);
    let o = run(&mut s, "object_find", json!({"label": "zzzz"}));
    assert_eq!(o.data["matches"].as_array().unwrap().len(), 0);
    assert!(fail(&mut s, "object_find", json!({"region": [0, 0, 1]})).contains("invalid arguments"));
}

#[test]
fn object_inspect_ok_and_missing() {
    let mut s = with_demo();
    let o = run(&mut s, "object_inspect", json!({"id": "sin"}));
    assert_eq!(o.data["kind"], "graph");
    assert!(o.data["depends_on"].as_array().unwrap().contains(&json!("ax1")));
    assert!(o.data["dependents"].as_array().unwrap().contains(&json!("pt")));
    assert!(!o.data["actions"].as_array().unwrap().is_empty());
    assert_eq!(o.data["drawn"]["visible"], true);
    assert!(fail(&mut s, "object_inspect", json!({"id": "sinn"})).contains("did you mean"));
}

// ------------------------------------------------------------ style

#[test]
fn style_set_ok_and_errors() {
    let mut s = with_demo();
    let o = run(&mut s, "style_set", json!({"ids": ["pt", "pt2"], "style": {"color": "warn", "width": 5}}));
    assert_eq!(obj(&s, "pt")["color"], "#ff8a65");
    assert_eq!(obj(&s, "pt2")["width"], 5.0);
    assert_eq!(o.changed, vec!["pt", "pt2"]);
    run(&mut s, "style_set", json!({"ids": ["pt"], "style": {"color": "#ABC"}}));
    assert_eq!(obj(&s, "pt")["color"], "#aabbcc");
    assert!(fail(&mut s, "style_set", json!({"ids": ["pt"], "style": {"color": "nope"}})).contains("unknown colour"));
    assert!(fail(&mut s, "style_set", json!({"ids": ["pt"], "style": {"opacity": 2}})).contains("between 0 and 1"));
    assert!(fail(&mut s, "style_set", json!({"ids": ["pt"], "style": {}})).contains("style is empty"));
    assert!(fail(&mut s, "style_set", json!({"ids": ["ghost"], "style": {"width": 2}})).contains("no object"));
}

#[test]
fn style_copy_ok_and_errors() {
    let mut s = with_demo();
    run(&mut s, "style_set", json!({"ids": ["pt"], "style": {"color": "good", "width": 7}}));
    run(&mut s, "style_copy", json!({"from": "pt", "to": ["pt2", "tan"]}));
    assert_eq!(obj(&s, "pt2")["color"], "#81c784");
    assert_eq!(obj(&s, "tan")["width"], 7.0);
    run(&mut s, "style_copy", json!({"from": "title", "to": ["pt"], "fields": ["width"]}));
    assert!(obj(&s, "pt").get("width").is_none());
    assert!(fail(&mut s, "style_copy", json!({"from": "title", "to": ["pt"]})).contains("nothing to copy"));
    assert!(fail(&mut s, "style_copy", json!({"from": "pt", "to": ["pt2"], "fields": ["size"]})).contains("not a style field"));
}

#[test]
fn palette_set_recolors_and_errors() {
    let mut s = with_demo();
    run(&mut s, "style_set", json!({"ids": ["pt"], "style": {"color": "accent"}}));
    run(&mut s, "palette_set", json!({"roles": {"accent": "#00ff00"}, "background": "#000000"}));
    assert_eq!(obj(&s, "pt")["color"], "#00ff00");
    assert_eq!(s.scene()["background"], "#000000");
    run(&mut s, "style_set", json!({"ids": ["pt2"], "style": {"color": "accent"}}));
    assert_eq!(obj(&s, "pt2")["color"], "#00ff00");
    assert!(run(&mut s, "palette_set", json!({})).data["palette"]["accent"] == "#00ff00");
    assert!(fail(&mut s, "palette_set", json!({"roles": {"x y": "#fff"}})).contains("bad role"));
    assert!(fail(&mut s, "palette_set", json!({"roles": {"accent": "green"}})).contains("hex"));
}

#[test]
fn unsupported_style_fields_warn() {
    let mut s = with_demo();
    // `fill` means nothing on a point; the engine round-trip drops it, so we say so.
    let o = run(&mut s, "style_set", json!({"ids": ["pt"], "style": {"fill": "a"}}));
    assert!(o.warnings.iter().any(|w| w.contains("fill")), "{:?}", o.warnings);
}

// ------------------------------------------------------------ number

#[test]
fn var_add_set_list() {
    let mut s = with_demo();
    run(&mut s, "var_add", json!({"name": "k", "value": 2.5}));
    assert_eq!(s.scene()["trackers"]["k"], 2.5);
    run(&mut s, "var_set", json!({"name": "k", "value": 4}));
    assert_eq!(s.scene()["trackers"]["k"], 4.0);
    let l = run(&mut s, "var_list", json!({}));
    let vars = l.data["vars"].as_array().unwrap();
    let t = vars.iter().find(|v| v["name"] == "t").unwrap();
    assert!(!t["tweens"].as_array().unwrap().is_empty());
    assert!(t["used_by"].as_array().unwrap().contains(&json!("pt")), "{t}");
    assert!(fail(&mut s, "var_add", json!({"name": "k", "value": 1})).contains("already exists"));
    assert!(fail(&mut s, "var_add", json!({"name": "sin", "value": 1})).contains("reserved"));
    assert!(fail(&mut s, "var_add", json!({"name": "2x", "value": 1})).contains("bad variable name"));
    assert!(fail(&mut s, "var_set", json!({"name": "nope", "value": 1})).contains("no variable"));
}

// ------------------------------------------------------------ shared types

#[test]
fn point_and_expression_validation() {
    let vars = vec!["t".to_string()];
    let p: Point = serde_json::from_value(json!([1.5, "3*cos(t)"])).unwrap();
    assert_eq!(point_exprs(&p, &vars).unwrap(), ["1.5", "3*cos(t)"]);
    let p: Point = serde_json::from_value(json!([2, "q+1"])).unwrap();
    let e = point_exprs(&p, &vars).unwrap_err().0;
    assert!(e.contains("unknown variable `q`") && e.contains("var_add"), "{e}");
    assert!(check_expr("3*", &vars).unwrap_err().0.contains("bad expression"));
}

#[test]
fn space_resolution() {
    let s = with_demo();
    assert_eq!(resolve_space(s.scene(), None).unwrap(), Space::Canvas);
    assert_eq!(resolve_space(s.scene(), Some("ax1")).unwrap(), Space::Axes("ax1".into()));
    assert!(resolve_space(s.scene(), Some("sin")).unwrap_err().0.contains("not axes"));
    assert!(resolve_space(s.scene(), Some("zz")).unwrap_err().0.contains("unknown space"));
}

#[test]
fn color_roles_and_hex() {
    let pal = default_palette();
    assert_eq!(Color("accent".into()).resolve(&pal).unwrap(), "#ffd166");
    assert_eq!(Color("#FFF".into()).resolve(&pal).unwrap(), "#ffffff");
    assert!(Color("#12".into()).resolve(&pal).unwrap_err().0.contains("bad hex"));
    assert!(Color("zzz".into()).resolve(&pal).unwrap_err().0.contains("palette roles"));
}

#[test]
fn time_resolution() {
    let s = with_demo();
    let sc = s.scene();
    let t = |v: Value| serde_json::from_value::<Time>(v).unwrap();
    assert_eq!(t(json!(2.5)).resolve(sc).unwrap(), 2.5);
    assert!(t(json!("end")).resolve(sc).unwrap() > 0.0);
    let after = t(json!("after:sin")).resolve(sc).unwrap();
    let with = t(json!("with:sin")).resolve(sc).unwrap();
    assert!(after > with);
    assert!(t(json!("after:ghost")).resolve(sc).unwrap_err().0.contains("unknown id"));
    assert!(t(json!("soon")).resolve(sc).unwrap_err().0.contains("bad time"));
    assert!(t(json!(-1)).resolve(sc).unwrap_err().0.contains(">= 0"));
}

#[test]
fn anchors() {
    let a = |s: &str| AnchorArg(s.into()).parse();
    assert_eq!(a("center").unwrap(), Anchor::Center);
    assert_eq!(a("vertex:2").unwrap(), Anchor::Vertex(2));
    assert_eq!(a("at_x:-1.5").unwrap(), Anchor::AtX(-1.5));
    assert!(a("vertex:x").is_err());
    assert!(a("middle").unwrap_err().0.contains("unknown anchor"));
}

#[test]
fn common_args_validate_ids() {
    let c: CommonArgs = serde_json::from_value(json!({"id": "sq_a", "label": "Square", "style": {"color": "a"}})).unwrap();
    assert!(c.check().is_ok());
    let c: CommonArgs = serde_json::from_value(json!({"id": "bad id"})).unwrap();
    assert!(c.check().is_err());
}

#[test]
fn readable_unique_ids() {
    let s = with_demo();
    assert_eq!(s.doc().fresh_id("pt"), "pt1");
    assert_eq!(s.doc().fresh_id("seg"), "seg1");
    assert_eq!(prayog_tools::scene::prefix_for("segment"), "seg");
}
