//! Friendly display names for objects. The single home of the naming rules.
use crate::ir::{Kind, Scene};
use std::collections::BTreeMap;

const TEXT_MAX: usize = 28;

fn truncate(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= TEXT_MAX {
        s.to_string()
    } else {
        let head: String = s.chars().take(TEXT_MAX - 1).collect();
        format!("{}\u{2026}", head.trim_end())
    }
}

/// Name of the object `id`: its `label` if set, else derived from kind and content.
pub fn display_name(scene: &Scene, id: &str) -> String {
    name_depth(scene, id, 0)
}

fn name_depth(scene: &Scene, id: &str, depth: u32) -> String {
    let Some(o) = scene.object(id) else { return id.to_string() };
    if let Some(l) = o.label.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
        return l.to_string();
    }
    if depth > 8 {
        return id.to_string();
    }
    let n = |r: &str| name_depth(scene, r, depth + 1);
    match &o.kind {
        Kind::Axes { .. } => {
            let k = scene
                .objects
                .iter()
                .filter(|x| matches!(x.kind, Kind::Axes { .. }))
                .position(|x| x.id == o.id)
                .unwrap_or(0);
            format!("Axes {}", k + 1)
        }
        Kind::Graph { expr, .. } => format!("Graph of {}", expr.trim()),
        Kind::DerivativeGraph { of, .. } => {
            // Use the source's content rather than "Graph of ..." so it reads "Derivative of sin(x)".
            let src = match scene.object(of) {
                Some(s) if s.label.as_deref().map(str::trim).is_some_and(|l| !l.is_empty()) => n(of),
                Some(s) => match &s.kind {
                    Kind::Graph { expr, .. } => expr.trim().to_string(),
                    _ => n(of),
                },
                None => of.clone(),
            };
            format!("Derivative of {src}")
        }
        Kind::Point { graph: Some(g), .. } => format!("Point on {}", n(g)),
        Kind::Point { on, .. } => format!("Point on {}", n(on)),
        Kind::Tangent { graph, .. } => format!("Tangent to {}", n(graph)),
        Kind::Trace { graph, .. } => format!("Trace of {}", n(graph)),
        Kind::Polygon { points, .. } => format!("Polygon ({} points)", points.len()),
        Kind::Segment { .. } => "Line segment".into(),
        Kind::Icon { source: Some(src), .. } => format!("Icon: {}", src.rsplit(':').next().unwrap_or(src).trim_end_matches(".svg")),
        Kind::Icon { .. } => "Icon".into(),
        Kind::Group { children } => format!("Group ({} objects)", children.len()),
        Kind::Parametric { .. } => "Parametric curve".into(),
        Kind::Polyline { points, .. } => format!("Polyline ({} points)", points.len()),
        Kind::RightAngle { .. } => "Right-angle marker".into(),
        Kind::Field { mode, expr, .. } if mode == "slope" => format!("Slope field y' = {}", expr.trim()),
        Kind::Field { expr, .. } => format!("Contours of {}", expr.trim()),
        Kind::Math { tex, .. } => {
            let t = truncate(tex);
            if t.is_empty() { "Math".into() } else { format!("Math: {t}") }
        }
        Kind::Text { text, .. } => {
            let t = truncate(text);
            if t.is_empty() { "Text".into() } else { t }
        }
    }
}

/// id -> display name for every object.
pub fn display_names(scene: &Scene) -> BTreeMap<String, String> {
    scene.objects.iter().map(|o| (o.id.clone(), display_name(scene, &o.id))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(objs: &str) -> Scene {
        Scene::from_json(&format!(r#"{{"version":"0.1","duration":1,"objects":[{objs}]}}"#)).unwrap()
    }

    #[test]
    fn derived_names_for_every_kind() {
        let s = scene(
            r#"{"id":"a1","type":"axes","x_range":[-1,1,1],"y_range":[-1,1,1],"rect":[0,0,10,10]},
               {"id":"a2","type":"axes","x_range":[-1,1,1],"y_range":[-1,1,1],"rect":[0,0,10,10]},
               {"id":"g","type":"graph","on":"a1","expr":"sin(x)"},
               {"id":"d","type":"derivative_graph","on":"a2","of":"g"},
               {"id":"p","type":"point","on":"a1","graph":"g","x":"0"},
               {"id":"t","type":"tangent","on":"a1","graph":"g","x":"0","length":10},
               {"id":"r","type":"trace","on":"a1","graph":"g","x_from":"0","x_to":"1"},
               {"id":"x","type":"text","text":"A very long caption that goes on and on","pos":[0,0],"size":10},
               {"id":"pg","type":"polygon","on":"a1","points":[["0","0"],["1","0"],["0","1"]],"closed":true},
               {"id":"sg","type":"segment","on":"a1","from":["0","0"],"to":["1","1"]},
               {"id":"ra","type":"right_angle","on":"a1","at":["0","0"],"dir1":["1","0"],"dir2":["0","1"],"size":20},
               {"id":"gr","type":"group","children":["pg","sg"]},
               {"id":"pa","type":"parametric","on":"a1","x":"cos(s)","y":"sin(s)","s_range":[0,6.28]},
               {"id":"pl","type":"polyline","points":[["0","0"],["1","1"]]},
               {"id":"l","type":"graph","on":"a1","expr":"x","label":"Line"},
               {"id":"dl","type":"derivative_graph","on":"a2","of":"l"}"#,
        );
        let n = display_names(&s);
        assert_eq!(n["a1"], "Axes 1");
        assert_eq!(n["a2"], "Axes 2");
        assert_eq!(n["g"], "Graph of sin(x)");
        assert_eq!(n["d"], "Derivative of sin(x)");
        assert_eq!(n["p"], "Point on Graph of sin(x)");
        assert_eq!(n["t"], "Tangent to Graph of sin(x)");
        assert_eq!(n["r"], "Trace of Graph of sin(x)");
        assert!(n["x"].starts_with("A very long caption") && n["x"].chars().count() <= 28, "{}", n["x"]);
        assert_eq!(n["pg"], "Polygon (3 points)");
        assert_eq!(n["sg"], "Line segment");
        assert_eq!(n["ra"], "Right-angle marker");
        assert_eq!(n["gr"], "Group (2 objects)");
        assert_eq!(n["pa"], "Parametric curve");
        assert_eq!(n["pl"], "Polyline (2 points)");
        assert_eq!(n["l"], "Line");
        assert_eq!(n["dl"], "Derivative of Line");
    }
}
