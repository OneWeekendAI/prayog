// Eval n04 (Level 1): A simple circuit: battery, bulb, switch (phys_circuit, switch closes at 11 s).
// Numbers: 1.5 V cell, 3 ohm bulb: I = V / R = 0.5 A (cas-checked); open switch gives 0 A.
import { lesson } from "../../lib.mjs";

const V = 1.5, R = 3, SW = 11;
await lesson("eval/n04", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "A simple circuit", aspect: "16:9", audience: "primary" });
  await call("text_title", { id: "title", text: "A simple circuit", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 9, axis_labels: true, y_axis: false, ground: false, scale_bar: false, start: 0 });
  const c = await call("phys_circuit", { id: "circ", layout: "single", v: V, resistors: [R], bulb: true, rated_power: 0.75, switch_at: SW, duration: 16, start: 0 });
  log(JSON.stringify(c.data ?? c).slice(0, 500));
  const I = c.data.i_total;
  await check("I = V / R", "V/R", { V, R }, I);
  await check("I = 0.5 A", "V/R", { V, R }, 0.5);
  await check("P = I^2 R", "I^2*R", { I, R }, 0.75);
  await caption("c1", "A battery, a switch and a bulb in a loop.", 0.5, 4.5);
  await caption("c2", "The switch is open. The loop has a gap. No current: 0 A.", 4.5, 10.3);
  await caption("c3", "Close the switch. Now the loop is complete.", SW - 0.2, SW + 3.8);
  await caption("c4", "Current flows: 1.5 V across 3 Ω gives 0.5 A.", SW + 4, SW + 9);
  await caption("c5", "The bulb lights up.", SW + 9, SW + 13);
});
