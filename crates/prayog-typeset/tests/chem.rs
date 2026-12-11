use prayog_typeset::*;

fn lay(tex: &str) -> Layout {
    match typeset(tex, false) {
        Ok(l) => l,
        Err(e) => panic!("typeset({tex:?}) failed: {e}"),
    }
}

fn ch(s: &Shape) -> char {
    match &s.kind {
        ShapeKind::Glyph { ch, .. } => *ch,
        _ => '\0',
    }
}

fn cy(s: &Shape) -> f32 {
    (s.bbox[1] + s.bbox[3]) / 2.0
}

fn all(l: &Layout, c: char) -> Vec<&Shape> {
    l.shapes.iter().filter(|s| ch(s) == c).collect()
}

fn one(l: &Layout, c: char) -> &Shape {
    let v = all(l, c);
    assert_eq!(v.len(), 1, "expected exactly one {c:?}, found {}", v.len());
    v[0]
}

fn arrow_width(tex: &str) -> f32 {
    lay(tex).width
}

#[test]
fn formula_is_upright_with_subscript_digits() {
    let l = lay("\\ce{H2O}");
    let h = one(&l, 'H');
    let two = one(&l, '2');
    let o = one(&l, 'O');
    // Upright ASCII letters, not math-italic code points.
    assert!(l.shapes.iter().all(|s| ch(s).is_ascii()), "all glyphs must be plain upright ASCII");
    assert!(cy(two) > cy(h) + 0.1, "subscript 2 must sit below the H centre");
    assert!(two.bbox[2] - two.bbox[0] < h.bbox[2] - h.bbox[0], "subscript smaller than base");
    assert!(two.bbox[0] >= h.bbox[2] - 0.02 && o.bbox[0] >= two.bbox[2] - 0.02, "order H, 2, O");
}

#[test]
fn digits_after_closing_paren_are_subscripts() {
    let l = lay("\\ce{Ca(OH)2}");
    let close = one(&l, ')');
    let two = one(&l, '2');
    assert!(cy(two) > cy(close) + 0.1);
    assert!(two.bbox[0] >= close.bbox[2] - 0.02);
}

#[test]
fn leading_coefficient_stays_on_the_baseline() {
    let l = lay("\\ce{2H2}");
    let mut twos = all(&l, '2');
    twos.sort_by(|a, b| a.bbox[0].partial_cmp(&b.bbox[0]).unwrap());
    assert_eq!(twos.len(), 2);
    let h = one(&l, 'H');
    let (coef, sub) = (twos[0], twos[1]);
    assert!(coef.bbox[0] < h.bbox[0], "coefficient comes first");
    assert!((cy(coef) - cy(h)).abs() < 0.05, "coefficient level with H");
    assert!(cy(sub) > cy(h) + 0.1, "trailing 2 is a subscript");
    let ch_h = h.bbox[3] - h.bbox[1];
    assert!((coef.bbox[3] - coef.bbox[1]) > 0.8 * ch_h, "coefficient is full size");
}

#[test]
fn charges_are_superscripts() {
    for (tex, digit) in [("\\ce{SO4^2-}", Some('2')), ("\\ce{Fe^3+}", Some('3')), ("\\ce{Cl^-}", None), ("\\ce{Na^+}", None)] {
        let l = lay(tex);
        let sign = all(&l, '\u{2212}').into_iter().chain(all(&l, '+')).next().expect("charge sign glyph");
        let base = l.shapes.iter().find(|s| ch(s).is_ascii_uppercase()).unwrap();
        assert!(cy(sign) < cy(base) - 0.1, "{tex}: charge sign above the base centre");
        if let Some(d) = digit {
            let g = one(&l, d);
            assert!(cy(g) < cy(base) - 0.1, "{tex}: charge digit raised");
            assert!(g.bbox[2] <= sign.bbox[0] + 0.02, "{tex}: digit before sign");
        }
    }
    // Sulfate carries both a subscript 4 and a superscript charge.
    let l = lay("\\ce{SO4^2-}");
    let four = one(&l, '4');
    let two = one(&l, '2');
    assert!(cy(four) > cy(two) + 0.2, "4 below and 2 above");
}

