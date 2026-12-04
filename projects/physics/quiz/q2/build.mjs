// Quiz q2 (level 2): Ohm's law. phys_world + phys_circuit (4 ohm on 12 V) + one ui_quiz question: I = V / R = 3 A.
import { lesson } from "../../lib.mjs";

const R = 4, V = 12;
await lesson("quiz/q2", async ({ call, check, caption, log }) => {
  await call("toolsets_enable", { names: ["linear"] });
  await call("scene_new", { title: "Ohm's law quiz", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Ohm's law: V = I R", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 12, y_min: 0, y_max: 6, y_axis: false, scale_bar: false, axis_labels: true, rect: [140, 110, 1000, 420], start: 0 });
  const o = await call("phys_circuit", { id: "c1", layout: "single", v: V, resistors: [R], duration: 9, rect: [1.2, 1.8, 10.8, 5.2], start: 0.5 });
  log(JSON.stringify(o.data).slice(0, 400));
  await check("I = V / R", "v/r", { v: V, r: R }, o.data.i_total, 5e-3);
  await check("I is 3 A", "v/r", { v: V, r: R }, 3, 5e-3);
  await check("V = I R", "i*r", { i: 3, r: R }, V, 5e-3);
  await caption("c1", `A ${R} ohm resistor is connected to a ${V} V battery.`, 0.5, 3.5);
  await caption("c2", "How much current flows?", 3.5, 6.5);
  await caption("c3", `I = V / R = ${V} V / ${R} ohm = 3 A.`, 6.5, o.data.end + 0.5);
  await call("ui_quiz", { id: "q2", question: `A ${R} ohm resistor is on a ${V} V battery. What is the current?`, choices: ["0.33 A", "3 A", "48 A", "8 A"], answer: 1, beat: 4.6, explain: "Ohm's law: I = V / R = 12 V / 4 ohm = 3 A." });
});
