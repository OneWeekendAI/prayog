//! solid3d / solids: exact closed forms, tessellation sanity (divergence-theorem volume, outward normals), depth order, the tool.
use prayog_tools::geom3d::*;
use prayog_tools::solids::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}
fn dm(kind: Kind, w: f64, d: f64, h: f64, r: f64, n: usize) -> Dims {
    Dims { kind, w, d, h, r, n }
}

#[test]
fn closed_forms_are_exact() {
    let (v, s) = mensuration(&dm(Kind::Cube, 3.0, 3.0, 3.0, 0.0, 0));
    assert!(close(v, 27.0) && close(s, 54.0), "cube {v} {s}");
    let (v, s) = mensuration(&dm(Kind::Cuboid, 2.0, 3.0, 4.0, 0.0, 0));
    assert!(close(v, 24.0) && close(s, 52.0), "cuboid {v} {s}");
    let (v, s) = mensuration(&dm(Kind::Cylinder, 0.0, 0.0, 4.0, 2.0, 0));
    assert!(close(v, 16.0 * PI) && close(s, 24.0 * PI), "cylinder {v} {s}");
    let (v, s) = mensuration(&dm(Kind::Sphere, 0.0, 0.0, 0.0, 3.0, 0));
    assert!(close(v, 36.0 * PI) && close(s, 36.0 * PI), "sphere {v} {s}");
    // 3-4-5 cone: r 3, h 4, slant 5: V = 12 pi, S = pi r (r + l) = 24 pi
    let (v, s) = mensuration(&dm(Kind::Cone, 0.0, 0.0, 4.0, 3.0, 0));
    assert!(close(v, 12.0 * PI) && close(s, 24.0 * PI), "cone {v} {s}");
    // square pyramid, base side 6 (circumradius 3 sqrt 2), height 4: apothem 3, slant 5: V = 48, S = 36 + 4 * 6 * 5 / 2 = 96
    let r = 3.0 * 2f64.sqrt();
    let (v, s) = mensuration(&dm(Kind::Pyramid, 0.0, 0.0, 4.0, r, 4));
    assert!(close(v, 48.0) && close(s, 96.0), "pyramid {v} {s}");
    // triangular prism, base side 2 (circumradius 2/sqrt 3), height 5: A = sqrt 3, V = 5 sqrt 3, S = 2 sqrt 3 + 30
    let r = 2.0 / 3f64.sqrt();
    let (v, s) = mensuration(&dm(Kind::Prism, 0.0, 0.0, 5.0, r, 3));
    assert!(close(v, 5.0 * 3f64.sqrt()) && close(s, 2.0 * 3f64.sqrt() + 30.0), "prism {v} {s}");
    // hexagonal prism, side 1, height 2: A = 3 sqrt3 / 2
    let (v, s) = mensuration(&dm(Kind::Prism, 0.0, 0.0, 2.0, 1.0, 6));
    assert!(close(v, 3.0 * 3f64.sqrt()) && close(s, 3.0 * 3f64.sqrt() + 12.0), "hex prism {v} {s}");
}

fn all_kinds() -> Vec<Dims> {
    vec![
        dm(Kind::Cube, 2.0, 2.0, 2.0, 0.0, 0),
        dm(Kind::Cuboid, 3.0, 2.0, 1.5, 0.0, 0),
        dm(Kind::Prism, 0.0, 0.0, 2.5, 1.2, 3),
        dm(Kind::Prism, 0.0, 0.0, 2.5, 1.2, 6),
        dm(Kind::Cylinder, 0.0, 0.0, 2.5, 1.2, 0),
        dm(Kind::Cone, 0.0, 0.0, 2.5, 1.2, 0),
        dm(Kind::Sphere, 0.0, 0.0, 0.0, 1.5, 0),
        dm(Kind::Pyramid, 0.0, 0.0, 2.5, 1.5, 4),
        dm(Kind::Pyramid, 0.0, 0.0, 2.5, 1.5, 5),
    ]
}

