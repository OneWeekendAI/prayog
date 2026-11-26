// Eval s04: forces and free-body diagrams. One phys_free_body (weight, normal, friction, applied push, net) that slides, CAS checks.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const m = 5, g = 9.81, push = 40, mu = 0.3;
await lesson("eval/s04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Forces and free-body diagrams", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Forces and free-body diagrams", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Free-body diagram: a pushed block" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  const r = await call("phys_free_body", { id: "fbd", mass: m, g, applied: push, mu, slide: 10, start: 0.8 });
  const d = r.data;
  log(`fbd data ${JSON.stringify(d).slice(0, 600)}`);
  const W = m * g, f = mu * W, net = push - f;
  await check("W = m g", "m*g", { m, g }, W);
  await check("N = W", "m*g", { m, g }, Number(d.normal ?? W));
  await check("friction f = mu N", "mu*m*g", { mu, m, g }, f);
  await check("net force = F - f", "F - mu*m*g", { F: push, mu, m, g }, net);
  await check("a = (F - f)/m", "(F - mu*m*g)/m", { F: push, mu, m, g }, net / m);
  await caption("c1", `A ${m} kg block on the ground. Gravity: W = m g = ${W.toFixed(1)} N down.`, 0.8, 6.5);
  await caption("c2", `The ground pushes up: N = W = ${W.toFixed(1)} N. They cancel.`, 6.6, 12);
  await caption("c3", `Friction f = mu N = ${f.toFixed(1)} N opposes the ${push} N push.`, 12.1, 17.5);
  await caption("c4", `Net force = ${push} - ${f.toFixed(1)} = ${net.toFixed(1)} N, so a = ${(net / m).toFixed(2)} m/s².`, 17.6, 24);
});
