// Eval n07: Ohm's law. Composed from phys_world + phys_circuit (single 4 ohm resistor, battery 2, 4, 6 V) + captions.
import { lesson } from "../../lib.mjs";

const R = 4;
await lesson("eval/n07", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Ohm's law", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Ohm's law: V = I R", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 12, y_min: 0, y_max: 6, y_axis: false, axes: false, scale_bar: false, axis_labels: false, ground: false, rect: [70, 100, 1140, 510], start: 0 });
  const V = [2, 4, 6], T = [0], out = [];
  for (let k = 0; k < 3; k++) {
    const o = await call("phys_circuit", { id: "c" + V[k], layout: "single", v: V[k], resistors: [R], bulb: true, rated_power: 9, duration: 5, rect: [1.0, 1.1, 11.0, 5.0], start: T[k], fade_out: k < 2 });
    T.push(o.data.chain_start ?? 0);
    out.push(o.data);
    log(`V=${V[k]} i=${o.data.i_total}`);
  }
  for (let k = 0; k < 3; k++) await check(`I = V/R at ${V[k]} V`, "v/r", { v: V[k], r: R }, out[k].i_total, 5e-3);
  await check("V = I R at 6 V", "i*r", { i: out[2].i_total, r: R }, 6, 5e-3);
  await caption("c1", `A ${R} ohm resistor on a 2 V battery: I = V / R = 2 V / ${R} ohm = 0.5 A.`, 0.9, T[1] - 0.2);
  await caption("c2", `Double the voltage to 4 V and the current doubles: I = 1 A.`, T[1] + 0.9, T[2] - 0.2);
  await caption("c3", `At 6 V the current is 1.5 A. Same resistor, so V = I R: 1.5 A x ${R} ohm = 6 V.`, T[2] + 0.9, T[2] + 7.0);
});
