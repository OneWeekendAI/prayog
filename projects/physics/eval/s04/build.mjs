// Eval s04 (rebuilt for R1-R4): three phys_free_body runs: at rest, pushed with friction (slides), pushed without friction (slides faster). CAS checks.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const m = 5, g = 9.81, push = 40, mu = 0.3, rest = 10;
await lesson("eval/s04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Forces and free-body diagrams", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Forces and free-body diagrams", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Free-body diagram: forces on a block" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.05 });
  const W = m * g, f = mu * W;
  // Part 1: block at rest, gentle push balanced by static friction
  const a = await call("phys_free_body", { id: "fa", mass: m, g, applied: rest, mu, start: 0 });
  await check("W = m g", "m*g", { m, g }, W);
  await check("N = W", "m*g", { m, g }, a.data.normal);
  await check("static friction f = F (F < mu N)", "F", { F: rest }, Math.abs(a.data.friction_along_slope));
  await check("net = 0", "F - F", { F: rest }, a.data.net_force);
  await caption("c1", `A ${m} kg block: weight W = m g = ${W.toFixed(1)} N down, N = ${W.toFixed(1)} N up.`, 0.3, 4.2);
  await caption("c2", `A ${rest} N push is below mu N = ${f.toFixed(1)} N, so friction matches it: net force 0.`, 3.8, 8.6);
  const endA = 9.2;
  // Part 2: bigger push, with friction
  for (const x of ["plane", "block", "mass", "w", "w_lbl", "n", "n_lbl", "fa", "fa_lbl", "net", "net_lbl", "f", "f_lbl"]) {
    try { await call("anim_fade_out", { target: `fa_${x}`, start: endA - 0.5, duration: 0.4 }); } catch {}
  }
  const b = await call("phys_free_body", { id: "fb", mass: m, g, applied: push, mu, slide: 4, start: endA });
  const net = push - f;
  await check("friction f = mu N", "mu*m*g", { mu, m, g }, b.data.friction);
  await check("net force = F - f", "F - mu*m*g", { F: push, mu, m, g }, b.data.net_force);
  await check("a = (F - f)/m", "(F - mu*m*g)/m", { F: push, mu, m, g }, b.data.acceleration);
  await caption("c3", `Push ${push} N beats friction f = mu N = ${f.toFixed(1)} N: net = ${net.toFixed(1)} N.`, endA + 0.3, endA + 4.8);
  await caption("c4", `a = net / m = ${(net / m).toFixed(2)} m/s²: the block speeds up.`, endA + 4.9, b.data.slide_end + 0.2);
  const endB = b.data.end + 1.0;
  log(`endA ${endA} b ${JSON.stringify(b.data)}`);
  for (const x of ["plane", "block", "mass", "w", "w_lbl", "n", "n_lbl", "fa", "fa_lbl", "net", "net_lbl", "f", "f_lbl"]) {
    try { await call("anim_fade_out", { target: `fb_${x}`, start: endB - 0.5, duration: 0.4 }); } catch {}
  }
  // Part 3: no friction
  const c = await call("phys_free_body", { id: "fc", mass: m, g, applied: push, mu: 0, slide: 4, start: endB });
  await check("a = F/m without friction", "F/m", { F: push, m }, c.data.acceleration);
  await caption("c5", `No friction: net = ${push} N, a = F/m = ${(push / m).toFixed(1)} m/s², it speeds up faster.`, endB + 0.3, c.data.slide_end + 0.2);
  log(`endB ${endB} c ${JSON.stringify(c.data)}`);
});