/// mhchem: a sign glued to the end of a species is a superscript charge (the old behaviour,
/// an unscripted `+` on the baseline, was reversed on purpose).
#[test]
fn trailing_sign_without_caret_is_a_charge() {
    for (tex, base, sign) in [("\\ce{H+}", 'H', '+'), ("\\ce{Ag+}", 'A', '+'), ("\\ce{Cl-}", 'C', '\u{2212}'), ("\\ce{e-}", 'e', '\u{2212}')] {
        let l = lay(tex);
        let g = one(&l, base);
        let s = one(&l, sign);
        assert!(cy(s) < cy(g) - 0.1, "{tex}: sign must be raised above the base centre");
    }
}

#[test]
fn digit_then_trailing_sign_is_a_charge_not_a_subscript() {
    let l = lay("\\ce{Fe3+}");
    let fe = one(&l, 'F');
    let three = one(&l, '3');
    let plus = one(&l, '+');
    assert!(cy(three) < cy(fe) - 0.1, "3 raised, not subscript");
    assert!(three.bbox[2] <= plus.bbox[0] + 0.02, "3 before +");
    // Still a subscript when no sign follows or an operator joins a species.
    let l = lay("\\ce{H2+O2}");
    let h = one(&l, 'H');
    assert!(all(&l, '2').iter().all(|t| cy(t) > cy(h) + 0.1), "H2+O2 keeps subscripts");
    let l = lay("\\ce{[Cu(NH3)4]2+}");
    assert!(cy(one(&l, '+')) < cy(one(&l, 'C')) - 0.1);
    // A molecular ion keeps its subscript and takes only the sign as a charge: NO3-, NH4+.
    for (tex, base, digit, sign) in [("\\ce{NO3-}", 'N', '3', '\u{2212}'), ("\\ce{NH4+}", 'N', '4', '+')] {
        let l = lay(tex);
        let n = one(&l, base);
        assert!(cy(one(&l, digit)) > cy(n) + 0.1, "{tex}: digit is a subscript");
        assert!(cy(one(&l, sign)) < cy(n) - 0.1, "{tex}: sign is a charge");
    }
}

#[test]
fn charge_before_a_state_symbol() {
    let l = lay("\\ce{Ag+(aq)}");
    assert!(cy(one(&l, '+')) < cy(one(&l, 'A')) - 0.1, "Ag+(aq): + raised");
    let l = lay("\\ce{OH-(aq)}");
    assert!(cy(one(&l, '\u{2212}')) < cy(one(&l, 'O')) - 0.1, "OH-(aq): minus raised");
}

#[test]
fn spaced_plus_stays_an_operator() {
    let l = lay("\\ce{H+ + OH- -> H2O}");
    let plus = all(&l, '+');
    assert_eq!(plus.len(), 2);
    let o_y = cy(all(&l, 'O')[0]);
    let raised = plus.iter().filter(|p| cy(p) < o_y - 0.1).count();
    assert_eq!((raised, plus.len() - raised), (1, 1), "one charge plus, one operator plus");
}

