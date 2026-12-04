//! nets / net3d: closed-form net areas, flat state coplanar, folded state equals the solid, hinges stay connected, the tool.
use prayog_tools::geom3d::*;
use prayog_tools::nets::*;
use prayog_tools::solids::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}
fn dm(kind: Kind, w: f64, d: f64, h: f64, r: f64, n: usize) -> Dims {
    Dims { kind, w, d, h, r, n }
}
fn plan(k: &Dims) -> NetPlan {
    net_plan(k, Vec3::new(0.7, -1.1, 0.0)).expect("net")
}
fn area_of(p: &[Vec<Vec3>]) -> f64 {
    p.iter().map(|f| poly_area(f)).sum()
}
fn solids() -> Vec<Dims> {
    vec![
        dm(Kind::Cube, 3.0, 3.0, 3.0, 0.0, 0),
        dm(Kind::Cuboid, 3.0, 2.0, 1.5, 0.0, 0),
        dm(Kind::Prism, 0.0, 0.0, 2.5, 1.2, 3),
        dm(Kind::Prism, 0.0, 0.0, 2.5, 1.2, 6),
        dm(Kind::Pyramid, 0.0, 0.0, 2.5, 1.5, 4),
        dm(Kind::Pyramid, 0.0, 0.0, 2.5, 1.5, 3),
        dm(Kind::Pyramid, 0.0, 0.0, 2.5, 1.5, 5),
    ]
}

#[test]
fn cube_net_is_six_squares() {
    let s = 3.0;
    let p = plan(&dm(Kind::Cube, s, s, s, 0.0, 0));
    assert_eq!(p.faces.len(), 6);
    let flat = p.pose(1.0);
    assert!(close(area_of(&flat), 6.0 * s * s), "area {}", area_of(&flat));
    for f in &flat {
        assert!(close(poly_area(f), s * s));
    }
}

#[test]
fn square_pyramid_net_area_is_base_plus_four_triangles() {
    // base side 6 (circumradius 3 sqrt 2), height 4: apothem 3, slant 5: s^2 + 2 s slant = 36 + 60 = 96
    let k = dm(Kind::Pyramid, 0.0, 0.0, 4.0, 3.0 * 2f64.sqrt(), 4);
    let p = plan(&k);
    assert_eq!(p.faces.len(), 5);
    let (s, slant) = (6.0, 5.0);
    assert!(close(area_of(&p.pose(1.0)), s * s + 2.0 * s * slant));
    for f in &p.pose(1.0)[1..] {
        assert!(close(poly_area(f), s * slant / 2.0));
    }
}

#[test]
fn prism_net_area_is_two_bases_plus_the_rectangles() {
    // triangular prism, base side 2, height 5: 2 sqrt 3 + 3 * 2 * 5
    let k = dm(Kind::Prism, 0.0, 0.0, 5.0, 2.0 / 3f64.sqrt(), 3);
    let p = plan(&k);
    assert_eq!(p.faces.len(), 5);
    assert!(close(area_of(&p.pose(1.0)), 2.0 * 3f64.sqrt() + 30.0));
    // hexagonal prism, side 1, height 2: 2 * 3 sqrt 3 / 2 + 6 * 2
    let p = plan(&dm(Kind::Prism, 0.0, 0.0, 2.0, 1.0, 6));
    assert_eq!(p.faces.len(), 8);
    assert!(close(area_of(&p.pose(1.0)), 3.0 * 3f64.sqrt() + 12.0));
}

#[test]
fn flat_state_is_coplanar_at_the_base_height() {
    for k in solids() {
        let p = net_plan(&k, Vec3::new(0.7, -1.1, 0.25)).unwrap();
        for f in p.pose(1.0) {
            for v in f {
                assert!((v.z - 0.25).abs() < 1e-9, "{:?} z = {}", k.kind, v.z);
            }
        }
    }
}

#[test]
fn area_is_invariant_and_equals_the_surface_area_at_every_stage() {
    for k in solids() {
        let p = plan(&k);
        let (_, s) = mensuration(&k);
        for i in 0..=10 {
            let a = area_of(&p.pose(i as f64 / 10.0));
            assert!(close(a, s), "{:?} t={i}: {a} vs {s}", k.kind);
        }
        assert!(close(p.area(), s));
    }
}

