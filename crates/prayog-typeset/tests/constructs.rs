use prayog_typeset::*;

fn lay(tex: &str, display: bool) -> Layout {
    match typeset(tex, display) {
        Ok(l) => l,
        Err(e) => panic!("typeset({tex:?}) failed: {e}"),
    }
}

fn glyphs(l: &Layout) -> Vec<&Shape> {
    l.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Glyph { .. })).collect()
}

fn glyph_ch(s: &Shape) -> char {
    match &s.kind {
        ShapeKind::Glyph { ch, .. } => *ch,
        _ => '\0',
    }
}

fn rules(l: &Layout) -> Vec<&Shape> {
    l.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Rule { .. })).collect()
}

fn cy(s: &Shape) -> f32 {
    (s.bbox[1] + s.bbox[3]) / 2.0
}

fn cx(s: &Shape) -> f32 {
    (s.bbox[0] + s.bbox[2]) / 2.0
}

fn height(s: &Shape) -> f32 {
    s.bbox[3] - s.bbox[1]
}

#[test]
fn primes_attach_tightly_to_base() {
    for tex in ["f'(a)", "f''(a)", "f'(x)"] {
        let l = lay(tex, false);
        let f = glyphs(&l).into_iter().find(|s| matches!(glyph_ch(s), 'f' | '\u{1D453}')).expect("no f glyph");
        let primes: Vec<&Shape> = glyphs(&l).into_iter().filter(|s| matches!(glyph_ch(s), '\u{2032}' | '\u{2033}')).collect();
        assert!(!primes.is_empty(), "{tex}: no prime glyph");
        let first = primes.iter().min_by(|a, b| a.bbox[0].partial_cmp(&b.bbox[0]).unwrap()).unwrap();
        let gap = first.bbox[0] - f.bbox[2];
        assert!(gap > 0.0 && gap < 0.05, "{tex}: prime gap {gap}");
        for p in &primes {
            assert!(cy(p) < cy(f), "{tex}: prime not above the base's centre");
        }
        if tex.contains("''") {
            let right = primes.iter().map(|p| p.bbox[2]).fold(f32::MIN, f32::max);
            let left = primes.iter().map(|p| p.bbox[0]).fold(f32::MAX, f32::min);
            assert!(right - left < 0.5, "{tex}: double prime too wide");
        }
    }
}

fn find_ch(l: &Layout, ch: char) -> &Shape {
    l.shapes.iter().find(|s| glyph_ch(s) == ch).unwrap_or_else(|| panic!("no glyph {ch:?}"))
}

/// Shapes whose node is `id` or below it.
fn under(l: &Layout, id: NodeId) -> Vec<&Shape> {
    l.shapes.iter().filter(|s| s.node == id || l.ast.ancestors(s.node).contains(&id)).collect()
}

fn first_of_kind(l: &Layout, pred: impl Fn(&NodeKind) -> bool) -> &Node {
    l.ast.nodes.iter().find(|n| pred(&n.kind)).expect("node kind present")
}

#[test]
fn width_positive_and_shapes_exist() {
    for tex in ["x", "a+b", "\\frac{1}{2}", "x^2", "\\sqrt{2}", "\\sum_{i=1}^n i"] {
        let l = lay(tex, true);
        assert!(l.width > 0.0, "{tex}");
        assert!(l.ascent > 0.0, "{tex}");
        assert!(!l.shapes.is_empty(), "{tex}");
    }
}

