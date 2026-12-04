// Eval n10 (level 2): buoyancy and Archimedes. phys_world + phys_fluid (buoyancy, wood 600 and iron 7800 kg/m^3, 0.001 m^3 each) + cas checks.
import { lesson } from "../../lib.mjs";

const rho = 1000, g = 9.8, V = 0.001, wood = 600, iron = 7800;
await lesson("eval/n10", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Buoyancy and Archimedes", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Buoyancy and Archimedes", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_max: 16, y_max: 9, y_axis: false, axes: false, scale_bar: false, rect: [40, 90, 1200, 540], start: 0 });
  const f = await call("phys_fluid", { id: "fl", mode: "buoyancy", density: rho, level: 3, blocks: [{ density: wood, volume: V }, { density: iron, volume: V }], duration: 6, rect: [0.8, 1.8, 15.2, 7.4], start: 0 });
  log(JSON.stringify(f.data).slice(0, 900));
  const Fb = rho * g * V;
  await check("buoyant force rho g V", "rho*g*V", { rho, g, V }, Fb);
  await check("tool buoyant force on iron (fully under)", "rho*g*V", { rho, g, V }, f.data.blocks[1].buoyant_force_n);
  await check("floating wood: buoyant force = weight = rho g 0.6 V", "rho*g*0.6*V", { rho, g, V }, f.data.blocks[0].buoyant_force_n);
  await check("wood weight = buoyant force when floating", "rho_o*V*g", { rho_o: wood, V, g }, wood * V * g);
  await check("wood submerged fraction", "rho_o/rho", { rho_o: wood, rho }, f.data.submerged_fraction);
  await check("iron weight", "rho_o*V*g", { rho_o: iron, V, g }, iron * V * g);
  log("end", f.data.end);
  await caption("c1", "Wood and iron blocks, 0.001 m³ each, go into water.", 0.8, 4.2);
  await caption("c2", "Wood, 600 kg/m³, settles with 60% under water.", 4.3, 7.6);
  await caption("c3", "Iron, 7800 kg/m³, sinks to the bottom.", 7.7, 10.4);
  await caption("c4", `Under water, F = rho g V = 1000 x 9.8 x 0.001 = ${Fb} N up.`, 10.5, 14.4);
  await caption("c5", `Wood: weight ${wood * V * g} N is balanced. Iron: ${iron * V * g} N beats ${Fb} N.`, 14.5, 18.6);
});
