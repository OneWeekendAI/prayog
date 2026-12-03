// Eval n04 (Level 1): A simple circuit: battery, bulb, switch (phys_circuit, switch closes at 11 s).
// Numbers: 1.5 V cell, 3 ohm bulb: I = V / R = 0.5 A (cas-checked); open switch gives 0 A.
import { lesson } from "../../lib.mjs";

const V = 1.5, R = 3, SW = 2.2;
await lesson("eval/n04", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "A simple circuit", aspect: "16:9", audience: "primary" });
  await call("text_title", { id: "title", text: "A simple circuit", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 9, axis_labels: true, y_axis: false, axes: false, ground: false, scale_bar: false, rect: [20, 70, 1240, 600], start: 0 });
  const c = await call("phys_circuit", { id: "circ", layout: "single", v: V, resistors: [R], bulb: true, rated_power: 0.75, switch_at: SW, duration: 3.5, rect: [2.4, 1.9, 15.0, 7.1], start: 0 });
  log(JSON.stringify(c.data ?? c).slice(0, 500));
  const I = c.data.i_total;
  await check("I = V / R", "V/R", { V, R }, I);
  await check("I = 0.5 A", "V/R", { V, R }, 0.5);
  await check("P = I^2 R", "I^2*R", { I, R }, 0.75);
  await call("var_add", { name: "q", value: 0 });
  await call("anim_tween_var", { var: "q", to: 5.6, duration: 5.6, ease: "linear", start: SW });
  await call("text_value", { id: "qro", template: "Charge through bulb: {q*0.5:.1f} C", at: [640, 380], size: 40, align: "center", reveal: false, style: { color: "#4ecdc4" } });
  await call("anim_fade_in", { target: "qro", start: 0, duration: 0 });
  await caption("c1", "Open switch: no current, 0 A.", 0.1, SW - 0.1);
  await caption("c2", "Close it: the loop is complete.", SW - 0.1, SW + 2.4);
  await caption("c3", "1.5 V / 3 Ω = 0.5 A: bulb lights.", SW + 2.4, SW + 5.2);
});