#[test]
fn fraction_is_taller_than_parts_and_numerator_above_baseline() {
    let f = lay("\\frac{a}{b}", true);
    let a = lay("a", true);
    assert!(f.ascent + f.descent > 1.5 * (a.ascent + a.descent), "{} vs {}", f.ascent + f.descent, a.ascent + a.descent);
    let frac = first_of_kind(&f, |k| matches!(k, NodeKind::Frac { .. }));
    let num = under(&f, frac.children[0]);
    let den = under(&f, frac.children[1]);
    assert!(!num.is_empty() && !den.is_empty());
    for s in &num {
        assert!(s.bbox[3] < 0.0, "numerator must sit above the baseline: {:?}", s.bbox);
    }
    for s in &den {
        assert!(cy(s) > 0.0, "denominator centre must be below baseline: {:?}", s.bbox);
    }
    let rs = rules(&f);
    assert_eq!(rs.len(), 1);
    let ShapeKind::Rule { w, h, .. } = rs[0].kind else { unreachable!() };
    assert!(w > 0.3 && h > 0.01 && h < 0.2);
}

#[test]
fn display_fraction_is_taller_than_inline() {
    let d = lay("\\frac{a}{b}", true);
    let t = lay("\\frac{a}{b}", false);
    assert!(d.ascent + d.descent > t.ascent + t.descent);
    let dd = lay("\\dfrac{a}{b}", false);
    assert!((dd.ascent + dd.descent - (d.ascent + d.descent)).abs() < 1e-4);
    let tt = lay("\\tfrac{a}{b}", true);
    assert!((tt.ascent + tt.descent - (t.ascent + t.descent)).abs() < 1e-4);
}

#[test]
fn superscript_raised_and_subscript_lowered() {
    let sup = lay("x^2", false);
    let sub = lay("x_i", false);
    let x_sup = find_ch(&sup, '\u{1D465}');
    let two = find_ch(&sup, '2');
    assert!(cy(two) < cy(x_sup) - 0.15, "sup centre {} base centre {}", cy(two), cy(x_sup));
    assert!(height(two) < height(x_sup), "script glyph must be smaller");
    assert!(cx(two) > cx(x_sup));
    let x_sub = find_ch(&sub, '\u{1D465}');
    let i = find_ch(&sub, '\u{1D456}');
    assert!(cy(i) > cy(x_sub) + 0.1, "sub centre {} base centre {}", cy(i), cy(x_sub));
    let both = lay("x_i^2", false);
    let i2 = find_ch(&both, '\u{1D456}');
    let two2 = find_ch(&both, '2');
    assert!(cy(two2) < cy(i2) - 0.3);
}

#[test]
fn nested_scripts_shrink() {
    let l = lay("a^{a^a}", false);
    let g = glyphs(&l);
    assert_eq!(g.len(), 3);
    assert!(height(g[1]) < height(g[0]) * 0.85, "level 1 is smaller");
    assert!(height(g[2]) < height(g[1]) * 0.85, "level 2 is smaller still");
    assert!(cy(g[2]) < cy(g[1]) && cy(g[1]) < cy(g[0]), "each level is raised");
}

#[test]
fn display_sum_is_bigger_than_inline_and_limits_stack() {
    let d = lay("\\sum_{i=1}^n i", true);
    let t = lay("\\sum_{i=1}^n i", false);
    let sd = find_ch(&d, '\u{2211}');
    let st = find_ch(&t, '\u{2211}');
    assert!(height(sd) > height(st) * 1.2, "{} vs {}", height(sd), height(st));
    // display: limits above and below, centred over the operator
    let n = find_ch(&d, '\u{1D45B}');
    let one = find_ch(&d, '1');
    assert!(n.bbox[3] < sd.bbox[1] + 0.05, "upper limit above the sum");
    assert!(one.bbox[1] > sd.bbox[3] - 0.05, "lower limit below the sum");
    // inline: scripts to the side
    let n_t = find_ch(&t, '\u{1D45B}');
    assert!(n_t.bbox[0] > st.bbox[2] - 0.05, "inline scripts sit to the right");
    assert!(d.ascent + d.descent > t.ascent + t.descent);
}

