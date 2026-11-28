//! Contact sheet of typeset equations: `cargo run -p prayog-raster --example typeset_golden`.
//! Writes `exports/img/typeset-golden.png` (white glyphs on the dark Prayog background).
use prayog_raster::{draw_text, encode_png, parse_color};
use prayog_typeset::{typeset, PathCmd, ShapeKind};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

const EQUATIONS: &[&str] = &[
    r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
    r"e^{i\pi}+1=0",
    r"\int_{-\infty}^{\infty} e^{-x^2}\,dx=\sqrt{\pi}",
    r"e^x=\sum_{n=0}^{\infty}\frac{x^n}{n!}",
    r"A(x)=\int_0^x f(t)\,dt",
    r"\lim_{n\to\infty}\left(1+\frac{1}{n}\right)^n=e",
    r"\sum_{k=1}^{n} k=\frac{n(n+1)}{2}",
    r"\prod_{i=1}^{n} a_i",
    r"\frac{d}{dx}\sin x=\cos x",
    r"\frac{\partial^2 u}{\partial t^2}=c^2\nabla^2 u",
    r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
    r"\begin{bmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ 0 & 0 & 1 \end{bmatrix}",
    r"\begin{vmatrix} a & b \\ c & d \end{vmatrix}=ad-bc",
    r"f(x)=\begin{cases} x^2 & x\ge 0 \\ -x & x<0 \end{cases}",
    r"\frac{1}{1+\frac{1}{1+\frac{1}{x}}}",
    r"\sqrt{1+\sqrt{1+\sqrt{1+x}}}",
    r"\sqrt[3]{\frac{a}{b}}",
    r"\left(\frac{\frac{a}{b}}{\frac{c}{d}}\right)",
    r"\left[\sum_{i=1}^{n}\frac{x_i^2}{\sigma_i^2}\right]^{1/2}",
    r"\left\{\frac{a}{b}\right\}\left|\frac{x}{y}\right|",
    r"\hat{x}+\bar{y}+\vec{v}+\dot{a}+\ddot{b}+\tilde{c}",
    r"\overline{AB}+\underline{CD}+\widehat{xyz}",
    r"\alpha\beta\gamma\delta\epsilon\theta\lambda\mu\pi\sigma\phi\omega",
    r"\Gamma\Delta\Theta\Lambda\Xi\Pi\Sigma\Phi\Psi\Omega",
    r"a\pm b\times c\cdot d\div e\le f\ge g\ne h\approx i\equiv j",
    r"x\in A\subset B\cup C\cap D\forall y\exists z",
    r"f:X\to Y,\quad x\mapsto x^2",
    r"1+2+\cdots+n,\ \ x_1,\ldots,x_n",
    r"\sin^2\theta+\cos^2\theta=1",
    r"\log_2 8=\ln e^3=3",
    r"\lim_{x\to 0}\frac{\sin x}{x}=1",
    r"\max_{x\in S} f(x)\quad\min_{y} g(y)",
    r"\mathbb{R}\subset\mathbb{C},\ \mathbf{v}\in\mathbb{R}^n,\ \mathcal{L}\{f\}",
    r"\text{area}=\pi r^2\ \text{for } r>0",
    r"\oint_C \vec{F}\cdot d\vec{r}=\iint_S (\nabla\times\vec{F})\cdot d\vec{S}",
    r"\int_0^1\int_0^1 xy\,dx\,dy",
    r"f(x)=f(a)+f'(a)(x-a)+\frac{f''(a)}{2!}(x-a)^2+\cdots",
    r"\binom{n}{k}=\frac{n!}{k!(n-k)!}",
    r"x_{n+1}=x_n-\frac{f(x_n)}{f'(x_n)}",
    r"a_1^2+a_2^2=\sum_{i=1}^{2}a_i^2",
    r"\frac{a+b}{c+d}\cdot\frac{e}{f}",
    r"\sqrt{x^2+y^2+z^2}",
    r"\|v\|=\sqrt{\langle v,v\rangle}",
    r"\sum_{i=1}^{n}\sum_{j=1}^{m} a_{ij}",
    r"\bigcup_{i=1}^{n} A_i\ne\emptyset",
    r"P(A\mid B)=\frac{P(B\mid A)P(A)}{P(B)}",
    r"\mu=\frac{1}{N}\sum_{i=1}^{N}x_i,\ \sigma^2=\frac{1}{N}\sum_{i}(x_i-\mu)^2",
    r"\nabla\cdot\vec{E}=\frac{\rho}{\varepsilon_0}",
    r"{\color{red}a}^2+{\color{#4cc9f0}b}^2=\color{#f9c74f}{c^2}",
    r"\int_a^b f'(x)\,dx=f(b)-f(a)",
    r"\left.\frac{dy}{dx}\right|_{x=0}",
    r"\mathrm{d}x\ \text{vs}\ dx,\ \operatorname{rank}(A)",
    r"\bigl(\frac{a}{b}\bigr)\ \Bigl[\frac{a}{b}\Bigr]\ \biggl\{\frac{a}{b}\biggr\}\ \Biggl|\frac{a}{b}\Biggr|",
    r"\big| x \big|\ \Big\langle u,v \Big\rangle\ \bigg/ \Bigg\|",
    r"x\phantom{yyy}z\quad x\hphantom{yyy}z\quad\frac{\vphantom{\frac{a}{b}}1}{2}",
    r"A \iff B,\ A \implies B,\ A \impliedby B,\ A \Longrightarrow B,\ A \Longleftrightarrow B",
];

