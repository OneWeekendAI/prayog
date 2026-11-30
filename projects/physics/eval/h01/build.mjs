// Eval h01: horizontal launch from two heights off the same cliff, overlaid in one world with a live speed readout per run.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const v0 = 15, g = 9.81, H1 = 20, H2 = 8;
await lesson("eval/h01", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Projectile from a height", length: "30", audience: "undergraduate" }));
  await call("scene_new", { title: "Projectile from a height", aspect: "16:9", audience: "secondary" });
  await call("phys_world", { id: "world", x_min: -6, x_max: 34, y_max: 22, g, rect: [60, 40, 1160, 500], start: 0 });
  await call("shape_polygon", { id: "cliff", points: [[-6, 0], [-6, H1], [1, H1], [1, 0]], space: "world", style: { fill: "#6b5b4b", fill_opacity: 0.8, color: "#a08c78" } });
  await call("anim_fade_in", { target: "cliff", start: 0, duration: 0 });
  const runs = [{ id: "hi", H: H1, col: "#ffd166", row: 0 }, { id: "lo", H: H2, col: "#4ecdc4", row: 1 }];
  const res = {};
  let t = 0;
  for (const r of runs) {
    const o = await call("phys_projectile", { id: r.id, speed: v0, angle: 0, height: r.H, x0: 1, g, color: r.col, label: `${r.H} m`, body: "ball", size: 1.2, duration: 5, markers: false, start: t });
    res[r.id] = o.data;
    log(JSON.stringify(o.data).slice(0, 500));
    await call("text_value", { id: `rd_${r.id}`, template: `Fall ${r.H} m:  v = {sqrt(${v0 * v0}+(${g}*min(${r.id}_t,${o.data.flight_time.toFixed(4)}))^2):.1f} m/s`, at: [700, 110 + 56 * r.row], size: 36, align: "left", reveal: false, style: { color: r.col } });
    await call("anim_fade_in", { target: `rd_${r.id}`, start: t, duration: 0.4 });
    t = o.data.end;
  }
  for (const r of runs) {
    const d = res[r.id], vars = { v0, g, H: r.H };
    await check(`${r.id} impact speed = sqrt(v0^2+2gH)`, "sqrt(v0^2+2*g*H)", vars, d.impact_speed);
    await check(`${r.id} flight time`, "sqrt(2*H/g)", vars, d.flight_time);
    await check(`${r.id} range`, "v0*sqrt(2*H/g)", vars, d.range);
  }
  await caption("c1", `Throw a ball sideways at ${v0} m/s from a ${H1} m cliff: it lands ${res.hi.range.toFixed(1)} m away.`, 0.2, res.hi.end - 0.4);
  await caption("c2", `From ${H2} m it falls less, so it lands closer and slower: ${res.lo.impact_speed.toFixed(1)} m/s.`, res.hi.end + 0.2, res.lo.end + 0.8);
});
