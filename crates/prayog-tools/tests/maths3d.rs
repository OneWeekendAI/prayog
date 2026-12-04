//! surface3d / revolve3d: closed-form volumes, sample values, colour maps, mesh orientation, depth order, NaN dropping, the tools.
use prayog_core::expr::Expr;
use prayog_tools::geom3d::*;
use prayog_tools::solids::mesh_volume;
use prayog_tools::surfaces::*;
use prayog_tools::tools::revolve3d::volume;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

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
fn vol(src: &str, a: f64, b: f64, axis: Axis) -> prayog_tools::tools::revolve3d::Volume {
    volume(&Expr::parse(src).unwrap(), a, b, axis).unwrap()
}

// ------------------------------------------------------------ revolve: volume

#[test]
fn volume_by_discs_matches_closed_forms() {
    let v = vol("x", 0.0, 2.0, Axis::X);
    assert!((v.numeric - 8.0 * PI / 3.0).abs() < 1e-6, "{}", v.numeric);
    assert_eq!(v.text.as_deref(), Some("8π/3"));
    assert_eq!(v.cas_ok, Some(true));
    // sphere of radius 2
    let v = vol("sqrt(4 - x^2)", -2.0, 2.0, Axis::X);
    assert!((v.numeric - 32.0 * PI / 3.0).abs() < 1e-6, "{}", v.numeric);
    assert_eq!(v.text.as_deref(), Some("32π/3"));
    // the two examples of the spec
    assert_eq!(vol("sqrt(x)", 0.0, 4.0, Axis::X).text.as_deref(), Some("8π"));
    assert_eq!(vol("x", 0.0, 1.0, Axis::X).text.as_deref(), Some("π/3"));
    // shells: y = x about the y-axis on [0, 1]: 2 pi / 3
    let v = vol("x", 0.0, 1.0, Axis::Y);
    assert!((v.numeric - 2.0 * PI / 3.0).abs() < 1e-6);
    assert_eq!(v.text.as_deref(), Some("2π/3"));
    // not a polynomial: numeric only, pi^2 / 2
    let v = vol("sin(x)", 0.0, PI, Axis::X);
    assert!(v.exact.is_none() && v.text.is_none());
    assert!((v.numeric - PI * PI / 2.0).abs() < 1e-6, "{}", v.numeric);
}

#[test]
fn revolved_mesh_is_closed_and_outward() {
    // the divergence-theorem volume of the mesh is positive only when every face is wound outward
    let cone = revolve_faces(Axis::X, &profile(&Expr::parse("x").unwrap(), 0.0, 2.0, 40).unwrap(), TAU, 96);
    let want = 8.0 * PI / 3.0;
    assert!((mesh_volume(&cone) - want).abs() < 0.01 * want, "{} vs {want}", mesh_volume(&cone));
    let sphere = revolve_faces(Axis::X, &profile(&Expr::parse("sqrt(4-x^2)").unwrap(), -2.0, 2.0, 60).unwrap(), TAU, 96);
    let want = 32.0 * PI / 3.0;
    assert!((mesh_volume(&sphere) - want).abs() < 0.01 * want);
    // a quarter turn with the two cut faces: still closed, a quarter of the volume
    let q = revolve_faces(Axis::X, &profile(&Expr::parse("sqrt(4-x^2)").unwrap(), -2.0, 2.0, 60).unwrap(), TAU / 4.0, 24);
    assert!((mesh_volume(&q) - want / 4.0).abs() < 0.01 * want, "{}", mesh_volume(&q));
    // shell solid (y = x on [0.5, 2] about y): V = 2 pi (8 - 0.125) / 3
    let shell = revolve_faces(Axis::Y, &profile(&Expr::parse("x").unwrap(), 0.5, 2.0, 40).unwrap(), TAU, 96);
    let want = 2.0 * PI * (8.0 - 0.125) / 3.0;
    assert!((mesh_volume(&shell) - want).abs() < 0.01 * want, "{} vs {want}", mesh_volume(&shell));
}

// ------------------------------------------------------------ surface: samples, colours, order, NaN

