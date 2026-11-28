//! Pixel checks for the 2.5D effects (V1a): each assertion fails if its effect is not drawn.
use prayog_core::display::{Border, Fx, GradStop, Gradient, Shadow};
use prayog_core::{DisplayList, Item, Scene};
use prayog_raster::{box_blur, render, Image};

fn square(fill: &str, opacity: f32, fx: Fx) -> Item {
    Item::Path {
        id: String::new(),
        points: vec![[40.0, 40.0], [120.0, 40.0], [120.0, 120.0], [40.0, 120.0]],
        stroke: "#ffffff".into(),
        width: 0.0,
        opacity,
        closed: true,
        fill: Some(fill.into()),
        fill_opacity: Some(opacity),
        dash: None,
        fx: Some(fx),
    }
}

fn px(pm: &Image, x: u32, y: u32) -> [u8; 3] {
    let p = pm.pixel(x, y).unwrap();
    [p.red(), p.green(), p.blue()]
}

fn draw(dl: DisplayList) -> Image {
    render(&dl, 200.0, 200.0, "#ffffff", 200).unwrap()
}

fn lum(c: [u8; 3]) -> u32 {
    c[0] as u32 + c[1] as u32 + c[2] as u32
}

#[test]
fn linear_gradient_endpoints_differ() {
    let g = Gradient { kind: "linear".into(), angle: 0.0, stops: vec![GradStop { at: 0.0, color: "#ff0000".into() }, GradStop { at: 1.0, color: "#0000ff".into() }] };
    let pm = draw(vec![square("#00ff00", 1.0, Fx { gradient: Some(g), ..Fx::default() })]);
    let (l, r) = (px(&pm, 43, 80), px(&pm, 117, 80));
    assert!(l[0] > 200 && l[2] < 60, "left end is red: {l:?}");
    assert!(r[2] > 200 && r[0] < 60, "right end is blue: {r:?}");
    assert!(px(&pm, 80, 80)[1] < 5, "the solid green fill is not used");
}

#[test]
fn radial_gradient_centre_differs_from_corner() {
    let g = Gradient { kind: "radial".into(), angle: 0.0, stops: vec![GradStop { at: 0.0, color: "#ffffff".into() }, GradStop { at: 1.0, color: "#000000".into() }] };
    let pm = draw(vec![square("#888888", 1.0, Fx { gradient: Some(g), ..Fx::default() })]);
    assert!(lum(px(&pm, 80, 80)) > lum(px(&pm, 42, 42)) + 300);
}

#[test]
fn border_colour_at_the_edge_and_fill_inside() {
    let b = Border { color: "#00ff00".into(), width: 8.0 };
    let pm = draw(vec![square("#000000", 1.0, Fx { border: Some(b), ..Fx::default() })]);
    let e = px(&pm, 41, 80);
    assert!(e[1] > 200 && e[0] < 40, "border colour at the edge: {e:?}");
    assert!(lum(px(&pm, 80, 80)) < 10, "fill inside");
    assert_eq!(px(&pm, 20, 80), [255, 255, 255], "nothing outside the border");
}

fn shadow_fx(opacity: f32) -> Fx {
    Fx { shadow: Some(Shadow { dx: 30.0, dy: 0.0, blur: 6.0, color: "#000000".into(), opacity }), ..Fx::default() }
}

#[test]
fn shadow_is_darker_offset_from_the_shape_and_respects_opacity() {
    let pm = draw(vec![square("#ffff00", 1.0, shadow_fx(1.0))]);
    let in_shadow = px(&pm, 140, 80); // right of the shape (x 40..120), inside the offset copy (70..150)
    assert!(lum(in_shadow) < 200, "shadow pixel is dark: {in_shadow:?}");
    assert_eq!(px(&pm, 20, 80), [255, 255, 255], "no shadow on the far side");
    assert_eq!(px(&pm, 190, 80), [255, 255, 255], "blur does not reach far away");
    let half = draw(vec![square("#ffff00", 0.5, shadow_fx(1.0))]);
    assert!(lum(px(&half, 140, 80)) > lum(in_shadow) + 100, "object opacity weakens the shadow");
    // blur is a soft edge: intermediate values between the shadow core and the page
    let edge = lum(px(&pm, 150, 80));
    assert!(edge > lum(in_shadow) && edge < 765, "soft edge: {edge}");
    // deterministic
    assert_eq!(pm.data(), draw(vec![square("#ffff00", 1.0, shadow_fx(1.0))]).data());
}

