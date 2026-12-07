# Changelog

## 0.3.0

Released 2026-12-06.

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
- 2.5D look is now the default across physics and maths: every `phys_*` tool and physics recipe, and the maths plot, geometry (`geo_*`), diagram, counting, trace, tiles, primitive (`grid_of_squares`, `balance_scale`, `function_box`) and recipe tools. A raised panel sits under the plot or drawing, with soft shadows, lit dots and gradient fills; coordinates stay exact and no label is hidden. `style: "flat"` on any call opts out (maths recipes gained a `style` argument for this).
- Pilot fixes (Ohm sign, spring coil, ball size, shadows on the floor line) and leftover label fixes (wave A label, rotation contact label, sky seasons, spacetime panel text, lens F/2F labels, inequality objective label, field readout), and the algebra tiles panel now fits its drawing.
- Shared plate helper (`plot_look`): one panel per axes, kept in step with the axes' reveal, placed below the first object that uses the axes. `SHOWCASE_ONLY=name,name` limits the showcase renderer (`SHOWCASE=1 cargo test -p prayog-tools --test showcase -- --ignored`) to chosen scenes.
- Visual fixes found in the final render review: lens hero (title no longer on the y tick, x tick labels off the rays, image arrow shown at the end frame, mirror "real image" label clear), `vector_field` (label clear of the trajectory, stroke kept inside the panel), `phys_bfield` hero (drawn radius now equals the r = m v/(qB) readout), `algebra_tiles` (tiles start inside the panel), quantum hydrogen and rays shadow labels. New diverging-lens showcase scene.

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