#[test]
fn paraboloid_samples_and_range_are_exact() {
    let e = parse_xy("x^2 + y^2").unwrap();
    assert_eq!(eval_xy(&e, 1.5, -2.0), 6.25);
    let g = sample(&e, [-2.0, 2.0], [-2.0, 2.0], 8);
    assert_eq!(g.z.len(), 81);
    // (x, y) = (1, -1.5): 1 + 2.25
    assert_eq!((g.xi(6), g.yj(1), g.at(6, 1)), (1.0, -1.5, 3.25));
    assert_eq!(g.at(4, 4), 0.0);
    assert_eq!(g.z_range(), Some((0.0, 8.0)));
    // an asymmetric function pins down which argument is x and which is y, and the grid's i / j order
    let a = parse_xy("x + 10*y").unwrap();
    assert_eq!(eval_xy(&a, 1.0, 2.0), 21.0);
    let ga = sample(&a, [0.0, 4.0], [0.0, 2.0], 4);
    assert_eq!((ga.at(3, 1), ga.pt(3, 1)), (3.0 + 5.0, Vec3::new(3.0, 0.5, 8.0)));
    assert!(parse_xy("x + w").is_err());
}

#[test]
fn colormap_ends_and_order() {
    assert_eq!(colormap("viridis", 0.0), Some([68, 1, 84]));
    assert_eq!(colormap("viridis", 1.0), Some([253, 231, 37]));
    assert_eq!(colormap("coolwarm", 0.0), Some([59, 76, 192]));
    assert_eq!(colormap("viridis", f64::NAN), colormap("viridis", 0.0));
    assert!(colormap("rainbow", 0.5).is_none());
    // green rises along viridis
    let gs: Vec<u8> = (0..=10).map(|i| colormap("viridis", i as f64 / 10.0).unwrap()[1]).collect();
    assert!(gs.windows(2).all(|w| w[0] <= w[1]), "{gs:?}");
}

#[test]
fn non_finite_samples_drop_their_faces() {
    let map = |t: f64| colormap("viridis", t).unwrap();
    // sqrt(x) is NaN for x < 0: of 8 x 8 cells over [-2,2]^2 the 4 columns left of 0 go
    let g = sample(&parse_xy("sqrt(x)").unwrap(), [-2.0, 2.0], [-2.0, 2.0], 8);
    let (faces, dropped) = surface_faces(&g, &map, g.z_range().unwrap());
    assert_eq!((faces.len(), dropped), (32, 32));
    // 1 / x is infinite at x = 0: the two columns touching x = 0 go
    let g = sample(&parse_xy("1/x").unwrap(), [-1.0, 1.0], [-1.0, 1.0], 4);
    let (faces, dropped) = surface_faces(&g, &map, g.z_range().unwrap());
    assert_eq!((faces.len(), dropped), (8, 8));
    assert!(faces.iter().all(|f| f.pts.iter().all(|p| p.z.is_finite())));
}

#[test]
fn surface_quads_are_drawn_far_to_near() {
    let map = |t: f64| colormap("viridis", t).unwrap();
    let g = sample(&parse_xy("x*y/4").unwrap(), [-3.0, 3.0], [-3.0, 3.0], 12);
    let (faces, _) = surface_faces(&g, &map, g.z_range().unwrap());
    let mut m = Mesh::new(faces, [90, 160, 255]);
    m.cull = Cull::None;
    let mut sc = Scene3d::new(Vec3::new(-0.4, 0.3, 0.8).norm(), true);
    sc.add_mesh(m);
    let cam = Camera { target: Vec3::ZERO, distance: 14.0, azimuth_deg: 20.0, elevation_deg: 30.0, fov_deg: 35.0, projection: Projection::Perspective, viewport: Viewport { cx: 640.0, cy: 360.0, w: 1280.0, h: 720.0 } };
    let items = sc.render(&cam);
    assert_eq!(items.len(), 144);
    assert!(items.windows(2).all(|w| w[0].depth >= w[1].depth), "far to near");
    assert!(items[0].depth > items[143].depth + 3.0, "the sort really spans the surface");
    // independent check: the first item is the quad with the largest mean vertex depth, the last the smallest
    let depths: Vec<f64> = sc.prims.iter().filter_map(|p| if let Prim::Mesh(m) = p { Some(m) } else { None }).flat_map(|m| m.faces.iter().map(|f| f.pts.iter().map(|q| cam.project(*q).depth).sum::<f64>() / 4.0)).collect();
    let (lo, hi) = (depths.iter().cloned().fold(f64::MAX, f64::min), depths.iter().cloned().fold(f64::MIN, f64::max));
    assert!((items[0].depth - hi).abs() < 1e-9 && (items[143].depth - lo).abs() < 1e-9);
}

// ------------------------------------------------------------ the tools

