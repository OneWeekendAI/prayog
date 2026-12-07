# Changelog

## Unreleased

- `phys_orbit` gravitation: new `mode` argument. `kepler` (default, unchanged) now allows e up to 0.97 with finer RK4 steps for e > 0.9 (period within 1e-3 of 2 pi sqrt(a^3/GM), small energy drift) and reports L conservation (v_p r_p = v_a r_a) and labelled perihelion/aphelion points. `escape` launches a body tangentially from r0 at `f` * v_esc (or speed `v`): bound ellipse, parabola or hyperbola with readouts v_circ, v_esc, v_esc/v_circ = sqrt 2, E = v^2/2 - GM/r0, orbit type and v_inf = sqrt(v^2 - v_esc^2), optional `ghosts` orbits for comparison. `two_body` (`m1`, `m2`, `a`, `e`) draws both orbits about the fixed centre of mass with the separation line, a1, a2 (M1 a1 = M2 a2), the common T = 2 pi sqrt(a^3/(G(M1+M2))) and zero total momentum. Showcase scenes `orbit-escape`, `orbit-twobody`, `orbit-eccentric`.
- `phys_rotation` rolling: friction readout (static f = m g sin(theta) k/(1+k) as a labelled arrow at the contact point, mu_min = k/(1+k) tan(theta)), a `mu` option (below mu_min the body slips: a = g (sin - mu cos), alpha = mu m g cos R / I, kinetic friction, contact point slides) and a `shapes` race of 2 to 4 bodies side by side with each a and finish time t = sqrt(2 s / a). Showcase scenes `rolling` and `rolling-slip`.
- Physics: new `phys_relative` tool for relative motion in two frames, animated side by side: a boat crossing a river (banks' frame and water's frame; resultant velocity, crossing time, drift, zero-drift heading) and rain on a walker (ground frame and walker frame; apparent angle, tan(theta) = v_walker / v_rain). 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_pulley` tool for a massless frictionless pulley, animated: `atwood` (two hanging masses, a = (m1 - m2) g / (m1 + m2), T = 2 m1 m2 g / (m1 + m2)) and `table` (m1 on a table, optional friction `mu`, pulled by hanging m2). Rope, labelled masses and live-moving blocks with `a` and `T` readouts. 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_vcircle` tool for vertical circular motion of a mass on a string (`v_bottom` or `v_top`): v^2 = v_b^2 - 2 g R (1 - cos theta), T = m v^2 / R + m g cos theta. Complete loop (v_b >= sqrt(5 g R), RK4 angle table), string going slack at T = 0 followed by a drawn projectile, or a pendulum swing; T and mg vectors, live v and T, and readouts for T_bottom, T_top, v_top, the minimum speeds and the slack angle. 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_work` tool for work, energy and power. `force_path` pushes a block along x by a force F(x) (a constant `F`, a spring `k`, or a `force` expression of x; optional friction `mu` and pull `angle`) and draws the F-x graph with the area under the curve filled live as W = integral of F dx, a moving marker and live W, KE = W_net, v = sqrt(2 KE / m), P = F v and average P; `power` shows a constant force from rest (P = F^2 t / m, P_avg = P / 2) or constant power (v = sqrt(2 P t / m)) on a P-t graph. 2.5D by default, `style: "flat"` opts out.
- Physics: new `phys_cm` tool for the centre of mass of 2 to 6 point masses and its motion: a distinct CM marker with its own path, velocity arrow and live M, x_cm = sum m x / M, y_cm, v_cm = sum m v / M and P = M v_cm readouts. With no external force v_cm is constant; with `g_on` the CM follows a parabola; optional `explode_at` splits one body into two fragments with momentum conserved and the CM path unchanged. 2.5D by default, `style: "flat"` opts out. The registry now holds 252 tools.
- Physics: new `phys_collision2d` tool for an oblique collision of two frictionless discs with coefficient of restitution `e`, animated in slow motion: contact geometry from an impact parameter `b` or start positions, line of impact and tangent drawn dashed, velocity arrows labelled at their tips, momentum vectors before and after with the unchanged total P, and readouts for v1', v2', the deflection angles, KE before and after and KE lost = (1 - e^2) mu v_rel,n^2 / 2 (tangential components unchanged, normal ones by the 1D rule). 2.5D by default, `style: "flat"` opts out. The registry now holds 253 tools.
- Physics: new `phys_angmom` tool with two modes. `skater`: a person on a frictionless stool pulls two masses in from `r1` to `r2` (I = I0 + 2 m r^2, L = I w conserved, w2 = I1 w1 / I2, KE = L^2/(2I) rising by the work of the puller), an animated top view whose turning angle is the exact integral of L / I(r(t)), with live readouts of I, w, L and KE. `inertia`: rod, disc, ring, sphere or rectangle about the centre and a parallel axis at `d` (I = Icm + M d^2, e.g. a rod about its end M L^2/3), an axis marker sliding out on the body, bars of I per axis and, for flat plates, Iz = Ix + Iy. Showcase scenes `angmom` and `angmom-inertia`.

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
