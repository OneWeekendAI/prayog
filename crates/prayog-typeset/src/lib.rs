//! TeX-math subset typesetter.
//!
//! `typeset(tex, display)` parses TeX math into a [`MathAst`] and lays it out with the
//! OpenType MATH table of STIX Two Math, producing glyph outline paths and rules tagged
//! with AST node ids. Units are em (font size 1); the origin is the left end of the
//! baseline; y points down.
//!
//! # Coordinate convention
//! Every shape's `bbox` is `[x0, y0, x1, y1]` in em with y down, so glyph ink above the
//! baseline has negative y. `Layout::ascent`/`descent` are positive distances from the baseline.
//!
//! # Supported syntax
//! - Scripts `^` `_` (with MATH-table kerning), primes `f'`, `f''` (merged into one tight
//!   full-size mark), `\limits`/`\nolimits` on big operators
//! - `\frac \dfrac \tfrac \binom \sqrt[n]{}`, `\left \middle \right` stretchy delimiters
//! - Greek, relations, arrows, binary operators, `\sum \int \prod \lim`, named functions (`\sin`)
//! - Accents (`\hat \vec \bar \dot \widehat ...`), `\overline \underline`
//! - Fonts `\mathrm \mathbf \mathbb \mathcal \mathfrak \mathsf \mathtt \boldsymbol`,
//!   `\text{..}`, `\operatorname{..}`, spaces `\, \; \quad \qquad`
//! - Environments `matrix pmatrix bmatrix Bmatrix vmatrix Vmatrix cases`
//! - Chemistry: `\ce{..}` (mhchem subset: formulas, charges, state symbols, arrows, isotopes),
//!   `\rightleftharpoons`, `\xrightarrow[below]{above}`, `\xleftarrow`
//! - `\color{..}{..}` colouring; unsupported input yields a `TypesetError` with a position

mod ast;
mod chem;
mod font;
mod layout;
mod parser;
#[cfg(test)]
mod font_coverage;

pub use ast::{ArrowKind, Class, MathAst, MatrixEnv, Node, NodeId, NodeKind};

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShapeKind {
    Glyph { ch: char, path: Vec<PathCmd> },
    Rule { x: f32, y: f32, w: f32, h: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub node: NodeId,
    pub color: Option<String>,
    pub kind: ShapeKind,
    /// `[x0, y0, x1, y1]` in layout coordinates.
    pub bbox: [f32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub shapes: Vec<Shape>,
    pub ast: MathAst,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypesetError {
    pub message: String,
    /// Character index into the input.
    pub pos: usize,
}

impl fmt::Display for TypesetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at position {})", self.message, self.pos)
    }
}

impl std::error::Error for TypesetError {}

/// Typeset TeX math. `display` selects display style (otherwise text/inline style).
pub fn typeset(tex: &str, display: bool) -> Result<Layout, TypesetError> {
    let tree = parser::parse(tex)?;
    let ast = MathAst::from_tree(tree);
    Ok(layout::layout(ast, display))
}