fn fill_shape(pm: &mut Pixmap, shape: &prayog_typeset::Shape, ox: f32, oy: f32, px: f32) {
    let rgba = shape.color.as_deref().map(parse_color).unwrap_or([236, 238, 245, 255]);
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
    paint.anti_alias = true;
    let tf = Transform::from_row(px, 0.0, 0.0, px, ox, oy);
    match &shape.kind {
        ShapeKind::Rule { x, y, w, h } => {
            if let Some(r) = Rect::from_xywh(*x, *y, *w, *h) {
                pm.fill_rect(r, &paint, tf, None);
            }
        }
        ShapeKind::Glyph { path, .. } => {
            let mut pb = PathBuilder::new();
            for c in path {
                match *c {
                    PathCmd::Move(p) => pb.move_to(p[0], p[1]),
                    PathCmd::Line(p) => pb.line_to(p[0], p[1]),
                    PathCmd::Quad(a, b) => pb.quad_to(a[0], a[1], b[0], b[1]),
                    PathCmd::Cubic(a, b, c) => pb.cubic_to(a[0], a[1], b[0], b[1], c[0], c[1]),
                    PathCmd::Close => pb.close(),
                }
            }
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, tf, None);
            }
        }
    }
}

fn main() {
    let (cols, tw, th) = (5u32, 380u32, 150u32);
    let rows = (EQUATIONS.len() as u32).div_ceil(cols);
    let mut pm = Pixmap::new(cols * tw, rows * th).expect("pixmap");
    let bg = parse_color("#0f1117");
    pm.fill(Color::from_rgba8(bg[0], bg[1], bg[2], 255));
    let mut failures = 0;
    for (i, tex) in EQUATIONS.iter().enumerate() {
        let (cx, cy) = ((i as u32 % cols) as f32 * tw as f32, (i as u32 / cols) as f32 * th as f32);
        // tile frame
        let mut frame = Paint::default();
        frame.set_color(Color::from_rgba8(40, 44, 58, 255));
        if let Some(r) = Rect::from_xywh(cx + tw as f32 - 1.0, cy, 1.0, th as f32) {
            pm.fill_rect(r, &frame, Transform::identity(), None);
        }
        if let Some(r) = Rect::from_xywh(cx, cy + th as f32 - 1.0, tw as f32, 1.0) {
            pm.fill_rect(r, &frame, Transform::identity(), None);
        }
        let label: String = tex.chars().take(58).collect();
        draw_text(&mut pm, cx + 8.0, cy + 15.0, &label, 11.0, "#7d8599", "left", 1.0);
        match typeset(tex, true) {
            Ok(l) => {
                let avail_w = tw as f32 - 24.0;
                let avail_h = th as f32 - 34.0;
                let hgt = (l.ascent + l.descent).max(0.1);
                let px = 40.0f32.min(avail_w / l.width.max(0.1)).min(avail_h / hgt);
                let ox = cx + (tw as f32 - l.width * px) / 2.0;
                let oy = cy + 24.0 + (avail_h - hgt * px) / 2.0 + l.ascent * px;
                for s in &l.shapes {
                    fill_shape(&mut pm, s, ox, oy, px);
                }
            }
            Err(e) => {
                failures += 1;
                eprintln!("FAILED {tex}: {e}");
                draw_text(&mut pm, cx + 8.0, cy + 70.0, &format!("ERROR: {e}"), 12.0, "#ff6b6b", "left", 1.0);
            }
        }
    }
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exports/img/typeset-golden.png");
    let png = encode_png(&pm).expect("encode png");
    std::fs::write(&out, png).expect("write png");
    println!("wrote {} ({} equations, {} failed)", out.display(), EQUATIONS.len(), failures);
    assert_eq!(failures, 0, "some equations failed to typeset");
}
