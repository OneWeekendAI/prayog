import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const v0 = 15, ang = 0, g = 9.81;
const run = async (call, check, tag, H, extra) => {
  const d = (await call("recipe_projectile_range", { speed: v0, angle: ang, height: H, g, ...extra })).data;
  const vy = `v0*sin(${ang}*pi/180)`;
  const vars = { v0, g, H };
  await check(`${tag} impact speed = sqrt(v0^2+2gH)`, "sqrt(v0^2+2*g*H)", vars, d.impact_speed);
  await check(`${tag} flight time`, `(${vy}+sqrt((${vy})^2+2*g*H))/g`, vars, d.flight_time);
  await check(`${tag} range`, `v0*cos(${ang}*pi/180)*(${vy}+sqrt((${vy})^2+2*g*H))/g`, vars, d.range);
  await check(`${tag} peak`, `H+(${vy})^2/(2*g)`, vars, d.peak_height);
  const id = `imp_${tag.replace(/\W/g, "")}`;
  await call("text_add", { id, text: `Impact speed ${d.impact_speed.toFixed(1)} m/s\nfalling ${H} m adds speed`, at: [930, 330], size: 30, align: "center", style: { color: "#ffd166" } });
  await call("anim_fade_in", { target: id, start: d.motion_end - 0.2, duration: 0.4 });
  if (extra.fade_out) await call("anim_fade_out", { target: id, start: d.end - 0.5, duration: 0.4 });
  return d;
};
await lesson("eval/h01", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Projectile from a height", length: "30", audience: "undergraduate" }));
  await call("scene_new", { title: "Projectile from a height", aspect: "16:9", audience: "secondary" });
  const d = await run(call, check, "30 m", 30, { title: "Horizontal launch from a 30 m cliff", duration: 12, fade_out: true });
  const t0 = d.end;
  const e = await run(call, check, "10 m", 10, { id: "low", title: "Same horizontal launch from a 10 m cliff", start: t0, duration: 12 });
  log(`impact ${d.impact_speed} vs ${e.impact_speed}`);
});
