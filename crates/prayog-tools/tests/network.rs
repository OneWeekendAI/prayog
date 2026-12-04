//! network: closed-form graph checks (pure functions and through the tool interface).
use prayog_tools::tools::network::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(args: Value) -> String {
    let mut s = setup();
    call(&mut s, "network", args).err().expect("should fail").to_string()
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn k5() -> Vec<(usize, usize)> {
    (0..5).flat_map(|i| (i + 1..5).map(move |j| (i, j))).collect()
}
/// 0-1:4, 0-2:1, 2-1:2, 1-3:1, 2-3:5, 3-4:3, 0-4:6
fn classic() -> Vec<(usize, usize, f64)> {
    vec![(0, 1, 4.0), (0, 2, 1.0), (2, 1, 2.0), (1, 3, 1.0), (2, 3, 5.0), (3, 4, 3.0), (0, 4, 6.0)]
}
fn dist(a: P2, b: P2) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
const RECT: [f64; 4] = [160.0, 100.0, 960.0, 540.0];

#[test]
fn k5_counts_and_handshake() {
    let e = k5();
    assert_eq!(e.len(), 10);
    assert_eq!(degrees(5, &e), vec![4; 5]);
    assert_eq!(components(5, &e), 1);
    assert!(has_cycle(5, &e, false));
    let c6: Vec<(usize, usize)> = (0..6).map(|i| (i, (i + 1) % 6)).collect();
    assert_eq!(c6.len(), 6);
    assert!(has_cycle(6, &c6, false));
    assert_eq!(degrees(6, &c6), vec![2; 6]);
    let path: Vec<(usize, usize)> = (0..5).map(|i| (i, i + 1)).collect();
    assert!(!has_cycle(6, &path, false));
    for (n, ed) in [(5, e), (6, c6), (6, path)] {
        assert_eq!(degrees(n, &ed).iter().sum::<usize>(), 2 * ed.len());
    }
    assert_eq!(components(6, &[(0, 1), (2, 3)]), 4);
    // directed: a 3-cycle vs a DAG
    assert!(has_cycle(3, &[(0, 1), (1, 2), (2, 0)], true));
    assert!(!has_cycle(3, &[(0, 1), (1, 2), (0, 2)], true));
}

#[test]
fn k5_through_the_tool() {
    let mut s = setup();
    let ids = ["a", "b", "c", "d", "e"];
    let edges: Vec<Value> = k5().iter().map(|&(i, j)| json!([ids[i], ids[j]])).collect();
    let o = run(&mut s, "network", json!({"nodes": ids, "edges": edges, "id": "g"}));
    assert_eq!((o.data["nodes"].as_u64(), o.data["edges"].as_u64(), o.data["components"].as_u64()), (Some(5), Some(10), Some(1)));
    for id in ids {
        assert_eq!(o.data["degrees"][id], 4);
    }
    assert_eq!(o.data["has_cycle"], true);
    assert!(has(&s, "g_n5") && has(&s, "g_e10") && has(&s, "g_t1") && has(&s, "g"));
}

#[test]
fn dijkstra_classic() {
    let e = classic();
    // 0 -> 4: the direct edge (6) beats 0-2-1-3-4 (1+2+1+3 = 7)
    assert_eq!(shortest_path(5, &e, false, 0, 4), Some((vec![0, 4], 6.0)));
    // 0 -> 3: 0-2-1-3 = 1+2+1 = 4 (direct 0-1-3 = 5, 0-2-3 = 6)
    assert_eq!(shortest_path(5, &e, false, 0, 3), Some((vec![0, 2, 1, 3], 4.0)));
    // CLRS directed example: s,t,x,y,z = 0..4, shortest s->z is s-y-z = 7, s->x is s-y-t-x = 9
    let d = vec![(0, 1, 10.0), (0, 3, 5.0), (1, 3, 2.0), (1, 2, 1.0), (3, 1, 3.0), (3, 2, 9.0), (3, 4, 2.0), (2, 4, 4.0), (4, 2, 6.0), (4, 0, 7.0)];
    assert_eq!(shortest_path(5, &d, true, 0, 4), Some((vec![0, 3, 4], 7.0)));
    assert_eq!(shortest_path(5, &d, true, 0, 2), Some((vec![0, 3, 1, 2], 9.0)));
    assert_eq!(shortest_path(3, &[(0, 1, 1.0)], false, 0, 2), None);
    // unweighted = fewest edges
    let u: Vec<(usize, usize, f64)> = vec![(0, 1, 1.0), (1, 2, 1.0), (2, 3, 1.0), (0, 3, 1.0)];
    assert_eq!(shortest_path(4, &u, false, 0, 3).unwrap().1, 1.0);
}

#[test]
fn kruskal_total() {
    let (chosen, total) = mst(5, &classic());
    assert_eq!(total, 7.0); // 1 + 1 + 2 + 3
    assert_eq!(chosen.len(), 4);
    assert_eq!(chosen, vec![1, 3, 2, 5]);
}

#[test]
fn bfs_on_a_tree() {
    // 0 - {1, 2}; 1 - {3, 4}; 2 - {5}
    let t = [(0, 1), (0, 2), (1, 3), (1, 4), (2, 5)];
    assert_eq!(bfs_order(6, &t, false, 0), vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(bfs_order(6, &t, false, 1), vec![1, 0, 3, 4, 2, 5]);
    assert_eq!(bfs_order(6, &t, true, 2), vec![2, 5]);
}

#[test]
fn circular_layout_is_regular() {
    for n in [3usize, 5, 8] {
        let p = layout_circular(n, RECT, 40.0);
        let c = (RECT[0] + RECT[2] / 2.0, RECT[1] + RECT[3] / 2.0);
        let r0 = dist(p[0], c);
        assert!((r0 - (270.0 - 40.0)).abs() < 1e-9);
        for i in 0..n {
            assert!((dist(p[i], c) - r0).abs() < 1e-9, "equal radius");
            let (a, b) = ((p[i].1 - c.1).atan2(p[i].0 - c.0), (p[(i + 1) % n].1 - c.1).atan2(p[(i + 1) % n].0 - c.0));
            let d = (b - a).rem_euclid(std::f64::consts::TAU);
            assert!((d - std::f64::consts::TAU / n as f64).abs() < 1e-9, "angular spacing 2pi/n");
        }
    }
}

#[test]
fn force_layout_deterministic_spread_and_inside() {
    let mut e = k5();
    e.extend([(4, 5), (5, 6), (6, 7)]);
    let a = layout_force(8, &e, RECT, 40.0, 300);
    let b = layout_force(8, &e, RECT, 40.0, 300);
    assert_eq!(a, b);
    for i in 0..8 {
        assert!(a[i].0 >= RECT[0] + 40.0 - 1e-6 && a[i].0 <= RECT[0] + RECT[2] - 40.0 + 1e-6);
        assert!(a[i].1 >= RECT[1] + 40.0 - 1e-6 && a[i].1 <= RECT[1] + RECT[3] - 40.0 + 1e-6);
        for j in 0..i {
            assert!(dist(a[i], a[j]) > 50.0, "nodes {i} and {j} too close: {}", dist(a[i], a[j]));
        }
    }
    // through the tool: identical positions twice
    let mut s = setup();
    let args = json!({"nodes": ["a", "b", "c", "d"], "edges": [["a", "b"], ["b", "c"], ["c", "d"], ["a", "c"]], "layout": "force"});
    let x = run(&mut s, "network", args.clone());
    let y = run(&mut s, "network", args);
    assert_eq!(x.data["positions"], y.data["positions"]);
}

#[test]
fn bond_order_gives_parallel_segments() {
    for order in 1u8..=3 {
        let segs = edge_segments((100.0, 100.0), 20.0, (300.0, 200.0), 20.0, order, 10.0, 0.0);
        assert_eq!(segs.len(), order as usize);
        let dir = (200.0, 100.0);
        let cross = |s: &(P2, P2)| ((s.1 .0 - s.0 .0) * dir.1 - (s.1 .1 - s.0 .1) * dir.0).abs();
        for s in &segs {
            assert!(cross(s) < 1e-6, "parallel to the centre line");
        }
        if order >= 2 {
            let len = (dir.0 as f64).hypot(dir.1);
            let d = ((segs[1].0 .0 - segs[0].0 .0) * dir.1 - (segs[1].0 .1 - segs[0].0 .1) * dir.0).abs() / len;
            assert!((d - 10.0).abs() < 1e-9, "gap {d}");
        }
    }
    let mut s = setup();
    run(&mut s, "network", json!({"nodes": ["C", "O"], "edges": [{"from": "C", "to": "O", "order": 2}], "id": "m"}));
    assert!(has(&s, "m_e1") && has(&s, "m_e1_2") && !has(&s, "m_e1_3"));
}

#[test]
fn highlight_shortest_mst_bfs_through_the_tool() {
    let mut s = setup();
    let names = ["0", "1", "2", "3", "4"];
    let edges: Vec<Value> = classic().iter().map(|&(a, b, w)| json!([names[a], names[b], w])).collect();
    let o = run(&mut s, "network", json!({"nodes": names, "edges": edges, "layout": "force", "highlight": {"shortest": ["0", "3"]}, "mst": true, "bfs": "0", "id": "g"}));
    assert_eq!(o.data["shortest"], json!({"path": ["0", "2", "1", "3"], "length": 4.0}));
    assert_eq!(o.data["mst"]["total_weight"], 7.0);
    assert_eq!(o.data["mst"]["edges"].as_array().unwrap().len(), 4);
    assert_eq!(o.data["bfs"], json!(["0", "1", "2", "4", "3"]));
    assert!(has(&s, "g_h1") && has(&s, "g_h11") && !has(&s, "g_h12"));
    let end = o.data["end"].as_f64().unwrap();
    assert!(end > o.data["start"].as_f64().unwrap() + 2.0);
}

#[test]
fn manual_layout_and_objects() {
    let mut s = setup();
    let o = run(&mut s, "network", json!({
        "nodes": [{"id": "h1", "label": "H", "at": [300, 300], "r": 18, "color": "b"}, {"id": "o", "label": "O", "at": [400, 300], "color": "bad"}, {"id": "h2", "at": [450, 380]}],
        "edges": [{"from": "h1", "to": "o", "dashed": true}, {"from": "o", "to": "h2", "color": "c"}],
        "layout": "manual", "directed": true}));
    assert_eq!(o.data["positions"]["o"], json!([400.0, 300.0]));
}

#[test]
fn errors() {
    assert!(fail(json!({"nodes": ["a", "b"], "edges": [["a", "z"]]})).contains("unknown node `z`"));
    assert!(fail(json!({"nodes": ["a", "a"]})).contains("duplicate node id"));
    let many: Vec<String> = (0..41).map(|i| format!("n{i}")).collect();
    assert!(fail(json!({"nodes": many})).contains("at most 40"));
    assert!(fail(json!({"nodes": ["a"], "layout": "spiral"})).contains("unknown layout"));
    assert!(fail(json!({"nodes": ["a"], "layout": "manual"})).contains("no `at`"));
    assert!(fail(json!({"nodes": ["a", "b"], "edges": [{"from": "a", "to": "b", "order": 4}]})).contains("order"));
    assert!(fail(json!({"nodes": ["a", "b"], "edges": [["a", "b"]], "highlight": {"path": ["a", "b", "a", "x"]}})).contains("unknown node"));
    assert!(fail(json!({"nodes": ["a", "b", "c"], "edges": [["a", "b"]], "highlight": {"path": ["a", "c"]}})).contains("no edge"));
}

fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap_or_else(|| panic!("not a number: {v}"))
}

fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("missing {id}")).clone()
}

