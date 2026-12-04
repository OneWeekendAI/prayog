// Level 4 exemplar: driven damped oscillator and resonance. Built only through MCP tool calls.
import { lesson } from "../lib.mjs";

const m = 1, k = 4, F0 = 1;
const w0 = Math.sqrt(k / m);
await lesson("resonance", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Driven damped oscillator and resonance", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "Driven oscillator and resonance" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 }); // duration 0 at t = 0: on screen from the first frame
  await call("phys_world", { id: "world", x_max: 10, y_max: 2.5, rect: [60, 85, 760, 230], scale_bar: false, start: 0.3 });

  // run A: from rest, transient then steady swing at drive frequency w = 1.4
  const c = 0.4, w = 1.4;
  const curve_freqs = [0.6, 1, 1.4, 1.8, 2, 2.2, 2.6, 3];
  const GR = [100, 365, 720, 280];
  const r = await call("phys_solve", { preset: "driven_spring", id: "sol", m, k, c, f0: F0, w, x0: 0, sim_time: 20, duration: 10, curve_freqs, start: 2.6, fade_out: true, graph_rect: GR });
  const d = r.data;
  log("A end", d.end, "x_eq", d.x_eq);
  await check("omega0 = sqrt(k/m)", "sqrt(k/m)", { k, m }, d.omega0);
  await check("Q = sqrt(km)/c", "sqrt(k*m)/c", { k, m, c }, d.quality);
  await check("steady amplitude F0/sqrt((k-m w^2)^2+(c w)^2)", "F0/sqrt((k-m*w^2)^2+(c*w)^2)", { F0, k, m, c, w }, d.steady_amplitude_closed);
  await check("measured steady amplitude", "F0/sqrt((k-m*w^2)^2+(c*w)^2)", { F0, k, m, c, w }, d.steady_amplitude_measured, 0.01);
  for (const [fw, a] of d.response_curve) await check(`curve point w=${fw}`, "F0/sqrt((k-m*w^2)^2+(c*w)^2)", { F0, k, m, c, w: fw }, a, 0.01);
  await call("object_delete", { ids: ["sol_xt_dot"] }).catch(async () => call("object_delete", { id: "sol_xt_dot" }));
  const AE = d.end;
  await call("text_add", { id: "gx", text: "t (s)", space: "sol_graph", at: [18.2, 0.17], size: 22 });
  await call("text_add", { id: "gy", text: "x (m)", space: "sol_graph", at: [2, 0.55], size: 22 });
  for (const i of ["gx", "gy"]) { await call("anim_fade_in", { target: i, start: 2.6, duration: 0.6 }); await call("anim_fade_out", { target: i, start: AE - 0.45, duration: 0.45 }); }

  // equation with coloured terms, matched by arrows on the mass
  const col = ["text", "text", "warn", "text", "accent", "text", "good"];
  await call("text_equation", { id: "eq", parts: ["m x''", "+", "c x'", "+", "k x", "=", "F₀ cos ωt"], at: [1040, 140], size: 30 });
  await call("anim_fade_in", { target: "eq", start: 0.6, duration: 0.6 });
  for (let i = 0; i < 7; i++) {
    await call("anim_fade_in", { target: `eq.p${i}`, start: 0.6, duration: 0.6 });
    if (col[i] !== "text") await call("anim_recolor", { target: `eq.p${i}`, to: col[i], start: 0.6, duration: 0.1 });
  }
  const vec = (id, vx, label, color, scale, y) => call("phys_vector", { id, world: "world", at: ["sol_m_x", y], vx, vy: 0, kind: "force", label, color, scale, start: 3.4, until: AE - 0.5, fade_at_rest: false });
  await vec("fd", "cos(sol_w*sol_t)", "F drive", "good", 0.9, 2.2);
  await vec("fs", `-4*(sol_m_x-${d.x_eq})`, "-k x", "accent", 0.5, 1.7);
  await vec("fc", "-0.4*sol_m_vx", "-c v", "warn", 1.5, 1.2);
  await caption("c1", "A hand pushes with F₀ cos ωt; spring and damper push back.", 0.8, 5);
  await caption("c2", "From rest: a transient first, then a steady swing at the drive frequency.", 5.4, AE - 0.4);

  // run B: driven exactly at w0 with light damping (keeps moving while the response curve is drawn)
  const cB = 0.1, fB = 0.25, T0 = AE + 0.2, DB = 26.6;
  const rb = await call("phys_solve", { preset: "driven_spring", id: "res", m, k, c: cB, f0: fB, w: w0, x0: 0, sim_time: 40, duration: DB, curve_freqs: [w0], start: T0, graph_rect: GR });
  const db = rb.data;
  log("B end", db.end);
  await check("resonant steady amplitude F0/(c w0)", "F0/(c*w0)", { F0: fB, c: cB, w0 }, db.steady_amplitude_closed);
  await call("object_delete", { ids: ["res_xt_dot"] }).catch(async () => call("object_delete", { id: "res_xt_dot" }));
  await call("text_add", { id: "gx2", text: "t (s)", space: "res_graph", at: [36.5, 0.28], size: 22 });
  await call("text_add", { id: "gy2", text: "x (m)", space: "res_graph", at: [3.5, 1.3], size: 22 });
  for (const i of ["gx2", "gy2"]) await call("anim_fade_in", { target: i, start: T0, duration: 0.6 });

  // right column: amplitude against drive frequency (axes visible from the start, curve built by a sweep)
  const S0 = AE + 0.8, SW = 10;
  await call("var_add", { name: "ws", value: 0.05 });
  await call("var_add", { name: "cc", value: c });
  await call("layout_axes", { id: "ra", x_range: [0, 4, 1], y_range: [0, 44, 10], rect: [865, 215, 375, 300], show: true, tick_format: "decimal" });
  await call("anim_fade_in", { target: "ra", start: 1.2, duration: 0.6 });
  await call("text_add", { id: "rax", text: "ω (rad/s)", space: "ra", at: [3.2, 5], size: 20 });
  await call("text_add", { id: "ray", text: "amplitude / static (x)", space: "ra", at: [0.1, 42], size: 20, align: "left" });
  for (const i of ["rax", "ray"]) await call("anim_fade_in", { target: i, start: 1.2, duration: 0.6 });
  await call("graph_function", { id: "amp", on: "ra", expr: "4/sqrt((4-x^2)^2+(cc*x)^2)", style: { color: "accent" }, reveal: false });
  await call("anim_fade_in", { target: "amp", start: 1.8, duration: 0.8 });
  await call("graph_trace", { graph: "amp", x_to: "ws", id: "ampt" });
  await call("graph_point_on", { graph: "amp", x: "ws", id: "ampd", style: { color: "warn" } });
  await call("graph_vline", { on: "ra", x: w0, id: "w0line", style: { color: "muted" } });
  await call("anim_fade_in", { target: "w0line", start: 1.8, duration: 0.5 });
  for (const i of ["ampt", "ampd"]) await call("anim_fade_in", { target: i, start: S0, duration: 0.3 });
  await call("anim_tween_var", { var: "ws", from: 0.05, to: 3.95, start: S0, duration: SW, ease: "linear" });
  await call("text_value", { id: "ro1", template: "ω = {ws:.2f} rad/s\nA = {1/sqrt((4-ws^2)^2+(cc*ws)^2):.2f} m", at: [1050, 610], size: 30, align: "center", reveal: false });
  await call("anim_fade_in", { target: "ro1", start: S0, duration: 0.4 });
  await caption("c3", "Sweeping ω, the response peaks at the natural frequency ω₀ = √(k/m) = 2 rad/s.", S0, S0 + SW);

  // lower the damping three times in clean steps; crossfaded Q readouts
  const D = S0 + SW + 0.8, cs = [c, 0.2, 0.1, 0.05];
  await call("anim_fade_out", { target: "ro1", start: D - 0.5, duration: 0.4 });
  for (let j = 0; j < 4; j++) {
    const Q = Math.sqrt(k * m) / cs[j];
    await check(`Q = sqrt(km)/c at c=${cs[j]}`, "sqrt(k*m)/c", { k, m, c: cs[j] }, Q);
    await check(`peak height = Q at w0, c=${cs[j]}`, "k/sqrt((k-m*w^2)^2+(c*w)^2)", { k, m, c: cs[j], w: w0 }, Q);
    const on = j ? D + (j - 1) * 3.2 + 0.7 : D - 0.1;
    await call("text_value", { id: `q${j}`, template: `c = ${cs[j]} kg/s\nQ = {${Q}:.0f}`, at: [1050, 610], size: 32, align: "center", reveal: false });
    await call("anim_fade_in", { target: `q${j}`, start: on, duration: 0.4 });
    if (j < 3) await call("anim_fade_out", { target: `q${j}`, start: D + j * 3.2 - 0.1, duration: 0.4 });
    if (j) await call("anim_tween_var", { var: "cc", from: cs[j - 1], to: cs[j], start: D + (j - 1) * 3.2, duration: 0.7, ease: "smooth" });
  }
  const dEnd = D + 2 * 3.2 + 3.2;
  await caption("c4", "Less damping: a taller, narrower peak. Its sharpness is the quality factor Q = √(km)/c.", D, dEnd - 0.2);
  await caption("c5", "Bridges swaying in step, a glass shattered by a note: drive at ω₀ and swings grow huge.", dEnd, db.end - 0.2);
});
