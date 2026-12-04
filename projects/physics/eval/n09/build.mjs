// Eval n09 (level 2): pressure in a liquid, P = rho g h at 1, 2, 3 m of water. phys_world + phys_fluid (pressure mode) + cas checks.
import { lesson } from "../../lib.mjs";

const rho = 1000, g = 9.8;
await lesson("eval/n09", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Pressure in a liquid", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Pressure in a liquid", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_max: 16, y_max: 9, y_axis: false, axes: false, scale_bar: false, rect: [40, 90, 1200, 540], start: 0 });
  const f = await call("phys_fluid", { id: "fl", mode: "pressure", level: 3, depths: [1, 2, 3], density: rho, duration: 20, rect: [1.3, 1.6, 11.6, 8.2], start: 0 });
  log(JSON.stringify(f.data).slice(0, 500));
  const P = [1, 2, 3].map((h) => rho * g * h / 1000);
  for (const h of [1, 2, 3]) await check(`P at ${h} m`, "rho*g*h/1000", { rho, g, h }, P[h - 1]);
  await check("tool kPa at 3 m", "rho*g*h/1000", { rho, g, h: 3 }, f.data.pressures_kpa[2]);
  await check("pressure doubles when depth doubles", "(rho*g*(2*h))/(rho*g*h)", { rho, g, h: 1 }, 2);
  const end = f.data.motion_end ?? f.data.end ?? 17;
  log("end", end);
  await caption("c1", "Water pushes on the wall of a tank. Pressure P = rho g h.", 0.8, 5);
  await caption("c2", `At 1 m deep: P = 1000 x 9.8 x 1 = ${P[0]} kPa.`, 5.2, 10);
  await caption("c3", `At 2 m deep: P = 1000 x 9.8 x 2 = ${P[1]} kPa.`, 10.2, 15);
  await caption("c4", `At 3 m deep: P = 1000 x 9.8 x 3 = ${P[2]} kPa.`, 15.2, 20);
  await caption("c5", "Twice as deep means twice the pressure (gauge, in kPa).", 20.2, 25);
});