#[test]
fn limits_commands_override_placement() {
    let a = lay("\\int_0^1 f", true);
    let b = lay("\\int\\limits_0^1 f", true);
    let c = lay("\\sum\\nolimits_0^1 f", true);
    let int_a = find_ch(&a, '\u{222B}');
    let one_a = find_ch(&a, '1');
    assert!(one_a.bbox[0] > int_a.bbox[2] - 0.15, "integral scripts go beside it");
    let int_b = find_ch(&b, '\u{222B}');
    let zero_b = find_ch(&b, '0');
    let one_b = find_ch(&b, '1');
    assert!(zero_b.bbox[1] > int_b.bbox[3] - 0.05, "\\limits stacks the lower limit below");
    assert!(one_b.bbox[3] < int_b.bbox[1] + 0.05, "\\limits stacks the upper limit above");
    let sum_c = find_ch(&c, '\u{2211}');
    let one_c = find_ch(&c, '1');
    assert!(one_c.bbox[0] > sum_c.bbox[2] - 0.15, "\\nolimits keeps them beside");
}

#[test]
fn lim_and_function_names_are_upright() {
    let l = lay("\\lim_{x\\to 0} \\sin x", true);
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == 'l'), "upright l");
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == 's'));
    let lim_l = find_ch(&l, 'l');
    let x_sub = l.shapes.iter().find(|s| glyph_ch(s) == '\u{1D465}').unwrap();
    assert!(x_sub.bbox[1] > lim_l.bbox[3] - 0.05, "display \\lim puts its subscript underneath");
    let inline = lay("\\lim_{x\\to 0} 1", false);
    let il = find_ch(&inline, 'l');
    let ix = find_ch(&inline, '\u{1D465}');
    assert!(ix.bbox[0] > il.bbox[0], "inline places it as a script");
}

#[test]
fn left_right_delimiters_grow_with_content() {
    let small = lay("\\left( a \\right)", true);
    let tall = lay("\\left( \\frac{a}{\\frac{b}{c}} \\right)", true);
    let p_small = find_ch(&small, '(');
    let p_tall = find_ch(&tall, '(');
    assert!(height(p_tall) > 2.0 * height(p_small), "{} vs {}", height(p_tall), height(p_small));
    let close = tall.shapes.iter().rev().find(|s| glyph_ch(s) == ')').unwrap();
    assert!((height(close) - height(p_tall)).abs() < 0.05);
    // the paren pieces are centred about the same axis
    assert!((cy(p_tall) - cy(close)).abs() < 0.05);
    // every kind of delimiter parses
    for d in ["(", ")", "[", "]", "\\{", "\\}", "|", "\\|", "\\langle", "\\rangle", "\\lfloor", "\\rfloor", "."] {
        let tex = format!("\\left{d} x \\right.");
        assert!(typeset(&tex, true).is_ok(), "{tex}");
        let tex = format!("\\left. x \\right{d}");
        assert!(typeset(&tex, true).is_ok(), "{tex}");
    }
}

#[test]
fn middle_delimiter_is_stretched() {
    let l = lay("\\left\\{ x \\middle| \\frac{a}{b} \\right\\}", true);
    // the bar may be assembled from several pieces: take the union of its shapes
    let span = |ch: char| {
        let v: Vec<&Shape> = l.shapes.iter().filter(|s| glyph_ch(s) == ch).collect();
        let top = v.iter().map(|s| s.bbox[1]).fold(f32::MAX, f32::min);
        let bot = v.iter().map(|s| s.bbox[3]).fold(f32::MIN, f32::max);
        bot - top
    };
    assert!(span('|') > 1.2, "{}", span('|'));
    assert!(span('{') > 1.2);
    assert!((span('|') - span('{')).abs() < 0.2);
}