#[test]
fn state_symbols_are_upright_and_not_lowered() {
    let l = lay("\\ce{NaCl(aq)}");
    let n = one(&l, 'N');
    let a = *all(&l, 'a').iter().max_by(|x, y| x.bbox[0].partial_cmp(&y.bbox[0]).unwrap()).unwrap();
    let q = one(&l, 'q');
    let paren = one(&l, '(');
    assert!(a.bbox[0] > one(&l, 'l').bbox[2] - 0.02, "state symbol follows the formula");
    // x-height letters sit on the baseline like the base; only q has a descender.
    assert!((a.bbox[3] - n.bbox[3]).abs() < 0.05, "'a' shares the baseline with N");
    assert!(q.bbox[3] > 0.0, "q has its normal descender");
    assert!((paren.bbox[3] - 0.0).abs() < 0.3 && cy(paren) < 0.2, "parenthesis not subscripted");
    let h = |s: &Shape| s.bbox[3] - s.bbox[1];
    assert!(h(paren) > 0.6, "state symbol is full size, not a script");
    for g in l.shapes.iter().filter(|s| ch(s).is_ascii_alphabetic()) {
        assert!(g.bbox[0].is_finite());
    }
    for s in ["\\ce{H2O(l)}", "\\ce{CO2(g)}", "\\ce{AgCl(s)}"] {
        lay(s);
    }
}

#[test]
fn plus_between_species_is_spaced() {
    let l = lay("\\ce{2H2 + O2}");
    let plus = one(&l, '+');
    let mut hs = all(&l, 'H');
    hs.sort_by(|a, b| a.bbox[0].partial_cmp(&b.bbox[0]).unwrap());
    let h = hs[0];
    let mut twos = all(&l, '2');
    twos.sort_by(|a, b| a.bbox[0].partial_cmp(&b.bbox[0]).unwrap());
    let two_sub = twos[1];
    let o = one(&l, 'O');
    let before = plus.bbox[0] - two_sub.bbox[2];
    let after = o.bbox[0] - plus.bbox[2];
    assert!(before > 0.1 && after > 0.1, "gap around +: {before} {after}");
    let inner = two_sub.bbox[0] - h.bbox[2];
    assert!(before > inner + 0.1, "+ gap larger than gaps inside a formula");
}

#[test]
fn arrows_have_stretched_labelled_forms() {
    let plain = arrow_width("\\ce{A -> B}");
    let short = arrow_width("\\ce{A ->[x] B}");
    let long = arrow_width("\\ce{A ->[a long reaction condition] B}");
    assert!(long > short + 0.5, "arrow grows with its label: {short} {long}");
    assert!(short >= plain - 0.01);
    let both = arrow_width("\\ce{A ->[heat][catalyst] B}");
    assert!(both > plain);
    // The label sits above, the lower label below, the arrow glyph in between.
    let l = lay("\\ce{A ->[heat][cat] B}");
    let arrow = l.shapes.iter().find(|s| ch(s) == '\u{2192}').expect("rightwards arrow glyph");
    let hh = one(&l, 'h');
    let cc = one(&l, 'c');
    assert!(hh.bbox[3] <= arrow.bbox[1] + 0.02, "above label above the arrow");
    assert!(cc.bbox[1] >= arrow.bbox[3] - 0.02, "below label below the arrow");
    assert!(cy(hh) < cy(arrow) && cy(cc) > cy(arrow));
    // Label glyphs are smaller than body text.
    let a = one(&l, 'A');
    assert!(hh.bbox[3] - hh.bbox[1] < a.bbox[3] - a.bbox[1] + 0.1);
}

#[test]
fn arrow_directions() {
    assert!(lay("\\ce{A <- B}").shapes.iter().any(|s| ch(s) == '\u{2190}'));
    assert!(lay("\\ce{A <-> B}").shapes.iter().any(|s| ch(s) == '\u{2194}'));
    let eq = lay("\\ce{A <=> B}");
    let up = *all(&eq, '\u{21C0}').first().expect("right harpoon");
    let dn = *all(&eq, '\u{21BD}').first().expect("left harpoon");
    assert!(cy(up) < cy(dn) - 0.05, "right harpoon above the left harpoon");
    assert!(lay("\\ce{A <=>[x] B}").width > 0.0);
}