#[test]
fn tessellated_volume_matches_the_closed_form() {
    for k in all_kinds() {
        let faces = tessellate(&k, Vec3::new(1.5, -2.0, 0.3), 96);
        // volume is translation invariant for a closed mesh
        let (v, s) = mensuration(&k);
        let (mv, ms) = (mesh_volume(&faces), mesh_area(&faces));
        let flat = !matches!(k.kind, Kind::Cylinder | Kind::Cone | Kind::Sphere);
        let tol = if flat { 1e-9 } else { 0.01 };
        assert!((mv - v).abs() <= tol * v, "{:?}: mesh volume {mv} vs {v}", k.kind);
        assert!((ms - s).abs() <= tol.max(1e-9) * s, "{:?}: mesh area {ms} vs {s}", k.kind);
    }
}

#[test]
fn face_normals_point_outward() {
    for k in all_kinds() {
        let o = Vec3::new(0.0, 0.0, 0.0);
        let faces = tessellate(&k, o, 48);
        // every solid here is convex: the interior point (centroid of all vertices) sees every face's normal pointing away
        let all: Vec<Vec3> = faces.iter().flat_map(|f| f.pts.iter().copied()).collect();
        let inside = all.iter().fold(Vec3::ZERO, |a, p| a + *p) * (1.0 / all.len() as f64);
        for f in &faces {
            assert!(f.normal().dot(f.centroid() - inside) > 0.0, "{:?}: a face points inwards", k.kind);
            if let Some(vn) = &f.normals {
                assert!(vn.iter().all(|n| n.dot(f.normal()) > 0.0), "{:?}: shading normal disagrees with winding", k.kind);
            }
        }
        // closed mesh: every edge is shared by exactly two faces
        let mut count = std::collections::HashMap::new();
        for f in &faces {
            for i in 0..f.pts.len() {
                let (a, b) = (f.pts[i], f.pts[(i + 1) % f.pts.len()]);
                let key = |p: Vec3| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64, (p.z * 1e6).round() as i64);
                let e = if key(a) < key(b) { (key(a), key(b)) } else { (key(b), key(a)) };
                *count.entry(e).or_insert(0) += 1;
            }
        }
        assert!(count.values().all(|c| *c == 2), "{:?}: open mesh", k.kind);
    }
}

fn cam(az: f64) -> Camera {
    Camera { target: Vec3::new(0.0, 0.0, 1.0), distance: 14.0, azimuth_deg: az, elevation_deg: 25.0, fov_deg: 35.0, projection: Projection::Perspective, viewport: Viewport { cx: 640.0, cy: 360.0, w: 1280.0, h: 720.0 } }
}

#[test]
fn front_faces_are_drawn_after_back_faces() {
    // all six faces of a cube (no culling): the face nearest the camera is drawn last, the farthest first
    let k = dm(Kind::Cube, 2.0, 2.0, 2.0, 0.0, 0);
    let mut m = Mesh::new(tessellate(&k, Vec3::new(0.0, 0.0, 0.0), 12), [100, 100, 100]);
    m.cull = Cull::None;
    let mut sc = Scene3d::new(Vec3::new(0.0, 0.0, 1.0), true);
    sc.add_mesh(m);
    let c = cam(0.0); // eye on +x
    let items = sc.render(&c);
    assert_eq!(items.len(), 6);
    assert!(items.windows(2).all(|w| w[0].depth >= w[1].depth), "far to near");
    let last = if let Draw::Polygon { pts, .. } = &items[5].draw { pts.clone() } else { panic!() };
    let first = if let Draw::Polygon { pts, .. } = &items[0].draw { pts.clone() } else { panic!() };
    let cx = |p: &Vec<[f64; 2]>| p.iter().map(|q| q[0]).sum::<f64>() / p.len() as f64;
    // the +x face seen head-on is the near one: it fills the middle of the picture
    assert!(items[5].depth < items[0].depth);
    assert!((cx(&last) - 640.0).abs() < 200.0 && (cx(&first) - 640.0).abs() < 200.0);
}

