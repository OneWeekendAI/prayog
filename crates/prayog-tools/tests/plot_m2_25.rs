//! 2.5D default and `style: "flat"` opt-out of rollout batch M2: chart, scatter_fit, distribution, conic, inequality_region, argand
//! and venn. The look is a panel under the plot plus shadows / gradients as `style`; the coordinate maths must be identical to the
//! flat scene and no tick or label may be hidden or added.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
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

fn obj<'a>(s: &'a Session, id: &str) -> Option<&'a Value> {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id)
}

/// The scene without the panel, without any `style` and without the panel in group children: what the coordinate maths is made of.
fn maths(s: &Session, plate: &str) -> Vec<Value> {
    s.scene()["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["id"] != plate)
        .map(|o| {
            let mut o = o.clone();
            let m = o.as_object_mut().unwrap();
            m.remove("style");
            if let Some(c) = m.get_mut("children").and_then(Value::as_array_mut) {
                c.retain(|x| x != plate);
            }
            o
        })
        .collect()
}

fn lints(s: &mut Session) -> Vec<String> {
    let l = call(s, "lint_scene", json!({})).unwrap();
    l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|i| format!("{} {}", i["code"], i["ids"])).collect()
}

/// `axes`: layout_axes args to make first (None: the tool needs none). `styled`: objects with a shadow / gradient in 2.5D and none flat.
/// `plate`: id of the panel (None: no panel expected, e.g. a pie).
fn both(axes: Option<Value>, tool: &str, mut args: Value, plate: Option<&str>, styled: &[&str]) {
    args["reveal"] = json!(true);
    let mut a = session();
    let mut f = session();
    for s in [&mut a, &mut f] {
        if let Some(ax) = &axes {
            call(s, "layout_axes", ax.clone()).unwrap();
        }
    }
    call(&mut a, tool, args.clone()).unwrap_or_else(|e| panic!("{tool}: {e}"));
    call(&mut f, tool, flat(args)).unwrap_or_else(|e| panic!("{tool} flat: {e}"));
    let look = |st: &Value| st.get("shadow").is_some() || st.get("gradient").is_some();
    if let Some(p) = plate {
        let pl = obj(&a, p).unwrap_or_else(|| panic!("2.5D: no panel `{p}`"));
        assert!(pl["points"].as_array().unwrap().len() == 4);
        assert!(obj(&f, p).is_none(), "flat: a panel was made");
        // the panel is under everything the tool drew
        let order: Vec<&str> = a.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
        let at = order.iter().position(|i| *i == p).unwrap();
        for id in styled {
            assert!(at < order.iter().position(|i| i == id).unwrap(), "panel must sit under `{id}`");
        }
        // it belongs to the tool's group, so it appears with the rest
        let in_group = a.scene()["objects"].as_array().unwrap().iter().any(|o| o["children"].as_array().is_some_and(|c| c.iter().any(|x| x == p)));
        let axes_reveal = a.scene()["timeline"].as_array().unwrap().iter().any(|t| t["target"] == p);
        assert!(in_group || axes_reveal, "the panel is neither in the tool's group nor revealed on its own");
    }
    for id in styled {
        let st = obj(&a, id).unwrap_or_else(|| panic!("no `{id}`"))["style"].clone();
        assert!(look(&st), "{id}: no 2.5D look in {st}");
        let sf = obj(&f, id).unwrap()["style"].clone();
        assert!(!look(&sf), "{id}: flat still has a look: {sf}");
    }
    assert_eq!(maths(&a, plate.unwrap_or("-")), maths(&f, plate.unwrap_or("-")), "the 2.5D look changed the maths");
    let (la, lf) = (lints(&mut a), lints(&mut f));
    let new: Vec<&String> = la.iter().filter(|l| !lf.contains(l)).collect();
    assert!(new.is_empty(), "new lint in 2.5D: {new:?}");
}

fn ax(x: [i32; 3], y: [i32; 3]) -> Option<Value> {
    Some(json!({"id": "ax", "x_range": x, "y_range": y, "rect": [190, 80, 900, 540], "reveal": true}))
}

