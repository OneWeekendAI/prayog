# Changelog

## Unreleased

- Physics: new `phys_relative` tool for relative motion in two frames, animated side by side: a boat crossing a river (banks' frame and water's frame; resultant velocity, crossing time, drift, zero-drift heading) and rain on a walker (ground frame and walker frame; apparent angle, tan(theta) = v_walker / v_rain). 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_pulley` tool for a massless frictionless pulley, animated: `atwood` (two hanging masses, a = (m1 - m2) g / (m1 + m2), T = 2 m1 m2 g / (m1 + m2)) and `table` (m1 on a table, optional friction `mu`, pulled by hanging m2). Rope, labelled masses and live-moving blocks with `a` and `T` readouts. 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_vcircle` tool for vertical circular motion of a mass on a string (`v_bottom` or `v_top`): v^2 = v_b^2 - 2 g R (1 - cos theta), T = m v^2 / R + m g cos theta. Complete loop (v_b >= sqrt(5 g R), RK4 angle table), string going slack at T = 0 followed by a drawn projectile, or a pendulum swing; T and mg vectors, live v and T, and readouts for T_bottom, T_top, v_top, the minimum speeds and the slack angle. 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_work` tool for work, energy and power. `force_path` pushes a block along x by a force F(x) (a constant `F`, a spring `k`, or a `force` expression of x; optional friction `mu` and pull `angle`) and draws the F-x graph with the area under the curve filled live as W = integral of F dx, a moving marker and live W, KE = W_net, v = sqrt(2 KE / m), P = F v and average P; `power` shows a constant force from rest (P = F^2 t / m, P_avg = P / 2) or constant power (v = sqrt(2 P t / m)) on a P-t graph. 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_cm` tool for the centre of mass of 2 to 6 point masses and its motion: a distinct CM marker with its own path, velocity arrow and live M, x_cm = sum m x / M, y_cm, v_cm = sum m v / M and P = M v_cm readouts. With no external force v_cm is constant; with `g_on` the CM follows a parabola; optional `explode_at` splits one body into two fragments with momentum conserved and the CM path unchanged. 2.5D by default, `style: "flat"` opts out. The registry now holds 252 tools.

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