#[test]
fn sqrt_covers_radicand() {
    let l = lay("\\sqrt{x+1}", false);
    let sq = first_of_kind(&l, |k| matches!(k, NodeKind::Sqrt { .. }));
    let rad = under(&l, *sq.children.last().unwrap());
    let rs = rules(&l);
    assert_eq!(rs.len(), 1, "one vinculum");
    let r = rs[0];
    let ShapeKind::Rule { x, w, .. } = r.kind else { unreachable!() };
    let left = rad.iter().map(|s| s.bbox[0]).fold(f32::MAX, f32::min);
    let right = rad.iter().map(|s| s.bbox[2]).fold(f32::MIN, f32::max);
    let top = rad.iter().map(|s| s.bbox[1]).fold(f32::MAX, f32::min);
    assert!(x <= left + 0.02 && x + w >= right - 0.02, "rule {x}..{} radicand {left}..{right}", x + w);
    assert!(r.bbox[3] <= top, "rule above radicand");
    // taller radicand picks a bigger radical sign
    let tall = lay("\\sqrt{\\frac{a}{\\frac{b}{c}}}", true);
    let s1 = find_ch(&l, '\u{221A}');
    let s2 = find_ch(&tall, '\u{221A}');
    assert!(height(s2) > height(s1) * 1.5);
}

#[test]
fn sqrt_with_index_places_degree_left_and_small() {
    let l = lay("\\sqrt[3]{x}", false);
    let three = find_ch(&l, '3');
    let surd = find_ch(&l, '\u{221A}');
    let x = find_ch(&l, '\u{1D465}');
    assert!(cx(three) < cx(x));
    assert!(three.bbox[0] < surd.bbox[2]);
    assert!(height(three) < height(x));
    assert!(cy(three) < cy(surd), "degree is raised");
    let plain = lay("\\sqrt{x}", false);
    assert!(l.width > plain.width);
}

#[test]
fn matrix_rows_stack_and_columns_align() {
    let l = lay("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}", true);
    let a = find_ch(&l, '\u{1D44E}');
    let b = find_ch(&l, '\u{1D44F}');
    let c = find_ch(&l, '\u{1D450}');
    let d = find_ch(&l, '\u{1D451}');
    assert!(cy(c) > cy(a) + 0.5, "row two below row one");
    assert!((cy(a) - cy(b)).abs() < 0.2);
    assert!(cx(b) > cx(a) + 0.5);
    assert!((cx(a) - cx(c)).abs() < 0.1, "columns centred");
    assert!(cx(d) > cx(c));
    let open = find_ch(&l, '(');
    assert!(height(open) >= (cy(c) - cy(a)) + 0.3, "parens span both rows");
    for env in ["matrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix"] {
        let tex = format!("\\begin{{{env}}} 1 & 2 \\\\ 3 & 4 \\end{{{env}}}");
        assert!(typeset(&tex, true).is_ok(), "{env}");
    }
    let m = first_of_kind(&l, |k| matches!(k, NodeKind::Matrix { .. }));
    assert_eq!(m.children.len(), 4);
}

#[test]
fn cases_environment_has_left_brace_only() {
    let l = lay("f(x)=\\begin{cases} 1 & x>0 \\\\ 0 & \\text{otherwise} \\end{cases}", true);
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == '{'));
    assert!(!l.shapes.iter().any(|s| glyph_ch(s) == '}'));
    let one = find_ch(&l, '1');
    let o = l.shapes.iter().find(|s| glyph_ch(s) == 'o').unwrap();
    assert!(cy(o) > cy(one) + 0.5);
}

#[test]
fn accents_sit_above_base() {
    for acc in ["hat", "bar", "vec", "dot", "ddot", "tilde"] {
        let l = lay(&format!("\\{acc}{{x}}"), false);
        let x = find_ch(&l, '\u{1D465}');
        let top = l.shapes.iter().map(|s| s.bbox[1]).fold(f32::MAX, f32::min);
        assert!(top < x.bbox[1] - 0.05, "{acc}: accent above x ({top} vs {})", x.bbox[1]);
        assert!(l.shapes.len() >= 2, "{acc}");
    }
    let o = lay("\\overline{xy}", false);
    assert_eq!(rules(&o).len(), 1);
    let u = lay("\\underline{xy}", false);
    assert_eq!(rules(&u).len(), 1);
    assert!(rules(&u)[0].bbox[1] > 0.0, "underline below baseline");
}