#[test]
fn self_loop_is_a_loop_anchored_at_its_node() {
    let mut s = setup();
    let nodes = json!([{"id": "a", "at": [400, 300], "r": 24}, {"id": "b", "at": [700, 300], "r": 24}]);
    run(&mut s, "network", json!({"nodes": nodes, "edges": [["a", "b"], ["a", "a", 3]], "layout": "manual", "directed": true, "id": "g"}));
    let l = obj(&s, "g_e2");
    let pts: Vec<(f64, f64)> = l["points"].as_array().unwrap().iter().map(|p| (num(&p[0]), num(&p[1]))).collect();
    assert!(pts.len() > 10, "a curve, not a segment");
    let d0 = dist(pts[0], (400.0, -300.0));
    assert!((d0 - 24.0).abs() < 1.0, "starts on the node rim, got {d0}");
    assert!(dist(*pts.last().unwrap(), (400.0, -300.0)) < 24.0 + 8.0, "ends at the node");
    assert!(pts.iter().map(|p| dist(*p, (400.0, -300.0))).fold(0.0, f64::max) > 24.0 + 20.0, "bulges outside the node");
    assert!(l.to_string().contains("end"), "arrowhead when directed: {l}");
    assert!(has(&s, "g_w2"), "weight label of the loop");
    // undirected: no arrow
    let mut s2 = setup();
    run(&mut s2, "network", json!({"nodes": nodes, "edges": [["a", "a"]], "layout": "manual", "id": "h"}));
    assert!(has(&s2, "h_e1") && !obj(&s2, "h_e1").to_string().contains("\"arrow\":\"end\""));
}

#[test]
fn style_flat_has_no_shadow_or_depth() {
    let args = |style: Value| json!({"nodes": ["a", "b", "c"], "edges": [["a", "b"], ["b", "c"]], "id": "g", "style": style});
    let mut s = setup();
    run(&mut s, "network", args(json!("flat")));
    let all = s.scene()["objects"].to_string();
    for w in ["shadow", "extrude", "raised"] {
        assert!(!all.contains(w), "flat must not contain {w}");
    }
    let mut s2 = setup();
    run(&mut s2, "network", json!({"nodes": ["a", "b", "c"], "edges": [["a", "b"]], "id": "g"}));
    assert!(s2.scene()["objects"].to_string().contains("shadow"), "default is 2.5d with a shadow");
    let mut s3 = setup();
    assert!(call(&mut s3, "network", args(json!("neon"))).is_err());
}