#[test]
fn closed_solid_shows_only_front_faces_and_a_near_solid_covers_a_far_one() {
    let k = dm(Kind::Cube, 2.0, 2.0, 2.0, 0.0, 0);
    let mut sc = Scene3d::new(Vec3::new(0.0, 0.0, 1.0), true);
    let mut far = Mesh::new(tessellate(&k, Vec3::new(-4.0, 0.0, 0.0), 12), [10, 10, 250]);
    let mut near = Mesh::new(tessellate(&k, Vec3::new(4.0, 0.0, 0.0), 12), [250, 10, 10]);
    far.compact = true;
    near.compact = true;
    // listed near first on purpose
    sc.add_mesh(near);
    sc.add_mesh(far);
    let items = sc.render(&cam(0.0));
    let fills: Vec<Rgb> = items.iter().filter_map(|i| if let Draw::Polygon { fill, .. } = &i.draw { Some(*fill) } else { None }).collect();
    assert!(fills.len() <= 6, "back faces culled: {}", fills.len());
    let blue_last = fills.iter().rposition(|f| *f == [10, 10, 250]).unwrap();
    let red_first = fills.iter().position(|f| *f == [250, 10, 10]).unwrap();
    assert!(blue_last < red_first, "all of the far (blue) cube is drawn before the near (red) one");
}

#[test]
fn a_compact_solid_is_drawn_as_one_unit_next_to_a_long_neighbour() {
    // a long box pointing at the camera and a cube beside it: per-face centroid sorting would interleave their faces
    let long = dm(Kind::Cuboid, 16.0, 1.0, 1.0, 0.0, 0);
    let cube = dm(Kind::Cube, 2.0, 2.0, 2.0, 0.0, 0);
    let mut sc = Scene3d::new(Vec3::new(0.0, 0.0, 1.0), true);
    for (k, o, c) in [(long, Vec3::new(0.0, -3.0, 0.0), [10, 10, 250]), (cube, Vec3::new(0.0, 0.0, 0.0), [250, 10, 10])] {
        let mut m = Mesh::new(tessellate(&k, o, 12), c);
        m.compact = true;
        sc.add_mesh(m);
    }
    let mut c = cam(20.0);
    c.target = Vec3::new(0.0, -1.5, 0.5);
    let fills: Vec<Rgb> = sc.render(&c).iter().filter_map(|i| if let Draw::Polygon { fill, .. } = &i.draw { Some(*fill) } else { None }).collect();
    for col in [[10, 10, 250], [250, 10, 10]] {
        let idx: Vec<usize> = fills.iter().enumerate().filter(|(_, f)| **f == col).map(|(i, _)| i).collect();
        assert!(idx.len() >= 2 && idx[idx.len() - 1] - idx[0] + 1 == idx.len(), "faces of {col:?} are not contiguous: {fills:?}");
    }
}

// ------------------------------------------------------------ the tool

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn objs(s: &Session) -> Vec<Value> {
    s.scene()["objects"].as_array().unwrap().clone()
}