#[test]
fn greek_symbols_and_operators() {
    let l = lay("\\alpha+\\beta\\le\\Gamma \\pm \\infty \\partial \\nabla \\in \\forall \\exists \\to", true);
    assert!(glyphs(&l).len() >= 11);
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == '\u{1D6FC}'), "italic alpha");
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == '\u{0393}'), "upright Gamma");
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == '\u{2264}'));
    assert!(l.shapes.iter().any(|s| glyph_ch(s) == '\u{1D715}'), "italic partial");
    let h = lay("h", false);
    assert!(h.shapes.iter().any(|s| glyph_ch(s) == '\u{210E}'), "Planck h");
}

#[test]
fn spacing_between_atom_classes() {
    let tight = lay("a{=}b", false);
    let spaced = lay("a=b", false);
    assert!(spaced.width > tight.width + 0.2, "relations get thick spaces");
    let bin = lay("a+b", false);
    let unary = lay("+b", false);
    let b_bin = find_ch(&bin, '\u{1D44F}');
    let b_un = find_ch(&unary, '\u{1D44F}');
    assert!(b_bin.bbox[0] > b_un.bbox[0] + 0.3, "binary plus is spaced, leading plus is demoted");
    let q = lay("a\\quad b", false);
    let p = lay("ab", false);
    assert!((q.width - p.width - 1.0).abs() < 1e-3);
    let neg = lay("a\\!b", false);
    assert!(neg.width < p.width);
    for sp in ["\\,", "\\:", "\\;", "\\ ", "\\qquad"] {
        assert!(lay(&format!("a{sp} b"), false).width > p.width, "{sp}");
    }
}

#[test]
fn text_and_font_commands() {
    let t = lay("\\text{if } x", false);
    assert!(t.shapes.iter().any(|s| glyph_ch(s) == 'i'));
    let r = lay("\\mathrm{d}x", false);
    assert!(r.shapes.iter().any(|s| glyph_ch(s) == 'd'));
    let b = lay("\\mathbf{v}", false);
    assert!(b.shapes.iter().any(|s| glyph_ch(s) == '\u{1D42F}'));
    let bb = lay("\\mathbb{R}", false);
    assert!(bb.shapes.iter().any(|s| glyph_ch(s) == '\u{211D}'));
    let c = lay("\\mathcal{L}", false);
    assert!(c.shapes.iter().any(|s| glyph_ch(s) == '\u{2112}'));
    assert!(typeset("\\mathbb{Q}\\mathbb{N}\\mathbf{x}\\mathsf{A}\\mathtt{b}\\mathfrak{g}", false).is_ok());
}

#[test]
fn colour_and_label_propagate() {
    let l = lay("a + \\color{red}{b c} + {\\color{#00ff88} d} e", false);
    let col = |ch: char| l.shapes.iter().find(|s| glyph_ch(s) == ch).unwrap().color.clone();
    assert_eq!(col('\u{1D44E}'), None);
    assert_eq!(col('\u{1D44F}').as_deref(), Some("red"));
    assert_eq!(col('\u{1D450}').as_deref(), Some("red"));
    assert_eq!(col('\u{1D451}').as_deref(), Some("#00ff88"));
    assert_eq!(col('\u{1D452}'), None);

    let l = lay("\\id{lhs}{\\frac{a}{b}} = \\color{blue} c^2", true);
    let id = l.ast.find_label("lhs").expect("label found");
    assert_eq!(l.ast.node(id).label.as_deref(), Some("lhs"));
    assert!(matches!(l.ast.node(id).kind, NodeKind::Frac { .. }), "single-item argument is labelled directly");
    let inside = under(&l, id);
    assert!(inside.len() >= 3, "glyphs and rule under the label");
    assert!(l.ast.descendants(id).len() >= 2);
    let c = find_ch(&l, '\u{1D450}');
    assert_eq!(c.color.as_deref(), Some("blue"));
    assert!(inside.iter().all(|s| s.color.is_none()));
    assert!(l.ast.find_label("nope").is_none());
    let l2 = lay("\\id{pair}{a+b}", false);
    let pid = l2.ast.find_label("pair").unwrap();
    assert_eq!(l2.ast.descendants(pid).len(), 3);
}