#[test]
fn folded_state_matches_the_solid() {
    for k in solids() {
        let o = Vec3::new(0.7, -1.1, 0.0);
        let p = net_plan(&k, o).unwrap();
        let folded = p.pose(0.0);
        let solid = tessellate(&k, o, 32);
        // same vertices
        for f in &folded {
            for v in f {
                assert!(solid.iter().any(|sf| sf.pts.iter().any(|w| (*w - *v).len() < 1e-9)), "{:?}: {v:?} not a vertex of the solid", k.kind);
            }
        }
        // same enclosed volume and the same face count, faces wound outward
        let faces: Vec<Face> = folded.iter().cloned().map(Face::new).collect();
        let (v, _) = mensuration(&k);
        assert!(close(mesh_volume(&faces), v), "{:?} volume {} vs {v}", k.kind, mesh_volume(&faces));
        assert_eq!(faces.len(), solid.len(), "{:?}", k.kind);
    }
}

#[test]
fn faces_stay_hinged_to_their_parent_all_the_way() {
    for k in solids() {
        let p = plan(&k);
        for i in 0..=10 {
            let pose = p.pose(i as f64 / 10.0);
            for (j, f) in p.faces.iter().enumerate() {
                let Some(par) = f.parent else { continue };
                // the two hinge vertices of the child coincide with two vertices of the parent
                let shared = pose[j].iter().filter(|v| pose[par].iter().any(|w| (*w - **v).len() < 1e-9)).count();
                assert!(shared >= 2, "{:?} face {j} detached at step {i}", k.kind);
            }
        }
    }
}

#[test]
fn flat_net_faces_do_not_overlap_for_the_common_solids() {
    let inside = |p: Vec3, poly: &[Vec3]| -> bool {
        // point in convex polygon (all in z = const)
        let n = poly.len();
        let mut sign = 0.0;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let c = (b - a).cross(p - a).z;
            if c.abs() < 1e-9 {
                continue;
            }
            if sign == 0.0 {
                sign = c.signum();
            } else if c.signum() != sign {
                return false;
            }
        }
        true
    };
    for k in solids() {
        let flat = plan(&k).pose(1.0);
        for i in 0..flat.len() {
            let c = Face::new(flat[i].clone()).centroid();
            #[allow(clippy::needless_range_loop)]
            for j in 0..flat.len() {
                if i != j {
                    assert!(!inside(c, &flat[j]), "{:?}: face {i} centre inside face {j}", k.kind);
                }
            }
        }
    }
}

#[test]
fn curved_solids_have_no_net() {
    assert!(net_plan(&dm(Kind::Cylinder, 0.0, 0.0, 2.0, 1.0, 0), Vec3::ZERO).is_none());
    assert!(net_plan(&dm(Kind::Sphere, 0.0, 0.0, 0.0, 1.0, 0), Vec3::ZERO).is_none());
}

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}

#[test]
fn tool_reports_net_area_equal_to_surface_area() {
    let mut s = setup();
    let o = run(&mut s, "net3d", json!({"kind": "cube", "side": 3}));
    assert_eq!(o.data["faces"], 6);
    assert!(close(o.data["net_area"].as_f64().unwrap(), 54.0));
    assert!(close(o.data["surface_area"].as_f64().unwrap(), 54.0));
    assert_eq!(o.data["area_matches"], true);
    assert_eq!(o.data["frames"], 16);
    let o = run(&mut s, "net3d", json!({"id": "pyr", "kind": "pyramid", "side": 6, "height": 4, "progress": 1.0}));
    assert!(close(o.data["net_area"].as_f64().unwrap(), 36.0 + 2.0 * 6.0 * (16.0f64 + 9.0).sqrt()));
    assert_eq!(o.data["frames"], 1);
    let o = run(&mut s, "net3d", json!({"id": "pr", "kind": "prism", "sides": 3, "side": 2, "height": 5, "animate": {"frames": 4, "duration": 2}}));
    assert!(close(o.data["net_area"].as_f64().unwrap(), 2.0 * 3f64.sqrt() + 30.0));
    assert_eq!(o.data["frames"], 4);
}

#[test]
fn tool_rejects_curved_and_bad_input() {
    let mut s = setup();
    assert!(call(&mut s, "net3d", json!({"kind": "sphere"})).is_err());
    assert!(call(&mut s, "net3d", json!({"kind": "cube", "progress": 1.5})).is_err());
    assert!(call(&mut s, "net3d", json!({"kind": "dodecahedron"})).is_err());
}
