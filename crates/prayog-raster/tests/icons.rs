//! Pixel checks for icons (V2a): shape strokes (width, caps, joins), stroke-only shapes, even-odd fill and the V1 effects on shapes.
use prayog_core::display::{Fx, Shadow, ShapeStroke};
use prayog_core::{DisplayList, Item, Scene};
use prayog_raster::{render, Image};

fn shape(d: &str, fill: &str, stroke: Option<ShapeStroke>, evenodd: bool, fx: Option<Fx>) -> Item {
    Item::Shape { id: String::new(), node: 0, d: d.into(), fill: fill.into(), opacity: 1.0, stroke, evenodd, fx }
}
fn st(color: &str, width: f32, cap: &str, join: &str) -> Option<ShapeStroke> {
    Some(ShapeStroke { color: color.into(), width, cap: cap.into(), join: join.into() })
}
fn px(pm: &Image, x: u32, y: u32) -> [u8; 3] {
    let p = pm.pixel(x, y).unwrap();
    [p.red(), p.green(), p.blue()]
}
fn draw(dl: DisplayList) -> Image {
    render(&dl, 200.0, 200.0, "#ffffff", 200).unwrap()
}
const WHITE: [u8; 3] = [255, 255, 255];
const RED: [u8; 3] = [255, 0, 0];

#[test]
fn stroke_only_shape_draws_the_line_at_its_width_and_nothing_inside() {
    // a closed square outline 20 wide: inside stays empty, the line covers +-10 around the edge
    let pm = draw(vec![shape("M50 50L150 50L150 150L50 150Z", "none", st("#ff0000", 20.0, "butt", "miter"), false, None)]);
    assert_eq!(px(&pm, 100, 100), WHITE, "no fill");
    assert_eq!(px(&pm, 100, 50), RED, "on the edge");
    assert_eq!(px(&pm, 100, 58), RED, "inside half of the width");
    assert_eq!(px(&pm, 100, 42), RED, "outside half of the width");
    assert_eq!(px(&pm, 100, 35), WHITE, "beyond the width");
}

#[test]
fn caps_decide_how_far_an_open_line_reaches() {
    let line = |cap: &str| draw(vec![shape("M60 100L140 100", "none", st("#ff0000", 20.0, cap, "round"), false, None)]);
    assert_eq!(px(&line("butt"), 55, 100), WHITE, "butt stops at the end");
    assert_eq!(px(&line("round"), 55, 100), RED, "round reaches half a width past");
    assert_eq!(px(&line("square"), 52, 91), RED, "square covers the corner");
    assert_ne!(px(&line("round"), 52, 91), RED, "round does not cover the corner");
}

#[test]
fn joins_round_or_cut_the_outer_corner() {
    let corner = |join: &str| draw(vec![shape("M40 160L40 60L140 60", "none", st("#ff0000", 24.0, "butt", join), false, None)]);
    assert_eq!(px(&corner("miter"), 31, 51), RED, "miter fills the corner");
    assert_ne!(px(&corner("round"), 31, 51), RED, "round rounds it off");
    assert_ne!(px(&corner("bevel"), 31, 51), RED, "bevel cuts it");
}

#[test]
fn fill_and_stroke_together_and_even_odd_holes() {
    let both = draw(vec![shape("M60 60L140 60L140 140L60 140Z", "#00ff00", st("#0000ff", 10.0, "butt", "miter"), false, None)]);
    assert_eq!(px(&both, 100, 100), [0, 255, 0]);
    assert_eq!(px(&both, 100, 60), [0, 0, 255]);
    let ring = "M40 40L160 40L160 160L40 160ZM70 70L130 70L130 130L70 130Z";
    let nz = draw(vec![shape(ring, "#ff0000", None, false, None)]);
    let eo = draw(vec![shape(ring, "#ff0000", None, true, None)]);
    assert_eq!(px(&nz, 100, 100), RED, "non-zero fills the hole when both loops run the same way");
    assert_eq!(px(&eo, 100, 100), WHITE, "even-odd leaves it empty");
    assert_eq!(px(&eo, 50, 100), RED);
}

#[test]
fn effects_apply_to_shapes() {
    let sh = |color: &str| Fx { shadow: Some(Shadow { dx: 0.0, dy: 14.0, blur: 2.0, color: color.into(), opacity: 1.0 }), ..Fx::default() };
    let sq = "M70 60L130 60L130 120L70 120Z";
    let plain = draw(vec![shape(sq, "#ff0000", None, false, None)]);
    let shadowed = draw(vec![shape(sq, "#ff0000", None, false, Some(sh("#000000")))]);
    assert_eq!(px(&plain, 100, 128), WHITE);
    assert!(px(&shadowed, 100, 128)[0] < 60, "shadow below a filled shape: {:?}", px(&shadowed, 100, 128));
    // a stroke-only shape casts a shadow of its line
    let line = draw(vec![shape("M60 80L140 80", "none", st("#ff0000", 10.0, "butt", "round"), false, Some(sh("#000000")))]);
    assert!(px(&line, 100, 92)[0] < 60, "shadow of the stroke: {:?}", px(&line, 100, 92));
    // a border replaces the stroke of a filled shape
    let bordered = draw(vec![shape(sq, "#ff0000", st("#00ff00", 6.0, "butt", "miter"), false, Some(Fx { border: Some(prayog_core::display::Border { color: "#0000ff".into(), width: 6.0 }), ..Fx::default() }))]);
    assert_eq!(px(&bordered, 100, 60), [0, 0, 255]);
}

#[test]
fn formula_shapes_without_stroke_render_exactly_as_before() {
    // no stroke, no fx: the fill path alone (what math glyphs use)
    let a = draw(vec![shape("M50 50L150 50L100 150Z", "#336699", None, false, None)]);
    assert_eq!(px(&a, 100, 80), [0x33, 0x66, 0x99]);
    assert_eq!(px(&a, 20, 20), WHITE);
}

#[test]
fn showcase_renders_with_outline_icons_like_the_originals() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/v2a-icons/scene.json");
    let s = Scene::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    let dl = prayog_core::frame(&s, 6.8);
    let stroked = dl.iter().filter(|i| matches!(i, Item::Shape { stroke: Some(_), .. })).count();
    assert!(stroked >= 6, "outline icons carry strokes: {stroked}");
    let pm = render(&dl, s.viewport.w as f32, s.viewport.h as f32, &s.background, 1280).unwrap();
    if let Ok(out) = std::env::var("SHOWCASE_PNG") {
        std::fs::write(out, prayog_raster::encode_png(&pm).unwrap()).unwrap();
    }
    if let Ok(out) = std::env::var("SHOWCASE_PNG_MID") {
        let dl = prayog_core::frame(&s, 1.3);
        let pm = render(&dl, s.viewport.w as f32, s.viewport.h as f32, &s.background, 1280).unwrap();
        std::fs::write(out, prayog_raster::encode_png(&pm).unwrap()).unwrap();
    }
}
