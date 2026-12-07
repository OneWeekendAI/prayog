//! 2.5D default and `style: "flat"` opt-out of the plot tools (rollout batch M1): graph_*, graph_plus_*, slope field / contour /
//! implicit, vector_field and phase_portrait. The look is a panel under the axes plus shadows / gradients as `style`; the
//! coordinate maths must be byte-identical to the flat scene.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-4, 4, 1], "y_range": [-3, 3, 1], "rect": [190, 80, 900, 540], "reveal": true})).unwrap();
    s
}

fn flat(mut args: Value) -> Value {
    match args.get_mut("style").and_then(Value::as_object_mut) {
        Some(m) => {
            m.insert("preset".into(), json!("flat"));
        }
        None => args["style"] = json!("flat"),
    }
    args
}

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object `{id}`"))
}

/// The scene's objects without the panel and without any `style`: what the coordinate maths is made of.
fn maths(s: &Session) -> Vec<Value> {
    s.scene()["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["id"] != "ax_plate")
        .map(|o| {
            let mut o = o.clone();
            o.as_object_mut().unwrap().remove("style");
            o
        })
        .collect()
}

fn lints(s: &mut Session) -> Vec<String> {
    let l = call(s, "lint_scene", json!({})).unwrap();
    l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|i| format!("{} {}", i["code"], i["ids"])).collect()
}

/// Build the same scene in 2.5D (default) and flat, check the look, the identical maths and that the look adds no lint.
/// `styled`: objects that carry a shadow / gradient in 2.5D and the flat preset (no shadow) when flat.
fn both(setup: &[(&str, Value)], styled: &[&str]) {
    let mut a = session();
    let mut f = session();
    for (tool, args) in setup {
        let mut args = args.clone();
        args["reveal"] = json!(true);
        let args = &args;
        call(&mut a, tool, args.clone()).unwrap_or_else(|e| panic!("{tool}: {e}"));
        call(&mut f, tool, flat(args.clone())).unwrap_or_else(|e| panic!("{tool} flat: {e}"));
    }
    // 2.5D by default: a panel under the axes, below them in the draw order
    assert!(has(&a, "ax_plate"), "2.5D: no panel under the axes");
    let order: Vec<&str> = a.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
    assert!(order.iter().position(|i| *i == "ax_plate") < order.iter().position(|i| *i == "ax"), "the panel must sit under the axes so ticks stay on top");
    // the panel is the axes rectangle itself: its corners are the axis ranges
    let pts = obj(&a, "ax_plate")["points"].as_array().unwrap().clone();
    let nums: Vec<f64> = pts.iter().flat_map(|p| p.as_array().unwrap().iter().map(|v| v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap())).collect();
    assert_eq!(nums, vec![-4.0, -3.0, 4.0, -3.0, 4.0, 3.0, -4.0, 3.0]);
    for id in styled {
        let st = &obj(&a, id)["style"];
        assert!(st.get("shadow").is_some() || st.get("gradient").is_some(), "{id}: no 2.5D look in {st}");
    }
    // flat opt-out: no panel, no shadows, no gradients
    assert!(!has(&f, "ax_plate"), "flat: a panel was made");
    for id in styled {
        let st = &obj(&f, id)["style"];
        assert!(st.get("shadow").is_none() && st.get("gradient").is_none(), "{id}: flat still has a look: {st}");
    }
    // exact coordinate maths: identical but for style and the panel
    assert_eq!(maths(&a), maths(&f), "the 2.5D look changed the maths");
    // no new lint against flat
    let (la, lf) = (lints(&mut a), lints(&mut f));
    let new: Vec<&String> = la.iter().filter(|l| !lf.contains(l)).collect();
    assert!(new.is_empty(), "new lint in 2.5D: {new:?}");
}

