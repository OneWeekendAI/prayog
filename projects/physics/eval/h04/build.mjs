// Eval h04: friction and the work-energy theorem. Block slides to rest on a rough floor. MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 2, v0 = 6, mu = 0.15, g = 9.81;
await lesson("eval/h04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Friction and the work-energy theorem", length: "35", audience: "higher" }));
  const a = mu * g, d = v0 * v0 / (2 * a), tst = v0 / a;
  await call("scene_new", { title: "Friction and the work-energy theorem", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Friction: work = change in kinetic energy", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_max: 23, y_max: 3, y_axis: false, g, rect: [60, 100, 1160, 300], scale_bar: false, start: 0 });
  const k = (await call("phys_kinematics", { id: "kin", u: v0, a: -a, time: tst, x0: 5, duration: 9.8, fade_out: false, graphs: false, size: 2.8, start: 0 })).data;
  log(JSON.stringify(k).slice(0, 600));
  await call("phys_energy_bars", { id: "eb", ke: `0.5*${m}*(${k.v_expr})^2`, pe: "0", extra: [{ label: "Heat", value: `${mu * m * g}*(${k.x_expr} - 5)`, color: "#ffb74d" }], e_max: 40, rect: [300, 475, 680, 140], start: 0 });
  await call("text_value", { id: "ro", template: "t = {kin_t:.1f} s     v = {" + v0 + "-" + a + "*kin_t:.2f} m/s     slid = {" + v0 + "*kin_t-0.5*" + a + "*kin_t^2:.2f} m", at: [640, 120], size: 30, align: "center", reveal: false });
  await call("anim_fade_in", { target: "ro", start: 0, duration: 0 });
  for (const q of ["world", "world_ground", "world_xlab", "kin", "kin_v", "kin_a", "eb", "eb_ke", "eb_ke_lbl", "eb_pe", "eb_pe_lbl", "eb_x1", "eb_x1_lbl", "eb_tot", "eb_tot_lbl", "eb_ylab"]) {
    await call("anim_fade_in", { target: q, start: 0, duration: 0 });
    try { await call("timeline_remove", { ids: [`create_${q}`] }); } catch {}
  }
  const end = k.end;
  log(`a ${a}, d ${d}, tstop ${tst}, end ${end}`);
  const ke0 = 0.5 * m * v0 * v0, W = mu * m * g * d;
  await check("a = mu g", "mu*g", { mu, g }, a);
  await check("d = v0^2/(2 mu g)", "v^2/(2*mu*g)", { v: v0, mu, g }, d);
  await check("W = F d", "mu*m*g*s", { mu, m, g, s: d }, W);
  await check("W = KE0 (work-energy)", "0.5*m*v^2", { m, v: v0 }, W);
  const ms = k.motion_starts, L = end - ms;
  await caption("c1", `A ${m} kg block slides at ${v0} m/s (μ = ${mu}).`, 0.3, 3.4);
  await caption("c2", `Friction f = μmg = ${(mu * m * g).toFixed(2)} N opposes it.`, 3.5, 6.4);
  await caption("c3", `Stops at d =${d.toFixed(1)} m: W = f d = ${W.toFixed(1)} J.`, 6.5, 9.4);
  await caption("c4", `W = ΔKE: ${ke0} J becomes heat.`, 9.5, end + 1.1);
});
