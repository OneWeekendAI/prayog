// Eval h04: friction and the work-energy theorem. Block slides to rest on a rough floor. MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 2, v0 = 6, mu = 0.15, g = 9.81, TS = 5.5;
await lesson("eval/h04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Friction and the work-energy theorem", length: "35", audience: "higher" }));
  const a = mu * g, d = v0 * v0 / (2 * a), tst = v0 / a;
  await call("scene_new", { title: "Friction and the work-energy theorem", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Friction: work = change in kinetic energy", reveal: true });
  await call("phys_world", { x_max: 24, y_max: 3, g, rect: [60, 105, 1160, 180], scale_bar: false, start: 0 });
  const k = (await call("phys_kinematics", { id: "kin", u: v0, a: -a, time: tst, x0: 5.5, time_scale: TS, graphs: true, graph_rect: [60, 372, 700, 240], size: 2.4, start: 0 })).data;
  log(JSON.stringify(k).slice(0, 600));
  await call("phys_energy_bars", { id: "eb", ke: `0.5*${m}*(${k.v_expr})^2`, pe: "0", extra: [{ label: "Heat", value: `${mu * m * g}*(${k.x_expr} - 5.5)`, color: "#ffb74d" }], e_max: 40, rect: [800, 372, 420, 230], start: 0 });
  await call("text_value", { id: "ro", template: "t = {kin_t:.1f} s     v = {" + v0 + "-" + a + "*kin_t:.2f} m/s     slid = {" + v0 + "*kin_t-0.5*" + a + "*kin_t^2:.2f} m", at: [640, 84], size: 22, align: "center", reveal: false });
  await call("anim_fade_in", { target: "ro", start: 0.9, duration: 0.4 });;
  const end = k.end;
  log(`a ${a}, d ${d}, tstop ${tst}, end ${end}`);
  const ke0 = 0.5 * m * v0 * v0, W = mu * m * g * d;
  await check("a = mu g", "mu*g", { mu, g }, a);
  await check("d = v0^2/(2 mu g)", "v^2/(2*mu*g)", { v: v0, mu, g }, d);
  await check("W = F d", "mu*m*g*s", { mu, m, g, s: d }, W);
  await check("W = KE0 (work-energy)", "0.5*m*v^2", { m, v: v0 }, W);
  const ms = k.motion_starts, L = end - ms;
  await caption("c1", `A ${m} kg block slides at ${v0} m/s on a rough floor (μ = ${mu}).`, 0.3, ms + L * 0.2);
  await caption("c2", `Friction f = μmg = ${(mu * m * g).toFixed(2)} N opposes the motion all the way.`, ms + L * 0.24, ms + L * 0.55);
  await caption("c3", `Stopping distance d = v²/(2μg) = ${d.toFixed(1)} m; work W = f d = ${W.toFixed(1)} J.`, ms + L * 0.6, end - 3.0);
  await caption("c4", `W = f d = ΔKE: all ${ke0} J becomes heat.`, end - 2.7, end - 0.1);
});
