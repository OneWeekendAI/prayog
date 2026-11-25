# Tool build tracker

See [12-tool-catalog](12-tool-catalog.md). Tick a box when the phase's check passes.

- [ ] P1 Engine additions (transform/opacity exprs, group, parametric, arrows, dash, text templates, typewriter, recolor, polyline)
- [x] P2 Foundation: lemma-tools crate, registry, session + undo, toolsets, core/object/style/number tools, lint_scene
- [ ] P3 shape, text, layout, group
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
