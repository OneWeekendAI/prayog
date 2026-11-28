# Math review fix tracker (started 2026-11-27)

Source reviews: [math-docs-review.md](math-docs-review.md), [math-code-review.md](math-code-review.md).
Rule: one item per commit, `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` green, push to main after each.

## Quick fixes
- [x] F1 Storyboard steps accept tier-2 tools (lesson.rs:339, follow timeline_beat's rule)
- [x] F2 Expression parser depth + length cap (prayog-core expr.rs) — no stack overflow from MCP input
- [x] F3 push_arrowed panic on empty/NaN segment (motion.rs:361)
- [x] F4 IR upper bounds on duration / aspect / size (ir.rs:429-432)
- [x] F5 Docs refresh: README (tool count, crates, save command), docs/README index, roadmap 08 + 11 status, taylor GAPS fixed marks

## Infrastructure
- [x] F6 CI: GitHub Actions for test, clippy, wasm build (Playwright if cheap)

## Performance / code health
- [~] F7 Cache static graph samples — tried in 98a6973, reverted: no measurable speedup on ftc/taylor (sampling is not the bottleneck; profile export before retrying)
- [x] F8 Editor: avoid per-paint JSON.parse / per-edit stringify when Advanced closed (Editor.tsx)
- [x] F9 One `require_object` helper for "no object" errors
- [x] F10 Split giant functions (Compiled::gen, lesson.rs)

## Lesson quality
- [x] Q1 lesson_retime dead-time fix; lint: mid-fade empty frames, lone glyphs, text over curves
- [ ] Q2 Curriculum quality pass (target avg visual 4; primary topics first)
  - [x] Q2a anim_write never shows lone fragments on wide TeX (per-term fade-in default)
  - [x] Q2b Inline $math$ in captions at caption size in sans face; `\\color{role}`; number_line_jump label_size for TeX labels
  - [x] Q2c Rebuild 5 fixed-layout recipes (angle sum, circle area, Pythagoras, limit, derivative slope) on layout rules
  - [x] Q2d New primitives: grid_of_squares, rearrange, balance_scale, function_box
  - [x] Q2e Rebuild 32 curriculum topics from scratch (v3) and rescore; target avg visual >= 4 — done: avg 3.31 → 3.83, 24/32 at 4, target not met (see projects/curriculum-v3/SCORECARD.md)

## Missing features
- [x] M6 packaging (cargo-dist binaries, .mcpb, npx prayog-mcp, gallery) — set up, not published (see RELEASING.md)
- [x] Voice-over / TTS: `narrate`, `narration_set`, `export_video` `narration: true`, player audio sync
- [x] Equation morph (AST diff): `anim_morph_math` (Q4a)
- [x] GIF export
- [x] Interactive player (sliders, beat navigation)

## Follow-ups found while fixing
- [x] F5b Docs-review items for docs 02, 03, 09, 13; docs-12 renumbering (catalog vs tracker share number 12)
- [x] Q1b lesson_autofix fixers for empty_frame, lone_glyph, text_over_curve (8/2/5 hits on curriculum-v2)
- [x] F5c Taylor GAPS #4 (re-test), #5 (per-beat id on lesson_storyboard), #6 (`-0` returned)
- [x] Q2b2 `\color{role}` should resolve custom palette_set roles, not only the default palette

## Q3 tool fixes from the curriculum-v3 gaps (105 gaps, 78 workarounds)
- [x] Q3a Storyboard steps accept rearrange, function_box, balance_scale and tier-2 creators (layout_axes, grid_transform, text_math, text_value, ui_slider); lesson/output/recipe tools still rejected
- [x] Q3b Storyboard keeps pre-built objects and vars (no scene reset / append dance); pre-built objects visible from t=0 (no near-empty frame 0); per-beat `persist` so figures aren't auto-faded at beat end
- [x] Q3c Consecutive anim_tween_var steps in a beat run in sequence
- [x] Q3d balance_scale / function_box: size control, hidden until revealed, larger labels, >12 pan items, function_box chaining
- [x] Q3e Autofix off_canvas shrinks instead of jumping/wrapping; caption-over-curve fix
- [x] Q3f A check that drawn geometry matches the stated maths (v3 audit found 9 such errors that CAS + lint + coordinators missed): `check_geometry` (check toolset, tier 2), checks stored in scene, re-run by lint_scene