#[test]
fn surface_tool_reports_range_and_draws_a_lit_coloured_surface() {
    let mut s = setup();
    let o = run(&mut s, "surface3d", json!({"id": "sf", "begin": 0, "expr": "x^2 + y^2", "x_range": [-2, 2], "y_range": [-2, 2], "resolution": 8, "point": [1, -1], "partials": true, "tangent_plane": true, "contours": 3}));
    assert_eq!((o.data["z_min"].as_f64(), o.data["z_max"].as_f64()), (Some(0.0), Some(8.0)));
    assert_eq!(o.data["dropped_faces"], 0);
    assert_eq!((o.data["point"]["z"].as_f64(), o.data["point"]["fx"].as_f64(), o.data["point"]["fy"].as_f64()), (Some(2.0), Some(2.0), Some(-2.0)));
    assert_eq!(o.data["contour_levels"].as_array().unwrap().len(), 3);
    assert_eq!(s.scene()["background"], "#070c1a");
    let all = objs(&s);
    let fills: std::collections::HashSet<String> = all.iter().filter(|v| v["type"] == "polygon").filter_map(|v| v["fill"].as_str().map(String::from)).collect();
    assert!(fills.len() > 12, "{} distinct fills", fills.len());
    assert!(all.iter().any(|v| v["type"] == "text" && v["text"].as_str().is_some_and(|t| t.starts_with("z = x^2"))));
    // contours and partials add segments over the same surface without them
    let mut p = setup();
    run(&mut p, "surface3d", json!({"id": "sf", "begin": 0, "expr": "x^2 + y^2", "x_range": [-2, 2], "y_range": [-2, 2], "resolution": 8}));
    assert!(objs(&s).len() > objs(&p).len() + 20);
    let mut f = setup();
    run(&mut f, "surface3d", json!({"id": "sf", "begin": 0, "style": "flat", "expr": "x*y"}));
    assert!(!objs(&f).iter().any(|v| v["id"] == "sf_bg"));
}

#[test]
fn surface_tool_drops_nan_faces_and_rejects_bad_input() {
    let mut s = setup();
    let o = run(&mut s, "surface3d", json!({"id": "n", "begin": 0, "expr": "sqrt(x)", "x_range": [-2, 2], "y_range": [-2, 2], "resolution": 8}));
    assert_eq!((o.data["faces"].as_u64(), o.data["dropped_faces"].as_u64()), (Some(32), Some(32)));
    let mut s = setup();
    for (args, want) in [
        (json!({"expr": "x +"}), ""),
        (json!({"expr": "x + w"}), "unknown variable"),
        (json!({"expr": "sqrt(-1 - x^2)"}), "no finite value"),
        (json!({"expr": "x", "x_range": [2, 1]}), "x_range"),
        (json!({"expr": "x", "y_range": [1, 0]}), "y_range"),
        (json!({"expr": "x", "resolution": 2}), "resolution"),
        (json!({"expr": "x", "colormap": "rainbow"}), "colormap"),
        (json!({"expr": "x", "style": "wire"}), "style"),
        (json!({"expr": "x", "contours": 99}), "contours"),
        (json!({"expr": "x", "point": [9, 0]}), "point"),
    ] {
        let e = call(&mut s, "surface3d", args).unwrap_err().to_string();
        assert!(e.contains(want) && !e.is_empty(), "{e}");
    }
    run(&mut s, "surface3d", json!({"id": "a", "begin": 0, "expr": "x"}));
    assert!(call(&mut s, "surface3d", json!({"id": "a", "expr": "x"})).is_err(), "id reuse");
}