#[test]
fn every_shape_node_exists_and_ids_are_preorder() {
    let texs = [
        "x=\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}",
        "e^{i\\pi}+1=0",
        "\\int_{-\\infty}^{\\infty} e^{-x^2}\\,dx=\\sqrt{\\pi}",
        "\\begin{bmatrix}1&2\\\\3&4\\end{bmatrix}",
        "\\left(\\sum_{k=1}^n k\\right)^2",
    ];
    for tex in texs {
        let l = lay(tex, true);
        for s in &l.shapes {
            assert!(l.ast.contains(s.node), "{tex}: dangling node {:?}", s.node);
        }
        for (i, n) in l.ast.nodes.iter().enumerate() {
            assert_eq!(n.id.0 as usize, i);
            for &c in &n.children {
                assert!(c.0 as usize > i, "preorder: children after parent");
                assert_eq!(l.ast.node(c).parent, Some(n.id));
            }
        }
        assert_eq!(l.ast.descendants(l.ast.root).len(), l.ast.nodes.len() - 1);
        let again = lay(tex, true);
        assert_eq!(l, again, "deterministic");
    }
}

#[test]
fn ancestors_and_descendants() {
    let l = lay("\\frac{a}{b}", true);
    let frac = first_of_kind(&l, |k| matches!(k, NodeKind::Frac { .. }));
    let a = l.ast.node(frac.children[0]);
    let anc = l.ast.ancestors(a.id);
    assert_eq!(anc.first(), Some(&frac.id));
    assert_eq!(anc.last(), Some(&l.ast.root));
    assert!(l.ast.descendants(frac.id).contains(&a.id));
    assert!(l.ast.ancestors(l.ast.root).is_empty());
}