#[test]
fn graph_basic_tools() {
    both(
        &[
            ("graph_function", json!({"on": "ax", "expr": "sin(x)", "id": "f", "style": {"color": "primary", "width": 5}})),
            ("graph_parametric", json!({"on": "ax", "x": "2*cos(s)", "y": "sin(s)", "s_range": [0, 6], "id": "pa"})),
            ("graph_derivative", json!({"of": "f", "id": "df"})),
            ("graph_point_on", json!({"graph": "f", "x": 1, "id": "p"})),
            ("graph_tangent", json!({"graph": "f", "x": 1, "id": "t"})),
        ],
        &["f", "pa", "df", "p", "t"],
    );
}

#[test]
fn graph_plus_tools() {
    both(
        &[
            ("graph_function", json!({"on": "ax", "expr": "x^2/4", "id": "f"})),
            ("graph_function", json!({"on": "ax", "expr": "x/2", "id": "g"})),
            ("graph_polar", json!({"on": "ax", "r": "1+cos(theta)", "id": "pc"})),
            ("graph_area", json!({"graph": "f", "other": "g", "from": 0, "to": 2, "id": "ar"})),
            ("graph_intersections", json!({"a": "f", "b": "g", "id": "ix"})),
        ],
        &["f", "pc", "ar"],
    );
}

#[test]
fn graph_field_tools() {
    both(&[("graph_slope_field", json!({"axes": "ax", "dy": "x - y", "id": "sf", "solution": {"x0": -3, "y0": 2}}))], &["sf"]);
    both(&[("graph_contour", json!({"axes": "ax", "f": "x^2 + y^2", "levels": [1, 4], "id": "ct"}))], &["ct"]);
    both(&[("graph_implicit", json!({"axes": "ax", "eq": "x^2/4 + y^2 = 1", "id": "im"}))], &["im"]);
}

#[test]
fn vector_field_and_phase_portrait() {
    both(&[("vector_field", json!({"axes": "ax", "p": "-y", "q": "x", "id": "vf", "density": 6, "seeds": [[1, 0]]}))], &["vf_s1"]);
    both(&[("phase_portrait", json!({"axes": "ax", "f": "y", "g": "-x - 0.3*y", "id": "pp", "seeds": [[1, 1]]}))], &["pp_t1", "pp_e1"]);
}

#[test]
fn the_look_is_one_undo_step_and_the_panel_is_made_once() {
    let mut s = session();
    call(&mut s, "graph_function", json!({"on": "ax", "expr": "x", "id": "a"})).unwrap();
    call(&mut s, "graph_function", json!({"on": "ax", "expr": "-x", "id": "b"})).unwrap();
    let n = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"] == "ax_plate").count();
    assert_eq!(n, 1, "one panel per axes");
    call(&mut s, "undo", json!({})).unwrap();
    assert!(!has(&s, "b") && has(&s, "a") && has(&s, "ax_plate"), "undo removes the whole tool call, not just its look");
}

#[test]
fn the_panel_appears_with_the_axes() {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [190, 80, 900, 540], "reveal": true})).unwrap();
    call(&mut s, "graph_function", json!({"on": "ax", "expr": "x", "id": "f", "reveal": true})).unwrap();
    let tl = s.scene()["timeline"].as_array().unwrap();
    let at = |t: &str| tl.iter().find(|a| a["target"] == t).map(|a| a["start"].clone());
    assert!(at("ax_plate").is_some() && at("ax_plate") == at("ax"), "the panel must be revealed together with the axes: {tl:?}");
}

#[test]
fn a_reveal_added_to_the_axes_later_also_reveals_the_panel() {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [190, 80, 900, 540]})).unwrap();
    call(&mut s, "graph_function", json!({"on": "ax", "expr": "x", "id": "f"})).unwrap();
    call(&mut s, "anim_draw", json!({"target": "ax", "duration": 1.2})).unwrap();
    let tl = s.scene()["timeline"].as_array().unwrap();
    let of = |t: &str| -> Vec<(Value, Value)> { tl.iter().filter(|a| a["target"] == t).map(|a| (a["start"].clone(), a["duration"].clone())).collect() };
    assert_eq!(of("ax_plate"), of("ax"));
    assert_eq!(of("ax").len(), 1);
}
