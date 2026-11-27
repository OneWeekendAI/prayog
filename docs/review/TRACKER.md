# Math review fix tracker (started 2026-11-27)

Source reviews: [math-docs-review.md](math-docs-review.md), [math-code-review.md](math-code-review.md).
Rule: one item per commit, `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` green, push to main after each.

## Quick fixes
- [x] F1 Storyboard steps accept tier-2 tools (lesson.rs:339, follow timeline_beat's rule)
- [x] F2 Expression parser depth + length cap (lemma-core expr.rs) — no stack overflow from MCP input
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
  - [ ] Q2e Rebuild 32 curriculum topics from scratch (v3) and rescore; target avg visual >= 4

## Missing features
- [ ] M6 packaging (cargo-dist binaries, .mcpb, npx lemma-mcp, gallery)
- [ ] Voice-over / TTS
- [ ] Equation morph (AST diff)
- [ ] GIF export
- [ ] Interactive player (sliders, beat navigation)

## Follow-ups found while fixing
- [x] F5b Docs-review items for docs 02, 03, 09, 13; docs-12 renumbering (catalog vs tracker share number 12)
- [x] Q1b lesson_autofix fixers for empty_frame, lone_glyph, text_over_curve (8/2/5 hits on curriculum-v2)
- [x] F5c Taylor GAPS #4 (re-test), #5 (per-beat id on lesson_storyboard), #6 (`-0` returned)
- [x] Q2b2 `\color{role}` should resolve custom palette_set roles, not only the default palette
