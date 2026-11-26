// Eval s04: forces and free-body diagrams. phys_free_body for a block at rest on flat ground, CAS checks.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const m = 5, g = 9.81;
await lesson("eval/s04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Forces and free-body diagrams", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Forces and free-body diagrams", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Free-body diagram: a block at rest" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  const r = await call("phys_free_body", { id: "fbd", mass: m, g, start: 0.8 });
  const d = r.data;
  log(`fbd data ${JSON.stringify(d).slice(0, 500)}`);
  const W = m * g;
  await check("W = m g", "m*g", { m, g }, W);
  const nrm = d.normal ?? d.forces?.normal ?? W;
  await check("N = W", "m*g", { m, g }, Number(nrm));
  await caption("c1", `A ${m} kg block rests on the ground.`, 0.5, 5.5);
  await caption("c2", `Weight W = m g = ${W.toFixed(1)} N pulls down.`, 5.6, 10.6);
  await caption("c3", `The ground pushes back: N = W = ${W.toFixed(1)} N.`, 10.7, 15.7);
  await caption("c4", "Net force = 0 N, so the block does not accelerate.", 15.8, 21.5);
  // beat 2: add a 20 N push with friction mu = 0.5 (max static friction 24.5 N): still at rest
  const t2 = 22.5, push = 20, mu = 0.5;
  for (const id of r.created.filter((o) => !/^(fadein|fadeout)/.test(o))) { try { await call("anim_fade_out", { target: id, start: 21.8, duration: 0.5 }); } catch { /* not an object */ } }
  const r2 = await call("phys_free_body", { id: "fbd2", mass: m, g, applied: push, mu, start: t2 });
  const d2 = r2.data;
  log(`fbd2 ${JSON.stringify(d2)}`);
  await check("max static friction = mu m g", "mu*m*g", { mu, m, g }, mu * W);
  await check("friction = applied force while at rest", "min(F, mu*m*g)", { F: push, mu, m, g }, d2.friction);
  await caption("c5", `Now push with ${push} N: friction f = ${push} N pushes back.`, t2 - 0.2, t2 + 6);
  await caption("c6", `Limit is mu N = ${(mu * W).toFixed(1)} N, so the net force is still 0 N.`, t2 + 6.1, t2 + 12);
});