#[test]
fn tool_returns_exact_values_texts_and_cas_agrees() {
    let mut s = setup();
    let o = run(
        &mut s,
        "solid3d",
        json!({"id": "s", "begin": 0, "solids": [
            {"kind": "cylinder", "radius": 2, "height": 4}, {"kind": "sphere", "radius": 3}, {"kind": "cube", "side": 3},
            {"kind": "cone", "radius": 3, "height": 4}, {"kind": "pyramid", "sides": 4, "side": 6, "height": 4}, {"kind": "prism", "sides": 6, "side": 1, "height": 2}, {"kind": "cuboid", "width": 2, "depth": 3, "height": 4}]}),
    );
    let sol = o.data["solids"].as_array().unwrap();
    let (v, a) = (|i: usize| sol[i]["volume"].as_f64().unwrap(), |i: usize| sol[i]["surface_area"].as_f64().unwrap());
    assert!(close(v(0), 16.0 * PI) && close(a(0), 24.0 * PI));
    assert!(close(a(1), 36.0 * PI) && close(v(2), 27.0) && close(a(2), 54.0));
    assert!(close(v(3), 12.0 * PI) && close(v(4), 48.0) && close(a(4), 96.0) && close(v(6), 24.0));
    assert!(sol.iter().all(|s| s["cas_check"] == true), "cas evaluator agrees: {sol:?}");
    assert_eq!(sol[0]["volume_text"], "V = 16π ≈ 50.27");
    assert_eq!(sol[0]["area_text"], "S = 24π ≈ 75.4");
    assert_eq!(sol[1]["volume_text"], "V = 36π ≈ 113.1");
    assert_eq!(sol[2]["volume_text"], "V = 27");
    let texts: Vec<String> = objs(&s).iter().filter(|v| v["type"] == "text").map(|v| v["text"].as_str().unwrap().to_string()).collect();
    for want in ["Cylinder", "Sphere", "V = 16π ≈ 50.27", "S = 54", "Pyramid"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
}

#[test]
fn tool_draws_shaded_lit_solid_with_shadow_and_depth_order() {
    let mut s = setup();
    run(&mut s, "solid3d", json!({"id": "s", "begin": 0, "solids": [{"kind": "sphere", "radius": 1.5, "color": "#5aa0ff"}]}));
    let all = objs(&s);
    assert_eq!(s.scene()["background"], "#070c1a");
    assert!(all.iter().any(|v| v["style"]["shadow"].is_object()), "soft shadow");
    // smooth shading: many distinct fills on the sphere
    let fills: std::collections::HashSet<String> = all.iter().filter(|v| v["type"] == "polygon").filter_map(|v| v["fill"].as_str().map(String::from)).collect();
    assert!(fills.len() > 25, "{} distinct fills", fills.len());
    let mut f = setup();
    run(&mut f, "solid3d", json!({"id": "s", "begin": 0, "style": "flat", "solids": [{"kind": "cube"}]}));
    assert!(!objs(&f).iter().any(|v| v["id"] == "s_bg"));
    assert!(!objs(&f).iter().any(|v| v["style"]["shadow"].is_object()));
}

#[test]
fn tool_rejects_bad_input() {
    let mut s = setup();
    for (args, want) in [
        (json!({"solids": []}), "1 to 8"),
        (json!({"solids": [{"kind": "torus"}]}), "unknown solid kind"),
        (json!({"solids": [{"kind": "sphere", "radius": -1}]}), "radius"),
        (json!({"solids": [{"kind": "prism", "sides": 2}]}), "sides"),
        (json!({"solids": [{"kind": "cube"}], "segments": 3}), "segments"),
        (json!({"solids": [{"kind": "cube"}], "style": "wire"}), "style"),
    ] {
        let e = call(&mut s, "solid3d", args).unwrap_err().to_string();
        assert!(e.contains(want), "{e}");
    }
    run(&mut s, "solid3d", json!({"id": "a", "begin": 0, "solids": [{"kind": "cube"}]}));
    assert!(call(&mut s, "solid3d", json!({"id": "a", "solids": [{"kind": "cube"}]})).is_err(), "id reuse");
}

#[test]
fn orbit_is_continuous_slices() {
    let mut s = setup();
    let o = run(&mut s, "solid3d", json!({"id": "s", "begin": 0, "segments": 12, "orbit": {"azimuth_to": 90, "duration": 1, "fps": 4}, "solids": [{"kind": "cone"}]}));
    assert_eq!(o.data["continuous"], true);
    let az = o.data["camera"]["azimuth"].as_f64().unwrap();
    assert_eq!(o.data["frames"].as_f64().unwrap(), ((90.0 - az).abs() / 15.0).ceil(), "slices of 15 degrees");
}

// ------------------------------------------------------------ faces present and outward, per kind

#[test]
fn every_solid_has_its_expected_faces_pointing_outward() {
    let seg = 24;
    let lat = seg * 3 / 4;
    // (dims, expected face count, expected area share of the base for the n-gon kinds)
    let cases: Vec<(Dims, usize)> = vec![
        (dm(Kind::Cube, 2.0, 2.0, 2.0, 0.0, 0), 6),
        (dm(Kind::Cuboid, 3.0, 2.0, 1.5, 0.0, 0), 6),
        (dm(Kind::Prism, 0.0, 0.0, 2.0, 1.0, 3), 5),
        (dm(Kind::Prism, 0.0, 0.0, 2.0, 1.0, 6), 8),
        (dm(Kind::Cylinder, 0.0, 0.0, 2.0, 1.0, 0), seg + 2),
        (dm(Kind::Cone, 0.0, 0.0, 2.0, 1.0, 0), seg + 1),
        (dm(Kind::Sphere, 0.0, 0.0, 0.0, 1.0, 0), seg * lat),
        (dm(Kind::Pyramid, 0.0, 0.0, 2.0, 1.0, 3), 4),
        (dm(Kind::Pyramid, 0.0, 0.0, 2.0, 1.0, 4), 5),
        (dm(Kind::Pyramid, 0.0, 0.0, 2.0, 1.0, 5), 6),
        (dm(Kind::Pyramid, 0.0, 0.0, 2.0, 1.0, 8), 9),
    ];
    for (k, want) in cases {
        let o = Vec3::new(2.0, -1.0, 0.5);
        let faces = tessellate(&k, o, seg);
        assert_eq!(faces.len(), want, "{:?} n={}: face count", k.kind, k.n);
        // interior point: on the axis at a quarter of the height (every solid here contains it); centre for the sphere
        let (_, h) = extent(&k);
        let inside = match k.kind {
            Kind::Cube | Kind::Cuboid | Kind::Prism | Kind::Cylinder => o + Vec3::new(0.0, 0.0, h / 2.0),
            Kind::Sphere => o + Vec3::new(0.0, 0.0, k.r),
            _ => o + Vec3::new(0.0, 0.0, h / 4.0),
        };
        for f in &faces {
            assert!(f.pts.len() >= 3, "{:?}: degenerate face", k.kind);
            assert!(f.normal().dot(f.centroid() - inside) > 0.0, "{:?} n={}: a face points inwards", k.kind, k.n);
        }
        if k.kind == Kind::Pyramid {
            // one flat base (normal -z, at z = o.z, n corners) and n triangles that all meet at the apex over the centre
            let base: Vec<&Face> = faces.iter().filter(|f| f.pts.len() == k.n && (f.normal() + Vec3::Z).len() < 1e-9).collect();
            assert_eq!(base.len(), 1, "one base");
            assert!((base[0].normal() + Vec3::Z).len() < 1e-9, "base faces down");
            assert!(base[0].pts.iter().all(|p| (p.z - o.z).abs() < 1e-12), "base is flat");
            let apex = Vec3::new(o.x, o.y, o.z + k.h);
            let tris: Vec<&Face> = faces.iter().filter(|f| f.pts.len() == 3 && (f.normal() + Vec3::Z).len() > 1e-9).collect();
            assert_eq!(tris.len(), k.n);
            assert!(tris.iter().all(|f| f.pts.iter().any(|p| (*p - apex).len() < 1e-12)), "every side face has the apex");
        }
    }
}

// ------------------------------------------------------------ depth order where centroid sorting fails

#[test]
fn a_small_face_far_over_a_large_floor_is_drawn_after_it() {
    // a long floor strip (centroid near the middle) and a small square floating just above its FAR end: by centroid
    // the small square is farther and would be drawn first, then covered by the floor
    let floor = Face::new(vec![Vec3::new(-10.0, -1.0, 0.0), Vec3::new(10.0, -1.0, 0.0), Vec3::new(10.0, 1.0, 0.0), Vec3::new(-10.0, 1.0, 0.0)]);
    let (x0, x1) = (-9.0, -8.0);
    let small = Face::new(vec![Vec3::new(x0, -0.3, 0.5), Vec3::new(x1, -0.3, 0.5), Vec3::new(x1, 0.3, 0.5), Vec3::new(x0, 0.3, 0.5)]);
    let mut sc = Scene3d::new(Vec3::Z, true);
    let mut a = Mesh::new(vec![floor], [10, 10, 250]);
    let mut b = Mesh::new(vec![small], [250, 10, 10]);
    for m in [&mut a, &mut b] {
        m.cull = Cull::None;
    }
    // small first in the list on purpose
    sc.add_mesh(b);
    sc.add_mesh(a);
    let c = Camera { target: Vec3::ZERO, distance: 30.0, azimuth_deg: 0.0, elevation_deg: 35.0, fov_deg: 35.0, projection: Projection::Orthographic, viewport: Viewport { cx: 640.0, cy: 360.0, w: 1280.0, h: 720.0 } };
    let items = sc.render(&c);
    let (dfloor, dsmall) = (items.iter().find(|i| matches!(&i.draw, Draw::Polygon { fill, .. } if *fill == [10, 10, 250])).unwrap().depth, items.iter().find(|i| matches!(&i.draw, Draw::Polygon { fill, .. } if *fill == [250, 10, 10])).unwrap().depth);
    assert!(dsmall > dfloor, "premise: the centroid of the small face is farther, so plain centroid order fails ({dsmall} vs {dfloor})");
    let fills: Vec<Rgb> = items.iter().filter_map(|i| if let Draw::Polygon { fill, .. } = &i.draw { Some(*fill) } else { None }).collect();
    assert_eq!(fills, vec![[10, 10, 250], [250, 10, 10]], "floor first, the small square on top of it");
}

#[test]
fn surface_labels_clear_the_mesh_outline() {
    let mut s = setup();
    run(&mut s, "surface3d", json!({"id": "sf", "begin": 0, "expr": "sin(x)*cos(y)", "resolution": 20, "camera": {"azimuth": 38, "elevation": 30}}));
    let all = objs(&s);
    // the surface polygons' bounding hull is approximated by the union of their point boxes per row: a label centre must not be
    // inside any surface polygon's box once it is a tick label (size 18 text)
    let polys: Vec<(f64, f64, f64, f64)> = all
        .iter()
        .filter(|v| v["type"] == "polygon" && v["id"].as_str().is_some_and(|i| i.starts_with("sf_") && i != "sf_bg") && v["fill_opacity"] == 1.0)
        .filter_map(|v| {
            let p = v["points"].as_array()?;
            let xs: Vec<f64> = p.iter().filter_map(|q| q[0].as_str()?.parse().ok()).collect();
            let ys: Vec<f64> = p.iter().filter_map(|q| q[1].as_str()?.parse().ok()).collect();
            if xs.len() != 4 {
                return None;
            }
            Some((xs.iter().cloned().fold(f64::MAX, f64::min), xs.iter().cloned().fold(f64::MIN, f64::max), ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max)))
        })
        .collect();
    assert!(polys.len() > 100, "{} surface quads", polys.len());
    let ticks: Vec<&Value> = all.iter().filter(|v| v["type"] == "text" && v["size"] == 18.0).collect();
    assert!(!ticks.is_empty());
    for t in ticks {
        let (x, y) = (t["pos"][0].as_f64().unwrap(), -(t["pos"][1].as_f64().unwrap()));
        assert!(!polys.iter().any(|b| x >= b.0 && x <= b.1 && y >= b.2 && y <= b.3), "tick label {} sits on the surface", t["text"]);
    }
}
