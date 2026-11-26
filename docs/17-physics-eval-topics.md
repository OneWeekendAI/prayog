# 17 - Physics eval topic set: school to university

Mirror of [14-eval-topics](14-eval-topics.md) for physics. Question: can an assistant make a correct, readable 25-45 s video for typical mechanics and waves topics using only the MCP tools (`make_physics_lesson` flow, `phys_*` tools, `recipe_*`, `cas`, lint, contact sheet, export)? Fields and circuits are out of scope; only Phase 1-3 tools are covered (kinematics, projectiles, forces, inclines, Newton, energy, momentum, SHM, pendulum, circular motion, waves, orbits).

**Pass** = lint clean after autofix/retime, every formula checked with `cas`, MP4 exported (to `exports/physics/eval/`), no Rust/tool code changed, and the builder's honest visual score is at least 3/5. Workarounds in the build script are allowed but counted. Gate: 100% pass on correctness; target average visual >= 3.5.

| id | level | topic | key visuals | key formula |
|---|---|---|---|---|
| s01 | school | Speed, velocity and acceleration | cart moving, velocity arrow growing, x(t) / v(t) readout | a = (v - u) / t |
| s02 | school | Free fall and the equations of motion | ball dropped, velocity arrow, distance markers each second | s = u t + a t^2 / 2 |
| s03 | school | Projectile range and the 45 degree angle | launch at several angles, paths, range markers | R = v^2 sin 2θ / g |
| s04 | school | Forces and free-body diagrams | block at rest on ground, weight and normal arrows, net force 0 | W = m g, N = W |
| s05 | school | Newton's second law | force on a block, acceleration arrow, doubling F or m | F = m a |
| s06 | school | The inclined plane | block on a slope, weight split into components | a = g sin θ - μ g cos θ |
| s07 | school | Energy conservation: KE and PE | ball or pendulum with KE/PE/total bars | E = m g h + m v^2 / 2 |
| s08 | school | Momentum and an elastic collision | two carts, velocities before/after, momentum bars | m1 v1 + m2 v2 = const |
| h01 | higher | Projectile from a height | cliff launch, x/y components, impact speed | v = sqrt(v0^2 + 2 g h) |
| h02 | higher | Perfectly inelastic collision and lost energy | carts stick, KE bars drop, momentum bar constant | v = (m1 v1 + m2 v2) / (m1 + m2) |
| h03 | higher | Coefficient of restitution | ball or carts bouncing apart at e = 0.5 | e = (v2' - v1') / (v1 - v2) |
| h04 | higher | Friction and the work-energy theorem | block sliding to rest on a rough floor, energy bars | W = F d = ΔKE |
| h05 | higher | Uniform circular motion | body on circle, tangent velocity, inward acceleration | a = v^2 / r, T = 2π r / v |
| h06 | higher | Mass on a spring (SHM) | zig-zag spring, block, x(t) graph | T = 2π sqrt(m / k) |
| h07 | higher | Wave speed: v = f λ | travelling wave, tracked particle, wavelength and amplitude marks | v = f λ |
| u01 | university | The large-angle pendulum | RK4 swing at 60 degrees vs small-angle period, energy bars | T ≈ 2π sqrt(L / g) (1 + θ0^2 / 16) |
| u02 | university | Superposition and beats | two waves and their sum, close frequencies | f_beat = abs(f1 - f2) |
| u03 | university | Standing waves on a string | nodes/antinodes marked, harmonics | λ_n = 2 L / n |
| u04 | university | Kepler's laws | ellipse, equal-area wedges, T² vs a³ | T^2 = 4π² a³ / (G M) |
| u05 | university | Orbital energy and circular orbit speed | circular vs elliptical orbit, speed at perihelion/aphelion | v = sqrt(G M / r), E = -G M / (2 a) |

Results: `projects/physics/eval/<id>/` (build script, scene.json, contact-sheet.png, notes.md; MP4s go to the gitignored `exports/physics/eval/`) and the scorecard in `projects/physics/eval/SCORECARD.md`.
