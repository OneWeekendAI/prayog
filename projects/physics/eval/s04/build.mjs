// Eval s04: three phys_free_body runs chained with duration + fade_out: at rest, pushed with friction (slides), pushed without friction (slides faster). Live a/v readouts.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

// hand-over: the old diagram fades out over 0.1 s ending exactly when the next one appears (no empty frame, no overlapping text)
const swap = async (call, R, t) => {
  for (const k of ["plane", "block", "mass", "w", "w_lbl", "n", "n_lbl", "fa", "fa_lbl", "f", "f_lbl", "net", "net_lbl"]) {
    try { await call("anim_fade_out", { target: `${R}_${k}`, start: t - 0.1, duration: 0.1 }); } catch { /* absent in this run */ }
  }
};
const m = 5, g = 9.81, push = 40, mu = 0.3, rest = 10, durA = 8.4, durB = 8, durC = 6.5;
await lesson("eval/s04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Forces and free-body diagrams", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Forces and free-body diagrams", aspect: "16:9", audience: "secondary" });
  const W = m * g, f = mu * W;
  const common = { mass: m, g, mu, size: 122, at: [520, 365], instant: true };
  // Part 1: block at rest, gentle push balanced by static friction
  const a = await call("phys_free_body", { ...common, id: "fa", applied: rest, start: 0, duration: durA });
  await check("W = m g", "m*g", { m, g }, W);
  await check("N = W", "m*g", { m, g }, a.data.normal);
  await check("static friction f = F (F < mu N)", "F", { F: rest }, Math.abs(a.data.friction_along_slope));
  await check("net = 0", "F - F", { F: rest }, a.data.net_force);
  log(JSON.stringify(a.data).slice(0, 500));
  const endA = a.data.end;
  await call("text_add", { id: "rd_a", text: "net = 0 N\na = 0 m/s²\nv = 0 m/s", at: [1110, 440], size: 44, align: "center", reveal: false });
  await call("anim_fade_in", { target: "rd_a", start: 0, duration: 0 });
  await call("anim_fade_out", { target: "rd_a", start: endA - 0.4, duration: 0.1 });
  await caption("c1", `A ${m} kg block: weight W = m g = ${W.toFixed(1)} N, normal N = ${W.toFixed(1)} N.`, 0.3, 4.0);
  await caption("c2", `A ${rest} N push is below mu N = ${f.toFixed(1)} N: friction matches it, net 0.`, 4.2, endA - 0.4);
  await swap(call, "fa", endA - 0.3);
  // Part 2: bigger push, with friction
  const b = await call("phys_free_body", { ...common, id: "fb", applied: push, slide: 4, start: endA - 0.3, duration: durB });
  const net = push - f;
  await check("friction f = mu N", "mu*m*g", { mu, m, g }, b.data.friction);
  await check("net force = F - f", "F - mu*m*g", { F: push, mu, m, g }, b.data.net_force);
  await check("a = (F - f)/m", "(F - mu*m*g)/m", { F: push, mu, m, g }, b.data.acceleration);
  log(JSON.stringify(b.data).slice(0, 500));
  const endB = b.data.end;
  await call("text_value", { id: "rd_b", template: `net = ${net.toFixed(1)} N\na = ${(net / m).toFixed(2)} m/s²\nv = {${(net / m).toFixed(3)}*fb_t:.1f} m/s`, at: [1110, 440], size: 44, align: "center", reveal: false });
  await call("anim_fade_in", { target: "rd_b", start: b.data.start + 1.0, duration: 0.4 });
  await call("anim_fade_out", { target: "rd_b", start: b.data.slide_end ?? endB - 1, duration: 0.4 });
  await caption("c3", `Push ${push} N beats friction f = mu N = ${f.toFixed(1)} N: net = ${net.toFixed(1)} N.`, endA + 0.1, endA + 4.0);
  await caption("c4", `a = net / m = ${(net / m).toFixed(2)} m/s²: the block speeds up.`, endA + 4.2, endB - 0.4);
  await swap(call, "fb", endB - 0.3);
  // Part 3: no friction
  const c = await call("phys_free_body", { ...common, id: "fc", mu: 0, applied: push, slide: 4, start: endB - 0.3, duration: durC });
  await check("a = F/m without friction", "F/m", { F: push, m }, c.data.acceleration);
  log(JSON.stringify(c.data).slice(0, 500));
  await call("text_value", { id: "rd_c", template: `net = ${push} N\na = ${(push / m).toFixed(2)} m/s²\nv = {${(push / m).toFixed(3)}*fc_t:.1f} m/s`, at: [1110, 440], size: 44, align: "center", reveal: false });
  await call("anim_fade_in", { target: "rd_c", start: c.data.start + 1.0, duration: 0.4 });
  await caption("c5", `No friction: net = ${push} N, a = F/m = ${(push / m).toFixed(1)} m/s², it speeds up faster.`, endB + 0.1, c.data.end - 0.3);
});