#[test]
fn charts() {
    both(None, "chart", json!({"kind": "bar", "labels": ["A", "B", "C"], "values": [3, 5, 2], "title": "T", "id": "ch"}), Some("ch_frame_plate"), &["ch_bar0", "ch_bar2"]);
    both(None, "chart", json!({"kind": "histogram", "values": [1, 2, 2, 3, 3, 4, 5, 7], "bins": 4, "id": "ch"}), Some("ch_frame_plate"), &["ch_bar0"]);
    both(None, "chart", json!({"kind": "box", "series": [{"name": "A", "values": [1, 2, 3, 4, 5, 6, 7, 30]}], "id": "ch"}), Some("ch_frame_plate"), &["ch_box0"]);
    both(None, "chart", json!({"kind": "scatter", "points": [[1, 2], [2, 3], [3, 5]], "id": "ch"}), Some("ch_frame_plate"), &["ch_pt0"]);
    both(None, "chart", json!({"kind": "pie", "labels": ["A", "B"], "values": [3, 5], "id": "ch"}), None, &["ch_wedge0"]);
}

#[test]
fn scatter_fit_and_distribution() {
    both(None, "scatter_fit", json!({"points": [[1, 2], [2, 3], [3, 5], [4, 4]], "id": "fit"}), Some("fit_frame_plate"), &["fit_pt0", "fit_fit"]);
    both(None, "distribution", json!({"kind": "normal", "mu": 0, "sigma": 1, "a": -1, "b": 1, "id": "d"}), Some("d_frame_plate"), &["d_curve", "d_shade"]);
    both(None, "distribution", json!({"kind": "binomial", "n": 6, "p": 0.5, "a": 2, "b": 4, "id": "d"}), Some("d_frame_plate"), &["d_bar0"]);
}

#[test]
fn conic_inequality_argand() {
    both(ax([-7, 7, 1], [-4, 4, 1]), "conic", json!({"axes": "ax", "kind": "ellipse", "a": 5, "b": 3, "t": 1, "id": "cn"}), Some("ax_plate"), &["cn_curve", "cn_f1", "cn_d1"]);
    both(ax([-8, 8, 2], [-5, 5, 1]), "conic", json!({"axes": "ax", "kind": "hyperbola", "a": 3, "b": 2, "id": "cn"}), Some("ax_plate"), &["cn_curve1"]);
    both(ax([-1, 8, 1], [-1, 8, 1]), "inequality_region", json!({"mode": "plane", "axes": "ax", "constraints": ["x+y<=7", "x>=1", "y>=1"], "id": "iq"}), Some("ax_plate"), &["iq_region"]);
    both(ax([-3, 3, 1], [-2, 2, 1]), "argand", json!({"mode": "roots", "axes": "ax", "n": 6, "id": "ag"}), Some("ax_plate"), &["ag_r1"]);
    both(ax([-4, 4, 1], [-1, 5, 1]), "argand", json!({"mode": "multiply", "axes": "ax", "a": "2+i", "b": "1+i", "id": "ag"}), Some("ax_plate"), &["ag_a"]);
}

#[test]
fn venn() {
    both(None, "venn", json!({"sets": {"A": [1, 2, 3], "B": [3, 4]}, "shade": "A&B", "title": "T", "id": "vn"}), Some("vn_plate"), &["vn_cA", "vn_sh_AB"]);
    both(None, "venn", json!({"sets": {"A": [1, 2, 3], "B": [3, 4], "C": [4, 5]}, "id": "vn"}), Some("vn_plate"), &["vn_cC"]);
}

#[test]
fn a_user_given_style_is_kept() {
    let mut s = session();
    call(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-7, 7, 1], "y_range": [-4, 4, 1], "rect": [190, 80, 900, 540]})).unwrap();
    call(&mut s, "conic", json!({"axes": "ax", "kind": "ellipse", "a": 5, "b": 3, "id": "cn"})).unwrap();
    assert!(obj(&s, "ax_plate").is_some());
    let mut s = session();
    call(&mut s, "chart", json!({"kind": "bar", "labels": ["A"], "values": [3], "style": {"color": "#ff0000"}, "id": "ch"})).unwrap();
    assert_eq!(obj(&s, "ch_bar0").unwrap()["color"], "#ff0000");
}