#[test]
fn revolve_tool_returns_volumes_and_draws_the_solid() {
    let mut s = setup();
    let o = run(&mut s, "revolve3d", json!({"id": "r", "begin": 0, "expr": "x", "x_range": [0, 2], "resolution": 12, "segments": 24}));
    assert!((o.data["volume_numeric"].as_f64().unwrap() - 8.0 * PI / 3.0).abs() < 1e-6);
    assert_eq!(o.data["volume_text"], "8π/3");
    assert_eq!(o.data["cas_check"], true);
    assert_eq!(o.data["method"], "disc");
    assert!(objs(&s).iter().any(|v| v["type"] == "text" && v["text"].as_str().is_some_and(|t| t.contains("8π/3"))), "volume on the picture");
    assert!(objs(&s).iter().any(|v| v["style"]["shadow"].is_object()), "soft shadow");
    // sphere
    let mut s = setup();
    let o = run(&mut s, "revolve3d", json!({"id": "r", "begin": 0, "expr": "sqrt(9 - x^2)", "x_range": [-3, 3], "resolution": 12, "segments": 24}));
    assert!((o.data["volume"].as_f64().unwrap() - 36.0 * PI).abs() < 1e-6);
    // shell method, wedge and sweep animation
    let mut s = setup();
    let o = run(&mut s, "revolve3d", json!({"id": "r", "begin": 0, "expr": "x", "x_range": [0, 1], "axis": "y", "sweep": 4.0, "resolution": 8, "segments": 12}));
    assert_eq!((o.data["method"].as_str(), o.data["volume_text"].as_str()), (Some("shell"), Some("2π/3")));
    let mut s = setup();
    let o = run(&mut s, "revolve3d", json!({"id": "r", "begin": 0, "expr": "sqrt(x)", "x_range": [0, 4], "resolution": 8, "segments": 12, "animate": {"duration": 2, "frames": 4}}));
    assert_eq!(o.data["frames"], 4);
    assert_eq!(o.data["volume_text"], "8π");
}

#[test]
fn revolve_tool_rejects_bad_input() {
    let mut s = setup();
    for (args, want) in [
        (json!({"expr": "x", "x_range": [1, 1]}), "x_range"),
        (json!({"expr": "x +", "x_range": [0, 1]}), ""),
        (json!({"expr": "x + y", "x_range": [0, 1]}), "unknown variable"),
        (json!({"expr": "x", "x_range": [0, 1], "axis": "z"}), "axis"),
        (json!({"expr": "x", "x_range": [-1, 1], "axis": "y"}), "a >= 0"),
        (json!({"expr": "x - 2", "x_range": [0, 1], "axis": "y"}), "f(x) >= 0"),
        (json!({"expr": "x", "x_range": [0, 1], "sweep": 7}), "sweep"),
        (json!({"expr": "x", "x_range": [0, 1], "disc_at": 5}), "disc_at"),
        (json!({"expr": "sqrt(x)", "x_range": [-1, 1]}), ""),
        (json!({"expr": "0", "x_range": [0, 1]}), "nothing to revolve"),
        (json!({"expr": "x", "x_range": [0, 1], "resolution": 2}), "resolution"),
        (json!({"expr": "x", "x_range": [0, 1], "animate": {"duration": 1, "frames": 1}}), "animate"),
    ] {
        let e = call(&mut s, "revolve3d", args).unwrap_err().to_string();
        assert!(e.contains(want) && !e.is_empty(), "{e}");
    }
    run(&mut s, "revolve3d", json!({"id": "a", "begin": 0, "expr": "x", "x_range": [0, 1], "resolution": 8, "segments": 12}));
    assert!(call(&mut s, "revolve3d", json!({"id": "a", "expr": "x", "x_range": [0, 1]})).is_err(), "id reuse");
}

// ------------------------------------------------------------ surface colour bar

fn text_of(s: &Session, id: &str) -> Option<String> {
    objs(s).iter().find(|v| v["id"] == id).and_then(|v| v["text"].as_str().map(String::from))
}

#[test]
fn colorbar_labels_are_the_z_range_and_match_the_colouring() {
    // z = x + y on [0, 2]^2 samples its corners: z from 0 to 4 exactly, mid 2
    let mut s = setup();
    let o = run(&mut s, "surface3d", json!({"id": "sf", "begin": 0, "expr": "x + y", "x_range": [0, 2], "y_range": [0, 2], "resolution": 8, "colormap": "plasma"}));
    let (zmin, zmax) = (o.data["z_min"].as_f64().unwrap(), o.data["z_max"].as_f64().unwrap());
    assert!(zmin.abs() < 1e-12 && (zmax - 4.0).abs() < 1e-12, "{zmin} {zmax}");
    assert_eq!(text_of(&s, "sf_cbar_min").as_deref(), Some("0"));
    assert_eq!(text_of(&s, "sf_cbar_max").as_deref(), Some("4"));
    assert_eq!(text_of(&s, "sf_cbar_mid").as_deref(), Some("2"));
    assert_eq!(o.data["colorbar"]["labels"], json!(["0", "2", "4"]));
    // the strip runs from the colour of the minimum (bottom) to the colour of the maximum (top)
    let fill = |id: &str| objs(&s).iter().find(|v| v["id"] == id).map(|v| v["fill"].as_str().unwrap().to_string()).unwrap();
    let col = |t: f64| hex(colormap("plasma", t).unwrap());
    let n = 48;
    let (top, bottom) = (fill("sf_cbar_s0"), fill(&format!("sf_cbar_s{}", n - 1)));
    assert_eq!(top, col(1.0 - 0.5 / n as f64));
    assert_eq!(bottom, col(0.5 / n as f64));
    assert_ne!(top, bottom);
    // a non-integer range: labels equal the reported range to two decimals
    let mut s = setup();
    let o = run(&mut s, "surface3d", json!({"id": "sf", "begin": 0, "expr": "sin(x)*cos(y)", "resolution": 30}));
    let tr = |v: f64| format!("{:.2}", v).trim_end_matches('0').trim_end_matches('.').to_string();
    assert_eq!(text_of(&s, "sf_cbar_min").unwrap(), tr(o.data["z_min"].as_f64().unwrap()));
    assert_eq!(text_of(&s, "sf_cbar_max").unwrap(), tr(o.data["z_max"].as_f64().unwrap()));
    // off: nothing drawn
    let mut s = setup();
    let o = run(&mut s, "surface3d", json!({"id": "sf", "begin": 0, "expr": "x", "colorbar": false}));
    assert!(o.data["colorbar"].is_null() && !objs(&s).iter().any(|v| v["id"].as_str().is_some_and(|i| i.contains("cbar"))));
}