#[test]
fn box_blur_preserves_mass_and_spreads() {
    let mut pm = Image::new(41, 41).unwrap();
    pm.data_mut()[(20 * 41 + 20) * 4 + 3] = 255;
    box_blur(&mut pm, 3.0);
    assert!(pm.data()[(20 * 41 + 20) * 4 + 3] < 40);
    assert!(pm.data()[(20 * 41 + 24) * 4 + 3] > 0);
}

fn scene_dl(extra: &str) -> DisplayList {
    let j = format!(
        r##"{{"version":"0.1","duration":1,"viewport":{{"w":200,"h":200}},"background":"#ffffff","objects":[
        {{"id":"ax","type":"axes","x_range":[0,200,50],"y_range":[0,200,50],"rect":[0,0,200,200],"show":false}},
        {{"id":"sq","type":"polygon","on":"ax","points":[["50","50"],["130","50"],["130","130"],["50","130"]],"fill":"#3366cc","closed":true,"color":"#3366cc"{extra}}}],
        "timeline":[{{"action":"fade_in","target":"sq","start":0,"duration":0}}]}}"##
    );
    let s = Scene::from_json(&j).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    prayog_core::frame(&s, 0.5)
}

#[test]
fn extrude_draws_a_darker_side_face() {
    // square is x 50..130, y (screen) 70..150; extrusion goes up-right by 30 px at 45 degrees
    let plain = draw(scene_dl(""));
    let ext = draw(scene_dl(r#","style":{"extrude":{"depth":30,"angle":45,"side_shade":0.5}}"#));
    assert_eq!(px(&plain, 140, 62), [255, 255, 255]);
    let side = px(&ext, 140, 62);
    assert!(side != [255, 255, 255], "side face present");
    assert!(lum(side) < lum(px(&ext, 90, 110)), "side is darker than the front face: {side:?}");
    assert_eq!(px(&ext, 90, 110), px(&plain, 90, 110), "front face unchanged");
}

#[test]
fn corner_radius_clears_the_corner_and_highlight_lightens_the_top() {
    let plain = draw(scene_dl(""));
    let round = draw(scene_dl(r#","style":{"corner_radius":24}"#));
    assert!(lum(px(&plain, 51, 71)) < 400);
    assert_eq!(px(&round, 51, 71), [255, 255, 255], "corner is cut");
    let hl = draw(scene_dl(r#","style":{"highlight":{"opacity":0.8,"width":4}}"#));
    assert!(lum(px(&hl, 90, 74)) > lum(px(&plain, 90, 74)) + 150, "top strip is lighter");
    assert_eq!(px(&hl, 90, 140), px(&plain, 90, 140), "bottom untouched");
}

#[test]
fn presets_render_and_explicit_fields_override() {
    let raised = draw(scene_dl(r#","style":{"preset":"raised"}"#));
    let plain = draw(scene_dl(""));
    assert!(lum(px(&raised, 90, 156)) < 700, "raised casts a shadow below");
    assert_eq!(px(&plain, 90, 156), [255, 255, 255]);
    let no_shadow = draw(scene_dl(r#","style":{"preset":"raised","shadow":{"opacity":0}}"#));
    assert_eq!(px(&no_shadow, 90, 156), [255, 255, 255], "explicit shadow opacity 0 overrides the preset");
}

#[test]
fn fx_round_trips_through_json() {
    let it = square("#ffffff", 1.0, Fx { border: Some(Border { color: "#123456".into(), width: 2.0 }), gradient: None, shadow: Some(Shadow { dx: 1.0, dy: 2.0, blur: 3.0, color: "#000".into(), opacity: 0.5 }) });
    let j = serde_json::to_string(&it).unwrap();
    assert_eq!(serde_json::from_str::<Item>(&j).unwrap(), it);
    let plain = Item::Circle { id: String::new(), c: [1.0, 2.0], r: 3.0, fill: "#fff".into(), opacity: 1.0, fx: None };
    assert!(!serde_json::to_string(&plain).unwrap().contains("fx"));
}

#[test]
fn showcase_renders() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/v1a-showcase/scene.json");
    let s = Scene::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    let dl = prayog_core::frame(&s, 3.0);
    assert!(dl.iter().any(|i| matches!(i, Item::Path { fx: Some(Fx { shadow: Some(_), .. }), .. })));
    let pm = render(&dl, s.viewport.w as f32, s.viewport.h as f32, &s.background, 1280).unwrap();
    if let Ok(out) = std::env::var("SHOWCASE_PNG") {
        std::fs::write(out, prayog_raster::encode_png(&pm).unwrap()).unwrap();
    }
}