#[test]
fn reading_order_is_left_to_right_numerator_first_base_first() {
    let l = lay("\\frac{a}{b}+c", false);
    let order: Vec<char> = glyphs(&l).iter().map(|s| glyph_ch(s)).collect();
    let pos = |c: char| order.iter().position(|&x| x == c).unwrap();
    assert!(pos('\u{1D44E}') < pos('\u{1D44F}'));
    assert!(pos('\u{1D44F}') < pos('+'));
    assert!(pos('+') < pos('\u{1D450}'));
    let l = lay("x^2 y", false);
    let order: Vec<char> = glyphs(&l).iter().map(|s| glyph_ch(s)).collect();
    assert_eq!(order[0], '\u{1D465}');
    assert_eq!(*order.last().unwrap(), '\u{1D466}');
    let l = lay("a b c d", false);
    let xs: Vec<f32> = glyphs(&l).iter().map(|s| s.bbox[0]).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn glyph_paths_are_drawn_in_layout_coordinates() {
    let l = lay("x", false);
    let s = &l.shapes[0];
    let ShapeKind::Glyph { path, .. } = &s.kind else { panic!() };
    assert!(path.iter().any(|c| matches!(c, PathCmd::Move(_))));
    assert!(path.iter().any(|c| matches!(c, PathCmd::Close)));
    let pts: Vec<[f32; 2]> = path
        .iter()
        .flat_map(|c| match *c {
            PathCmd::Move(p) | PathCmd::Line(p) => vec![p],
            PathCmd::Quad(a, b) => vec![a, b],
            PathCmd::Cubic(a, b, c) => vec![a, b, c],
            PathCmd::Close => vec![],
        })
        .collect();
    for p in &pts {
        assert!(p[0] >= s.bbox[0] - 0.02 && p[0] <= s.bbox[2] + 0.02, "{p:?} {:?}", s.bbox);
        assert!(p[1] >= s.bbox[1] - 0.02 && p[1] <= s.bbox[3] + 0.02, "{p:?} {:?}", s.bbox);
    }
    // x-height letter: about half an em tall, resting on the baseline
    assert!(l.ascent > 0.3 && l.ascent < 0.8);
    assert!(s.bbox[3] < 0.05 && s.bbox[3] > -0.05);
}

#[test]
fn errors_are_reported_not_panicked() {
    let bad = [
        "\\frac{a}",
        "\\frac",
        "{",
        "}",
        "x^",
        "x_",
        "x^a^b",
        "x_a_b",
        "\\unknowncmd",
        "\\left( x",
        "x \\right)",
        "\\left",
        "\\begin{pmatrix} a & b",
        "\\begin{nosuch} a \\end{nosuch}",
        "\\begin{pmatrix} a \\end{bmatrix}",
        "a & b",
        "a \\\\ b",
        "\\sqrt[3",
        "\\end{pmatrix}",
        "\\color{red",
        "\\id{a}",
        "\\text{abc",
        "\\left\\foo x \\right)",
        "\\middle| x",
    ];
    for tex in bad {
        let e = typeset(tex, true).expect_err(tex);
        assert!(!e.message.is_empty(), "{tex}");
        assert!(e.pos <= tex.chars().count(), "{tex}: pos {} past end", e.pos);
    }
    let e = typeset("a + \\bogus", true).unwrap_err();
    assert!(e.message.contains("bogus"));
    assert_eq!(e.pos, 4);
}

#[test]
fn garbage_input_never_panics() {
    let junk = ["", " ", "\\", "\\\\", "^", "_", "&", "{}", "{{}}", "\\left.\\right.", "\u{1F600}", "a\u{0}b", "\\frac{}{}", "x^{}", "\\sqrt{}", "\\begin{matrix}\\end{matrix}", "\\begin{cases}\\\\\\end{cases}", "\\hat{}", "$", "%", "\\text{}", "\\sum^", "'", "f''''"];
    for tex in junk {
        for display in [true, false] {
            let _ = typeset(tex, display);
        }
    }
}

#[test]
fn commands_smoke() {
    let texs = [
        "\\sin\\cos\\tan\\log\\ln\\exp\\max\\min\\det\\gcd",
        "\\iint f \\oint g \\prod h \\bigcup A \\bigcap B \\coprod C",
        "a\\times b\\cdot c\\div d \\mp e \\ne f \\approx g\\equiv h \\subset i\\supset j\\cup k\\cap l",
        "\\ldots \\cdots \\vdots \\ddots a'' f' \\prime",
        "\\widehat{xy}\\widetilde{xy}\\overline{abc}",
        "\\binom{n}{k}",
        "\\operatorname{rank}(A)",
        "\\left\\langle x,y \\right\\rangle \\left\\| v \\right\\|",
        "\\sqrt{\\sqrt{\\sqrt{2}}}",
        "\\frac{\\frac{1}{x}+\\frac{1}{y}}{\\frac{1}{x+y}}",
        "x_{n+1}=x_n-\\frac{f(x_n)}{f'(x_n)}",
        "\\lim_{n\\to\\infty}\\left(1+\\frac1n\\right)^n=e",
        "a\\leftarrow b \\Rightarrow c \\Leftrightarrow d \\mapsto e",
    ];
    for tex in texs {
        let l = lay(tex, true);
        assert!(l.width > 0.0, "{tex}");
        let l = lay(tex, false);
        assert!(l.width > 0.0, "{tex}");
    }
}