// ------------------------------------------------------------ revolve: washers

#[test]
fn washer_volume_is_pi_times_the_integral_of_f2_minus_g2() {
    use prayog_tools::tools::revolve3d::washer_volume;
    let w = |f: &str, g: &str, a: f64, b: f64| washer_volume(&Expr::parse(f).unwrap(), &Expr::parse(g).unwrap(), a, b).unwrap();
    let v = w("2", "1", 0.0, 3.0);
    assert!((v.numeric - 9.0 * PI).abs() < 1e-9, "{}", v.numeric);
    assert_eq!(v.text.as_deref(), Some("9π"));
    assert_eq!(v.cas_ok, Some(true));
    // y = x and y = x^2 on [0, 1]: pi (1/3 - 1/5) = 2 pi / 15
    let v = w("x", "x^2", 0.0, 1.0);
    assert!((v.numeric - 2.0 * PI / 15.0).abs() < 1e-9, "{}", v.numeric);
    assert_eq!(v.text.as_deref(), Some("2π/15"));
}

#[test]
fn washer_mesh_is_closed_outward_and_has_the_hole() {
    let prof = |src: &str, a, b| profile(&Expr::parse(src).unwrap(), a, b, 20).unwrap();
    let (f, g) = (prof("2", 0.0, 3.0), prof("1", 0.0, 3.0));
    let full = washer_faces(&f, &g, TAU, 96);
    assert!((mesh_volume(&full) - 9.0 * PI).abs() < 0.01 * 9.0 * PI, "{}", mesh_volume(&full));
    let quarter = washer_faces(&f, &g, TAU / 4.0, 32);
    assert!((mesh_volume(&quarter) - 9.0 * PI / 4.0).abs() < 0.01 * 9.0 * PI, "{}", mesh_volume(&quarter));
}

#[test]
fn washer_tool_reports_the_volume_and_rejects_bad_inner() {
    let mut s = setup();
    let o = run(&mut s, "revolve3d", json!({"id": "r", "begin": 0, "expr": "2", "inner": "1", "x_range": [0, 3], "resolution": 8, "segments": 24}));
    assert_eq!(o.data["method"], "washer");
    assert_eq!(o.data["volume_text"], "9π");
    assert!((o.data["volume"].as_f64().unwrap() - 9.0 * PI).abs() < 1e-9);
    assert!(objs(&s).iter().any(|v| v["type"] == "text" && v["text"].as_str().is_some_and(|t| t.contains("9π"))), "volume on the picture");
    for (args, want) in [
        (json!({"expr": "1", "inner": "2", "x_range": [0, 3]}), "0 <= g(x) <= f(x)"),
        (json!({"expr": "2", "inner": "-1", "x_range": [0, 3]}), "0 <= g(x) <= f(x)"),
        (json!({"expr": "2", "inner": "1", "x_range": [0, 3], "axis": "y"}), "needs axis x"),
        (json!({"expr": "2", "inner": "y", "x_range": [0, 3]}), "unknown variable"),
    ] {
        let e = call(&mut s, "revolve3d", args).unwrap_err().to_string();
        assert!(e.contains(want), "{e}");
    }
}
