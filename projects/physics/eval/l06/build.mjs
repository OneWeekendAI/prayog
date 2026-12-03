// Eval l06 (level 3): RC charging, then an LC beat. phys_world + phys_induction rc (10 kohm, 100 uF: tau = 1 s) + phys_induction lc + cas checks.
import { lesson } from "../../lib.mjs";
import { labelArrow, setText } from "../_p3fix.mjs";

await lesson("eval/l06", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "RC charging", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "RC charging, then an LC circuit", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -8, x_max: 8, y_min: -4.5, y_max: 4.5, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [30, 85, 1220, 540], start: 0 });
  const a = await call("phys_induction", { id: "rc", mode: "rc", v0: 9, r: 10000, c: 0.0001, span: 5, duration: 20, fade_out: false, size: 2.5, start: 0 });
  log(JSON.stringify(a.data).slice(0, 900));
  const b = await call("phys_induction", { id: "lc", mode: "lc", v0: 9, l: 0.1, c: 0.0001, span: 2, duration: 11, fade_out: false, size: 2.5, start: (a.data.end ?? 22) - 0.1 });
  const XT = a.data.end ?? 22;
  for (const q of a.created || []) await call("anim_fade_out", { target: q, start: XT - 0.1, duration: 0.3 });
  for (const q of b.created || []) await call("anim_fade_in", { target: q, start: XT - 0.1, duration: 0.3 });
  log(JSON.stringify(b.data).slice(0, 900));
  await setText(call, "rc_res_l", "$R = 10\\,k\\Omega$");
  await setText(call, "rc_cap_l", "$C = 100\\,\\mu F$");
  await setText(call, "rc_hdr", "$V_0 = 9\\,V,\\ R = 10\\,k\\Omega,\\ C = 100\\,\\mu F$");
  await setText(call, "lc_cap_l", "$C = 100\\,\\mu F$");
  await setText(call, "lc_coil_l", "$L = 100\\,mH$");
  await setText(call, "lc_hdr", "$L = 100\\,mH,\\ C = 100\\,\\mu F,\\ V_0 = 9\\,V$");
  await setText(call, "lc_f", "f = 50.3 Hz, T = 0.0199 s");
  await labelArrow(call, "rc_i_arrow", "I");
  await call("object_set", { id: "rc_g1_xlab", fields: { at: ["2.5", "-3.2"], align: "center" } });
  await call("object_set", { id: "rc_bar_l", fields: { at: ["0.675", "-2.75"] } });
  await check("tau = R C", "R*C", { R: 10000, C: 0.0001 }, 1);
  await check("V(tau) = V0 (1 - 1/e)", "V0*(1-exp(-1))", { V0: 9 }, 9 * (1 - Math.exp(-1)));
  await check("V(tau) / V0 = 0.632", "1-exp(-1)", {}, 0.632, 1e-3);
  await check("V(3 tau) = V0 (1 - e^-3)", "V0*(1-exp(-3))", { V0: 9 }, 9 * (1 - Math.exp(-3)));
  await check("LC period = 2 pi sqrt(L C)", "2*pi*sqrt(L*C)", { L: 0.1, C: 0.0001 }, 2 * Math.PI * Math.sqrt(1e-5), 5e-3);
  await caption("c1", "Charge a 100 uF capacitor through 10 kohm from 9 V.", 0.9, 4.5);
  await caption("c2", "Time constant tau = R C = 10 kohm x 100 uF = 1 s.", 4.5, 9);
  await caption("c3", "After one tau: V = 9 V x 0.632 = 5.69 V. After 3 tau: 8.55 V.", 9, 14);
  await caption("c4", "After 5 tau the capacitor is almost full: 8.94 V.", 14, 20);
  const T = XT;
  await caption("c5", "Swap the resistor for a coil: L = 100 mH, C = 100 uF. Charge and current swing.", T + 0.9, T + 6.5);
  await caption("c6", "Period T = 2 pi sqrt(L C) = 19.9 ms, so f = 50.3 Hz. Energy swaps between C and L.", T + 6.5, T + 12);
});
