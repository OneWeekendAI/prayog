//! 2.5D default and `style: "flat"` opt-out of rollout batch M3: number_theory, combinatorics, algo_trace, sequence, function_map,
//! algebra_tiles and grid_transform. The look is a panel under the plot plus shadows / gradients as `style`; the coordinate maths must be identical to the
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
fn canvas_tools() {
    both(None, "number_theory", json!({"mode": "sieve", "n": 30, "id": "nt"}), Some("nt_plate"), &["nt_b2"]);
    both(None, "combinatorics", json!({"mode": "tree", "levels": [3, 2], "id": "cb"}), Some("cb_plate"), &["cb_n0_0"]);
    both(None, "algo_trace", json!({"algorithm": "bubble_sort", "array": [5, 2, 8, 1], "id": "al"}), Some("al_plate"), &["al_c0_0"]);
    both(None, "function_map", json!({"mode": "composition", "f": "2*x+1", "g": "x^2", "values": [1, 2, 3], "id": "fm"}), Some("fm_plate"), &["fm_d1_1", "fm_o1_edge"]);
    both(None, "algebra_tiles", json!({"mode": "factor", "b": 5, "c": 6, "id": "at"}), Some("at_plate"), &["at_s", "at_x1"]);
}

#[test]
fn axes_tools() {
    both(ax([0, 3, 1], [0, 3, 1]), "sequence", json!({"mode": "cobweb", "axes": "ax", "f": "cos(x)", "x0": 0.5, "steps": 5, "id": "sq"}), Some("ax_plate"), &["sq_f", "sq_x0"]);
    both(ax([0, 10, 1], [0, 2, 1]), "sequence", json!({"mode": "partial_sums", "axes": "ax", "formula": "1/2^n", "terms": 6, "id": "sq"}), Some("ax_plate"), &[]);
    both(ax([-3, 3, 1], [-3, 3, 1]), "grid_transform", json!({"axes": "ax", "matrix": [[1, 1], [0, 1]], "id": "gt"}), Some("ax_plate"), &["gt_square", "gt_e1"]);
}

#[test]
fn the_panel_hugs_what_is_drawn_and_stays_in_the_frame() {
    let mut s = session();
    call(&mut s, "number_theory", json!({"mode": "sieve", "n": 30, "id": "nt"})).unwrap();
    let p = obj(&s, "nt_plate").unwrap()["points"].as_array().unwrap().clone();
    let v: Vec<f64> = p.iter().flat_map(|q| q.as_array().unwrap().iter().map(|x| x.as_str().unwrap().parse::<f64>().unwrap())).collect();
    let xs: Vec<f64> = v.iter().step_by(2).cloned().collect();
    let ys: Vec<f64> = v.iter().skip(1).step_by(2).cloned().collect();
    assert!(xs.iter().all(|x| (8.0..=1272.0).contains(x)), "x outside the frame: {xs:?}");
    assert!(ys.iter().all(|y| (-712.0..=-8.0).contains(y)), "y outside the frame: {ys:?}");
}