#[test]
fn isotope_numbers_are_stacked_and_right_aligned() {
    let l = lay("\\ce{^{14}_{6}C}");
    let c = one(&l, 'C');
    let mass = one(&l, '4');
    let one_d = one(&l, '1');
    let atomic = one(&l, '6');
    assert!(mass.bbox[1] < atomic.bbox[1] && cy(mass) < cy(c) && cy(atomic) > cy(c), "mass above, atomic number below");
    assert!(one_d.bbox[0] < mass.bbox[0], "mass digits in order");
    // Right edges of the two-digit mass and the one-digit atomic number line up.
    assert!((mass.bbox[2] - atomic.bbox[2]).abs() < 0.03, "right-aligned: {} vs {}", mass.bbox[2], atomic.bbox[2]);
    assert!(atomic.bbox[0] > one_d.bbox[0] + 0.05, "narrower number is pushed right");
    assert!(c.bbox[0] >= mass.bbox[2] - 0.02, "symbol follows the stacked numbers");
}

#[test]
fn hydrate_dot() {
    let l = lay("\\ce{CuSO4*5H2O}");
    let dot = one(&l, '\u{22C5}');
    let five = one(&l, '5');
    assert!(five.bbox[0] >= dot.bbox[2] - 0.02);
    assert!(cy(five) < 0.0 || cy(five) <= cy(one(&l, 'H')) + 0.05, "5 is a coefficient, not a subscript");
    assert!((cy(five) - cy(one(&l, 'H'))).abs() < 0.05);
}

#[test]
fn rightleftharpoons_command() {
    let l = lay("A \\rightleftharpoons B");
    assert!(l.shapes.iter().any(|s| ch(s) == '\u{21CC}'));
}

#[test]
fn xarrows_stretch_with_labels() {
    let none = lay("\\xrightarrow{}").width;
    let a = lay("\\xrightarrow{abc}").width;
    let b = lay("\\xrightarrow{abcdefghijkl}").width;
    assert!(b > a && a >= none, "{none} {a} {b}");
    let l = lay("\\xrightarrow[\\text{below}]{\\text{above}}");
    let arrow = l.shapes.iter().find(|s| ch(s) == '\u{2192}').unwrap();
    let ab = one(&l, 'v');
    let be = one(&l, 'w');
    assert!(cy(ab) < cy(arrow) && cy(be) > cy(arrow));
    let left = lay("\\xleftarrow{abc}");
    assert!(left.shapes.iter().any(|s| ch(s) == '\u{2190}'));
    // Arrow shaft spans the whole width when stretched.
    let wide = lay("\\xrightarrow{abcdefghijklmnop}");
    let (mn, mx) = wide.shapes.iter().filter(|s| ch(s) == '\u{2192}').fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.bbox[0]), b.max(s.bbox[2])));
    assert!(mx - mn > 1.5, "stretched arrow length {}", mx - mn);
    let parts = all(&l, '\u{2192}');
    let mid = (parts.iter().map(|s| s.bbox[0]).fold(f32::MAX, f32::min) + parts.iter().map(|s| s.bbox[2]).fold(f32::MIN, f32::max)) / 2.0;
    assert!((mid - l.width / 2.0).abs() < 0.2, "arrow centred under its labels");
    let up: Vec<&Shape> = l.shapes.iter().filter(|s| ch(s).is_ascii_alphabetic() && cy(s) < cy(arrow)).collect();
    let lab_mid = (up.iter().map(|s| s.bbox[0]).fold(f32::MAX, f32::min) + up.iter().map(|s| s.bbox[2]).fold(f32::MIN, f32::max)) / 2.0;
    assert!((lab_mid - mid).abs() < 0.1, "label centred over the arrow: {lab_mid} vs {mid}");
    let _ = ab;
}

#[test]
fn issue_examples_render() {
    for t in ["\\ce{2H2 + O2 -> 2H2O}", "\\ce{CH3COOH <=> CH3COO^- + H^+}", "\\ce{^{238}_{92}U -> ^{234}_{90}Th + ^{4}_{2}He}", "\\ce{Cu^2+ + 2e^- -> Cu(s)}"] {
        assert!(lay(t).width > 1.0, "{t}");
    }
    assert!(typeset("\\ce{A ->[x}", false).is_err());
}
