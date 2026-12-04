// Quiz q1 (level 1): which ball lands first? phys_world + two phys_free_fall drops (1 kg, 10 kg) + one ui_quiz question. No air, so both land together.
import { lesson } from "../../lib.mjs";

const g = 9.81, H = 19.6, S = 4.2;
await lesson("quiz/q1", async ({ call, check, caption, log }) => {
  await call("toolsets_enable", { names: ["linear"] });
  await call("scene_new", { title: "Which falls first?", aspect: "16:9", audience: "secondary" });
  await call("phys_world", { x_max: 14, y_min: -1.5, y_max: 21.5, g, rect: [50, 40, 760, 540], scale_bar: false, start: 0 });
  const drop = (id, x, size, color) => call("phys_free_fall", { id, height: H, g, x, duration: 2.2, color, size, mark_every: 1, velocity: false, readout: false, body: "ball", start: S });
  const light = await drop("light", 3.5, 4, "#ffd166");
  const heavy = await drop("heavy", 10.5, 8, "#9ad1ff");
  log(JSON.stringify(light.data).slice(0, 300), JSON.stringify(heavy.data).slice(0, 300));
  await check("fall time t = sqrt(2h/g), light ball", "sqrt(2*h/g)", { h: H, g }, light.data.fall_time, 5e-3);
  await check("fall time t = sqrt(2h/g), heavy ball", "sqrt(2*h/g)", { h: H, g }, heavy.data.fall_time, 5e-3);
  await check("fall time does not depend on mass: ratio 1", "sqrt(2*h/g)/sqrt(2*h/g)", { h: H, g }, heavy.data.fall_time / light.data.fall_time, 5e-3);
  await caption("c1", "Two balls, 1 kg and 10 kg, are dropped from 19.6 m. No air.", 0.1, 4.3);
  await caption("c2", "Which ball lands first?", 4.3, 7.0);
  await caption("c3", "Both land together: t = $\\sqrt{2h/g}$ = 2.0 s, whatever the mass.", 7.0, 12.0);
  await call("ui_quiz", { id: "q1", question: "Which ball lands first?", choices: ["The 1 kg ball", "The 10 kg ball", "Both land together"], answer: 2, beat: 5.0, explain: "With no air only gravity acts, so every mass falls with the same g: t = sqrt(2h/g) = 2.0 s." });
});
