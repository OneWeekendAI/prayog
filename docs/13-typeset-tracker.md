# 13 - Typesetting tracker (M5)

Status (2026-11-27): T1-T4 are done and verified against the repo (crates, tests and the golden sheet exist); the equation step morph is done too (Q4a). Tool counts quoted below are historical.

Decisions: D1 and D1a in [10-decisions](10-decisions.md). Branch `m5-typesetting`.

## T1 - `prayog-typeset` crate
- [x] Vendor STIX Two Math (.otf + OFL) in `crates/prayog-typeset/assets/`
- [x] Parser: TeX subset to `MathAst` with stable node ids
- [x] Layout from the MATH table (fractions, scripts, radicals, big operators with limits, stretchy delimiters, accents, matrices/cases, spacing classes, text)
- [x] Output: glyph outline paths + rules tagged with node ids, bbox and baseline
- [x] Unit tests per construct
- [x] Golden contact sheet `docs/img/typeset-golden.png` (~50 equations), reviewed against KaTeX

Notes (T1): crate `crates/prayog-typeset` (parser.rs, ast.rs, layout.rs, font.rs); STIX Two Math 2.x full font, 808 KB raw. 27 construct tests. Golden sheet: `cargo run -p prayog-raster --example typeset_golden` (52 equations). Known: a prime plus an explicit `^` (`f'^2`) uses the plain script path.

## T2 - IR + engine
- [x] `math` object kind (tex, size, color, anchor/align, per-node colours)
- [x] Display list item for filled vector paths (`Item::Shape`); prayog-raster and web renderer
- [x] ui_schema Inspector fields (`color_map` field kind for per-part colours)
- [x] wasm size check: 448,178 B raw / 169,913 B gzip -9 before; 725,043 B / 325,676 B after (+155,763 B gzip, budget 250 KB). Font subset 136 KB (98 KB gz); `assets/subset.sh` regenerates it, the full font is no longer vendored

## T3 - Tools + lint
- [x] `text_math` (tier 1, text toolset; 156 tools); `text_equation` takes `lines` + `tex:true` (`<id>.l0..`)
- [x] Multi-line `align_on: "="` (GAPS #7; plain text uses the width table, tex uses the first top-level glyph via `math::top_level_x`)
- [x] `anim_write`/`anim_draw` reveal in glyph order (default duration ~12 glyphs/s; equation groups line by line); `anim_highlight`/`anim_recolor` take `parts` (recolor action has optional `parts`, per-node colour override in the engine; ui_schema field kind `name_list`). Tests: `crates/prayog-tools/tests/p11.rs`
- Notes (T3a): a part recolor overrides `node_colors`; a highlight restores each part to its `node_colors` colour or the object colour. `parts` needs a math object (target one line of a tex equation, e.g. `eq.l0`).
- [x] Lint uses math bboxes (`placed_at` merges a math object's glyph shapes into one box, so off_canvas, text_overlap, tick_overlap and autofix see it); scene_schema, catalog, style guide and make_lesson prompt tell authors to use TeX. Tests: `crates/prayog-tools/tests/p12.rs`
- [x] FTC project uses real math (`projects/ftc/build.mjs`); contact sheet reviewed; GAPS #7 marked fixed

## Backlog (M5, not done)
- [x] Equation step morph (AST-diff transform) on the node ids from `prayog-typeset`: `anim_morph_math` (Q4a), a `morph` action matched in `prayog-core/src/morph.rs`. (`anim_morph` stays the polygon morph.) Tracked here, in [08-roadmap](08-roadmap.md) Phase 1 and in [11-mcp-first-launch](11-mcp-first-launch.md) M5.

## T4 - TeX pass (curriculum scorecard gap #6)
- [x] Inline math in text: `$...$` in captions, titles and any text object is typeset with prayog-typeset at the text size on the text baseline (`prayog-core/src/rich.rs`); a math segment is one unbreakable word when wrapping, `\$` is a literal dollar, `{...}` inside `$...$` is never a text template, bad TeX is a validate error, `export_vtt` reads math as plain text (`n(n+1)/2`, `P(A|B)`). Emitted as `Item::Text` runs plus `Item::Shape`s, so prayog-raster and the web renderer need no change.
- [x] TeX: `\big \Big \bigg \Bigg` (+ l/r/m), `\phantom \hphantom \vphantom`, `\iff \implies \impliedby \Longrightarrow \Longleftrightarrow`. The subset font has no U+27FA/U+27F8, so the long double arrows map to the short glyphs (U+21D4, U+21D0). Golden sheet regenerated (56 equations).
- [x] `align_on`: a line without the token is a continuation line and starts under the right-hand side; it is an error only when no line has the token.
- [x] `anim_write` `mode`: `term` (default; whole top-level atoms, whole fractions, scripts, `\text` words), `glyph` (old behaviour; engine default for a bare `create` action), `fade`. Stored as `mode` on the `create` action. `anim_draw` stays glyph by glyph.
- Tests: `crates/prayog-typeset/tests/tex_pass.rs` (3), `crates/prayog-tools/tests/p15.rs` (6), unit tests in `rich.rs` and `template.rs`. p11 `align_on_errors_name_the_line` changed with the spec (a missing token is now a continuation line).
