# Prayog code review (read-only, 2026-11-27)

Scope: crates/* (physics*.rs excluded), web/, scripts/. These are spot-checks, not a full read. Format: **[priority/effort] file:line**, then the issue and the fix.

## Top items
1. [high/S] crates/prayog-core/src/expr.rs:623-673: the recursive-descent parser (`expr`/`term`/`unary`/`atom`) has no depth limit. The typeset parser has one (prayog-typeset/src/parser.rs:31 `MAX_DEPTH=64`). Deeply nested input such as `((((...x...))))` sent through MCP (cas, graph expr) can overflow the stack and kill the stdio server. `eval`/`derivative`/`simplify` (expr.rs:312/353/390) also recurse over the tree. Fix: add a depth counter like typeset's, plus an input length cap.
2. [high/M] No CI. There is no .github/ directory, so the 477 tests, clippy, the wasm build and Playwright e2e only run when someone runs them locally. Fix: a GH Actions workflow with `cargo test --workspace`, `cargo clippy -D warnings`, `scripts/build-wasm.sh`, `cd web && npm ci && npm test && npm run build`. Playwright can go in a separate job.
3. [med/S] crates/prayog-core/src/motion.rs:361-364: `segs[last]` / `s.last().unwrap()` in `push_arrowed` panics if the last segment is empty. The guard at :323 only checks `segs.is_empty()`. A `total` of NaN (:328) also gets past the `<= 0.0` check. Release builds use `panic = "abort"` (Cargo.toml), so a panic kills the MCP process. Fix: `segs.retain(|s| s.len() >= 2)` up front and `if !(total > 0.0) return`.
4. [med/S] Scene `duration` has no upper bound (prayog-core/src/ir.rs:429 only rejects NaN and <0). Viewport aspect is unbounded too (ir.rs:432). In export (prayog-mcp/src/export.rs:174), frames = duration*fps, so a 1e6 s scene means 30M frames. The raster height (prayog-raster/src/lib.rs:139) is width*aspect, so a 1:50 viewport allocates hundreds of MB. Fix: cap duration (e.g. 600 s) and aspect (e.g. 1:8..8:1) in `validate`, and clamp the height in `render`.
5. [med/M] Perf: motion.rs:745/783 resample every function graph (`SAMPLES=200`, `PARAM_SAMPLES=400`) on every frame, even when the expression uses no trackers. Fix: cache sampled points in `Compiled` for tracker-independent exprs and only re-apply the reveal/clip per frame. This matters for export (export.rs:225) and lint sweeps (lint_layout.rs:97 `runs` builds a full frame every 0.5 s of the timeline).
6. [med/S] Perf/web: web/src/editor/Editor.tsx:62 sends the display list through `JSON.parse(engine.frame_json(t))` on every paint. Editor.tsx:103 runs `JSON.stringify(scene, null, 2)` on every scene change even while the Advanced tab is closed. Fix: guard the stringify with `advanced()`. Later, return a typed/flat buffer from wasm instead of JSON.
7. [med/M] Giant functions/files: motion.rs (1552 lines) holds `Compiled::gen` at motion.rs:673, a 354-line match over every object kind. lesson.rs (1199 lines; `build_storyboard` at :366 is ~250 lines). typeset parser.rs:379 `parse_command` is 192 lines. Fix: split `gen` into one module per object kind (`draw/graph.rs`, `draw/arrow.rs`, ...), and split lesson.rs into storyboard/review/plan files.
8. [med/S] Inconsistent error text for one condition: "no object `{id}`", "no object `{id}` (see object_find)", "no object with id `{id}`", "unknown object id", "unknown id `{id}`". That's about 15 variants over 27 `find_object(..).ok_or(..)` sites in prayog-tools/src/tools. Fix: one `scene::require_object(scene, id) -> Result<&Value>` helper with one message that names object_find.

## 1. Architecture smells
- Largest non-physics sources (lines): prayog-core/motion.rs 1552, prayog-tools/tools/lesson.rs 1199, prayog-typeset/parser.rs 980, prayog-core/expr.rs 915, tools/anim.rs 851, prayog-typeset/layout.rs 825, prayog-core/ir.rs 755, tools/shape.rs 735, tools/geo.rs 723, tools/recipes_b.rs 703, tools/recipes_a.rs 634, tools/diagram.rs 574, tools/graph_plus.rs 519.
- [low/M] Module naming: tool modules are split by growth phase, not by domain: `anim`/`anim_plus`, `shape`/`shape_plus`, `text`/`text_plus`, `layout`/`layout_plus`, `timeline`/`timeline_plus`, `graph`/`graph_plus`/`graph_field`, `math`/`math_plus`, `recipes`/`recipes_a`/`recipes_b`, `legacy`. Fix: merge each pair into a folder module (`tools/anim/{mod,easing,...}.rs`), named by what the code does.
- [low/S] Duplicated helpers: `fn viewport` at tools/build.rs:117, tools/lesson.rs:122 and tools/layout_plus.rs:98 (a Rect variant). Number formatting: `fn num(f64)->String` at tools/recipes.rs:115 and tools/lint_undefined.rs:75. There are 6 `finish*` outcome builders with different signatures (anim.rs:128, geo.rs:175, layout_plus.rs:139, recipes.rs:313, shape.rs:293, build.rs:291). Fix: move them into `scene.rs`/`outcome.rs`.
- [low/S] lint_scene in tools/math_plus.rs:127 sits in the math module, not lint.rs.
- [low/S] The schema prose crates/prayog-mcp/src/schema.txt (41 lines, hand-written) is served by main.rs:30 and resources.rs:10, separately from the real IR in ir.rs/ui_schema.rs. It can drift. Fix: generate it from `schemars` on `Scene`, or add a test that every object/action kind appears in it.
- [low/S] tools/legacy.rs: the "eight original host tools" keep their own `scene_json`/`scene_name` arg pattern, while every other tool uses the session scene. Not dead code, but it is a second way to call tools. Consider deprecating `scene_json`.
- I did not run a dead-code check beyond clippy (which passes). `cargo +nightly udeps` and `cargo machete` were not run.

## 2. Correctness risks
- Item 1 (expr recursion), item 3 (arrow panic), item 4 (unbounded duration/aspect).
- Non-test unwrap/expect sites are few: field.rs:147, motion.rs:364, diagram.rs:195/256/280/351, session.rs:55/59/68/72, expr.rs:676. Bundled-font expects (raster/lib.rs:15, typeset/font.rs:134-137) are fine. The session.rs expects rely on the scene staying a JSON object; that holds only if every `replace`/`edit` path validates first. Confirm that `Session::replace` (session.rs:187) rejects non-object JSON.
- [low/S] diagram.rs:256/280 `parent.unwrap()` assumes the BFS order puts the root first. Fine for trees built inside diagram.rs, but worth a debug_assert.
- [low/S] prayog-mcp/src/main.rs:144/191: render width defaults are unclamped there, but prayog-raster clamps to 16..4096 (raster lib.rs:137), so it's OK. The contact sheet clamps itself (main.rs:229-231).
- Good: export validates fps to 24/30/60 (export.rs:168) and width to 160..3840 (export.rs:59). The sampler drops non-finite values (motion.rs:161). ir.rs validates NaN start/duration (ir.rs:725).
- [low/S] ui_schema.rs:374-397 and resources.rs:104/125 `panic!` are in test-only code (after `#[cfg(test)]`). OK.

## 3. Test gaps
- Tests reach tools only through the registry (crates/prayog-tools/tests/p3..p20.rs, tools.rs). The per-phase file names (p3.rs ... p20.rs) don't say which module they cover. Fix: rename by domain, or add a test that lists every registered tool and asserts each name appears in at least one test (a coverage gate).
- [med/S] lint_layout (`small_content`/`off_centre`, tools/lint_layout.rs) is referenced only in tests/p14.rs. The thresholds at :6-15 have no boundary tests.
- [med/S] Assertions that only check is_ok()/no error, not the output: prayog-typeset/tests/constructs.rs:205, 207, 277, 353; prayog-core/src/expr.rs:809 (an OR of three is_ok); prayog-tools/tests/tools.rs:297, 474. Fix: assert on the layout box/size or the resulting scene fields.
- [med/S] There's no test for the hostile inputs in items 1, 3 and 4 (deep nesting, empty arrow segment, huge duration).
- web: vitest unit tests (web/src/math.test.ts, wrap.test.ts) plus 8 Playwright specs (web/e2e/). None of them run in CI (item 2).

## 4. Performance
- Item 5: graph resampling on every frame.
- Item 6: the JSON boundary per paint, and the JSON stringify per edit.
- [low/S] tools/geometry.rs:112-121 `full_display` re-validates (`check_scene`, a full serde round trip), clones the scene, and compiles it on every layout/measure call (11 call sites). Fix: cache `Compiled` per session revision (`Session::revision()` exists at session.rs:138).
- [low/S] tools/lesson.rs:198/663/742/866/929 and object.rs:310/339 each build `Compiled::new` on a cloned scene. Use the same per-revision cache.
- [low/S] motion.rs:314 `frame()` clones the scene and recompiles on every call. The doc comment warns about this; make sure no loop calls it (currently only tests and raster use it).
- Export already parallelises frames with rayon in batches (export.rs:224-225). Good.

## 5. Dev experience
- [high/M] No CI (item 2).
- [med/S] No lint config: no `[workspace.lints]` in Cargo.toml, no clippy.toml/rustfmt.toml, and no ESLint/Prettier in web/. Fix: add `[workspace.lints.clippy]` (e.g. `unwrap_used = "warn"` for non-test code) and a rustfmt.toml. In web, `tsc` in the `build` script is the only static check.
- [low/S] README "Run" (README.md) covers the wasm build and the dev server. It doesn't explain how to register prayog-mcp with Claude Code (binary path, `cargo build -p prayog-mcp --release`), how to run the tests (`cargo test --workspace`, `npm test`, `npx playwright test`), or what scripts/*.mjs (smoke, tools-compose-p3..p6) do. Fix: add a "Develop" section.
- [low/S] scripts/build-wasm.sh silently runs `rustup target add` and falls back to wasm-bindgen with no version pin. A mismatch between the wasm-bindgen CLI and the crate version is a common failure. Fix: check the versions and print a clear error.
- [low/S] README says "151 tools". The hard-coded count will drift. Generate it, or drop the number.
- exports/ (267 MB) is gitignored. OK, but it's worth a cleanup script.

## 6. Web/editor UX (against the user's prefs: UI controls not raw JSON, one shared kit, schema-generated forms)
- Shared kit: met. web/src/ui/ (Button, Dialog, fields.tsx 470 lines, layout.tsx, icons, tokens.css, ui.css, index.ts) is used by editor/, export/ and live/.
- Schema-generated forms: mostly met. editor/Inspector.tsx:453-468 builds fields from the WASM `ui_schema_json` (prayog-core/src/ui_schema.rs). Some field wiring is still hand-written in Inspector.tsx (489 lines). The palette/colour map uses UI controls (Inspector.tsx:270).
- [med/S] Raw JSON is still exposed: the "Advanced" tab in editor/Editor.tsx:104-120 and :236-241 is a scene JSON textarea that re-parses on every keystroke. It's behind a toggle and errors show in role=alert, but it's still a raw-JSON path for users. Fix: keep it, but label it as a developer tool, hide it behind a setting, and make sure every IR field has a Inspector control so users never need it. A test that walks ui_schema against the IR would prove that.
- [low/S] No loading/progress state in editor/*.tsx for the wasm init or a long engine rebuild (Editor.tsx:88 `new Engine(json)` on every scene change). Add a spinner or skeleton until the engine exists.
- [low/S] Undo/redo exists (Editor.tsx:147, 206; store.ts). Autosave goes to localStorage (Editor.tsx:98) and fails silently if storage is full. Show a non-blocking warning.
