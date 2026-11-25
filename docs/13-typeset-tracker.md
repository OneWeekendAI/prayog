# 13 - Typesetting tracker (M5)

Decisions: D1 and D1a in [10-decisions](10-decisions.md). Branch `m5-typesetting`.

## T1 - `lemma-typeset` crate
- [x] Vendor STIX Two Math (.otf + OFL) in `crates/lemma-typeset/assets/`
- [x] Parser: TeX subset to `MathAst` with stable node ids
- [x] Layout from the MATH table (fractions, scripts, radicals, big operators with limits, stretchy delimiters, accents, matrices/cases, spacing classes, text)
- [x] Output: glyph outline paths + rules tagged with node ids, bbox and baseline
- [x] Unit tests per construct
- [x] Golden contact sheet `docs/img/typeset-golden.png` (~50 equations), reviewed against KaTeX

Notes (T1): crate `crates/lemma-typeset` (parser.rs, ast.rs, layout.rs, font.rs); STIX Two Math 2.x full font, 808 KB raw. 27 construct tests. Golden sheet: `cargo run -p lemma-raster --example typeset_golden` (52 equations). Known: a prime plus an explicit `^` (`f'^2`) uses the plain script path.

## T2 - IR + engine
- [x] `math` object kind (tex, size, color, anchor/align, per-node colours)
- [x] Display list item for filled vector paths (`Item::Shape`); lemma-raster and web renderer
- [x] ui_schema Inspector fields (`color_map` field kind for per-part colours)
- [x] wasm size check: 448,178 B raw / 169,913 B gzip -9 before; 725,043 B / 325,676 B after (+155,763 B gzip, budget 250 KB). Font subset 136 KB (98 KB gz); `assets/subset.sh` regenerates it, the full font is no longer vendored

## T3 - Tools + lint
- [ ] `text_math`; `text_equation` takes tex
- [ ] Multi-line `align_on: "="` (GAPS #7)
- [ ] `anim_write`/`anim_draw` reveal in glyph order; `anim_highlight`/recolour by node id
- [ ] Lint uses math bboxes; scene_schema, catalog, make_lesson prompt
- [ ] FTC project uses real math; contact sheet reviewed; GAPS #7 marked fixed

## Next M5 item (out of scope here)
- Equation step morph (AST-diff transform).
