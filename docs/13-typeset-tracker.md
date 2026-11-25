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
- [x] `text_math` (tier 1, text toolset; 156 tools); `text_equation` takes `lines` + `tex:true` (`<id>.l0..`)
- [x] Multi-line `align_on: "="` (GAPS #7; plain text uses the width table, tex uses the first top-level glyph via `math::top_level_x`)
- [x] `anim_write`/`anim_draw` reveal in glyph order (default duration ~12 glyphs/s; equation groups line by line); `anim_highlight`/`anim_recolor` take `parts` (recolor action has optional `parts`, per-node colour override in the engine; ui_schema field kind `name_list`). Tests: `crates/lemma-tools/tests/p11.rs`
- Notes (T3a): a part recolor overrides `node_colors`; a highlight restores each part to its `node_colors` colour or the object colour. `parts` needs a math object (target one line of a tex equation, e.g. `eq.l0`).
- [x] Lint uses math bboxes (`placed_at` merges a math object's glyph shapes into one box, so off_canvas, text_overlap, tick_overlap and autofix see it); scene_schema, catalog, style guide and make_lesson prompt tell authors to use TeX. Tests: `crates/lemma-tools/tests/p12.rs`
- [x] FTC project uses real math (`projects/ftc/build.mjs`); contact sheet reviewed; GAPS #7 marked fixed

## Next M5 item (out of scope here)
- Equation step morph (AST-diff transform).
