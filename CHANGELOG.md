# Changelog

## Unreleased

Merged in PR #2 (not yet released; versions unchanged at 0.2.1).

- Physics: a general fixed-step RK4 solver (`phys_solve`) and 34 `phys_*` tools covering mechanics, waves, thermal, optics, electricity and magnetism, relativity and quantum scenes, plus 12 physics recipes; physics lint checks (units, Snell, junction current); a polish round on the original physics tools.
- 2.5D look system (shadow, extrusion, gradient, presets `flat`, `soft`, `raised`, `extruded`, `glass`), piloted on `phys_projectile`, `phys_shm` and `phys_circuit`; `style: "flat"` keeps the old look.
- Maths charts and statistics: `chart`, `scatter_fit`, `distribution`.
- Maths linear algebra: `matrix_grid`, `matrix_row_op`, determinant-as-area on `grid_transform`.
- Maths fields and ODEs: `vector_field`, `phase_portrait`, `sequence`.
- Maths algebra and functions: `inequality_region`, `conic`, `function_map`, `algebra_tiles`.
- Maths complex, sets and discrete: `argand`, `venn`, `network`, `number_theory`, `combinatorics`, `algo_trace`.
- Maths 3D: `world3d`, `solid3d`, `surface3d`, `revolve3d`, `vector3d`, `net3d`, `double_integral3d`.
- A fix round on the maths tools (3D sorting and orbit, colour bar, washer mode, raw-data histograms, error bars).
- The registry now holds 247 tools; tests 1149 passed, clippy clean.

## 0.2.1

- MCP server now identifies itself as `prayog` (was `rmcp`).
- npm launcher published as `@prayog/mcp`.
- All seven crates published to crates.io.
- README, CONTRIBUTING, RELEASING and package metadata rewritten for the launch (registry metadata updates at the next release).

## 0.2.0

- Renamed the project from Lemma to Prayog: crates (`prayog-*`), MCP server, npm package (`prayog-mcp`), `.mcpb` manifest, web title, workflows and docs.
- npm launcher is now published as `@prayog/mcp` (the `prayog-mcp` binary name is unchanged).
- Scene schema identifier is now `prayog.scene.v*`; environment variables use the `PRAYOG_` prefix.
- Repository moved to `OneWeekendAI/prayog`.
- All crates and packages share version 0.2.0.
- README now describes Prayog as a JSON-scene explainer-video engine for maths, with physics and chemistry planned.
- Generated `contact-sheet.png` files under `projects/` are no longer tracked.
