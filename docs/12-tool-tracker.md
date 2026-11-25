# Tool build tracker

See [12-tool-catalog](12-tool-catalog.md). Tick a box when the phase's check passes.

- [x] P1 Engine additions (transform/opacity exprs, group, parametric, arrows, dash, text templates, typewriter, recolor, polyline)
- [x] P2 Foundation: lemma-tools crate, registry, session + undo, toolsets, core/object/style/number tools, lint_scene
- [x] P3 shape, text, layout, group (43 tools)
- [ ] P4 anim, timeline, graph, math
- [ ] P5 geometry, recipes
- [ ] P6 lesson, output (native MP4)

## Notes / handovers

### P2 (done)
- New crate `crates/lemma-tools` (pure Rust, also checks for wasm32): `session` (scene as `serde_json::Value` with preserve_order, undo/redo of 200 steps, readable ids), `registry` (`tool!` macro: name, toolset, tier, description, schemars schema, example, fn), `types` (Coord/Point, Space, Color + palette, Time, Anchor, StyleArgs, CommonArgs), `geometry` (boxes from the core display list), `io` (`SceneIo` trait; `NullIo`, `MemIo`; the MCP host supplies the filesystem one), `tools/{core,legacy,lint,object,style,number}`.
- 33 tools: core 21 (12 new tier-0 + `lint_scene` + the 8 old host tools), object 6, style 3, number 3. Host tools (render, cas, schema, save/list) are declared in the registry but run by `lemma-mcp`.
- `lemma-mcp` has no per-tool code: it lists the registry, filtered by enabled toolsets, and sends `notifications/tools/list_changed` when `toolsets_enable/disable` changes the set. `--all` lists everything. The old tools use the session scene when `scene_json`/`scene_name` is absent.
- Every edit goes through `Session::edit`: the result must parse and must not add validation errors, else nothing changes. Edits are undo steps labelled by tool.
- Outcome has an extra optional `data` field for read-only tools (summary outline, lint report, inspect, find, var_list).
- Palette is session state (not in the scene file); colour roles resolve to hex when written. Fields the engine does not yet round-trip (`opacity`, `dash` until P1 lands) are written but flagged in `warnings`.
- Text boxes in lint are estimated (0.55 x size per char); display list gives baseline and size only.
- Tools that create objects arrive in P3; until then the session gets objects via `scene_open`.
- Checks: `cargo test --workspace && cargo check -p lemma-tools --target wasm32-unknown-unknown && cargo build --release -p lemma-mcp && node scripts/mcp-smoke.mjs`.

### P3 (done)
- 43 tools, all in the existing toolsets: shape 18 tier-1 + 3 tier-2 (`shape_triangle`, `shape_brace`, `shape_dot_grid`), text 5 + 3 (`text_equation`, `text_table`, `text_list`), layout 3 + 6 (place, align, distribute, row, column, fit), group 2 + 3. `group_create`/`group_ungroup` are tier 1 (they edit group objects); `group_array`, `group_reflect`, `group_rotate_copy` are tier 2. Tier-2 tools live in `shape_plus`, `text_plus`, `layout_plus` and `group`.
- No engine change. Canvas space (y down, scene units) = a hidden axes object with id `canvas` (made on first use; frame y is up, so canvas y is stored negated). Circles, ellipses, arcs and sectors are `parametric`; a fill adds a fill-only polygon part inside a group. Arrows/vectors use `arrow`, braces use `polyline`.
- Every creating tool takes `id, label, style, group, reveal`. `reveal:true` appends a `create` at the end of the timeline (0.6 s text, 0.8 s shapes). Multi-part results (triangle, sector, grid, equation ...) are ONE group, so one reveal covers them.
- Tier rule is enforced: `registry::call_nested(session, caller, name, args)` rejects same/higher tier, skips the toolset switch and records `session.trace`; `Session::batch` makes a composite one undo step and rolls back on failure. Test helper `assert_composed` (tests/p3.rs) checks every created id came from a nested tier-1 call; a source test bans direct IR writes in the tier-2 modules.
- Layout tools measure hidden objects (`geometry::object_boxes`: all objects revealed at t=0) and move by `transform.translate` through `object_set`; text boxes are estimated (see P2 notes).
- Side changes: `StyleArgs` now writes `opacity` as an expression string and `dash` as `[on, off]` (`dashed`, `dotted`, `[on, off]`, `false` removes) so `style_set` matches the P1 engine; object ids may contain an inner dot (`eq1.p0`); `object_duplicate` copies groups deeply (needed by `group_array`); `lint_scene` counts children of a revealed group (and groups with a revealed child) as revealed.
- Known limits: `group_reflect` rewrites coordinates (the engine has no negative scale), so it works on points, segments, polygons, polylines, curves, right angles, text and groups of them, and only on objects without a transform; sloped mirrors assume an isotropic space. `text_label` is placed once and does not follow later moves. Text widths in `text_equation` use a per-character estimate.
- Compose: `node scripts/tools-compose-p3.mjs` (server with `--all`) rebuilds the Pythagoras figure from tools, requires lint clean, writes `docs/img/tools-p3-compose.png` (+ `-frame.png`).
- Checks: `cargo test --workspace && cargo check -p lemma-tools --target wasm32-unknown-unknown && cargo build --release -p lemma-mcp && node scripts/mcp-smoke.mjs && node scripts/tools-compose-p3.mjs`.
