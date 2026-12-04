// Eval m07: Maxwell-Boltzmann. phys_maxwell N2 at 300 K, then 600 K (double T) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m07", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Maxwell-Boltzmann", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Gas speeds: v_rms = sqrt(3kT/m)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 9, y_axis: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 75, 1220, 620], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  const a = await call("phys_maxwell", { id: "mb1", temperature_k: 300, mass: 28.0134, n: 120, size: [15.4, 6.4], duration: 16, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 700));
  const T2 = (a.data.end ?? 16) + 0.3;
  const b = await call("phys_maxwell", { id: "mb2", temperature_k: 600, mass: 28.0134, n: 120, size: [15.4, 6.4], duration: 19.05, fade_out: false, start: T2 });
  log(JSON.stringify(b.data).slice(0, 700));
  const k = 1.380649e-23, u = 1.66053907e-27, m = 28.0134 * u;
  await check("v_rms = sqrt(3kT/m), N2 300 K", "sqrt(3*k*T/m)", { k, T: 300, m }, a.data.v_rms, 2e-3);
  await check("v_p = sqrt(2kT/m), N2 300 K", "sqrt(2*k*T/m)", { k, T: 300, m }, a.data.v_p, 2e-3);
  await check("mean speed sqrt(8kT/(pi m))", "sqrt(8*k*T/(pi*m))", { k, T: 300, m }, a.data.v_mean, 2e-3);
  await check("v_rms at 600 K", "sqrt(3*k*T/m)", { k, T: 600, m }, b.data.v_rms, 2e-3);
  await check("double T gives sqrt(2) faster", "sqrt(2)*a", { a: a.data.v_rms }, b.data.v_rms, 2e-3);
  const r = (x) => Math.round(x);
  await caption("c1", `Nitrogen at 300 K: molecules move at many speeds. Blue is slow, red is fast.`, 0.8, 6);
  await caption("c2", `Most likely speed v_p = sqrt(2kT/m) = ${r(a.data.v_p)} m/s.`, 6, 11);
  await caption("c3", `v_rms = sqrt(3kT/m) = ${r(a.data.v_rms)} m/s.`, 11, a.data.end ?? 16);
  await caption("c4", `Double T to 600 K: v_rms = ${r(b.data.v_rms)} m/s, sqrt(2) times faster.`, T2 + 0.8, T2 + 8.5);
  await caption("c5", `The whole curve shifts right and flattens: v_p = ${r(b.data.v_p)} m/s.`, T2 + 8.5, T2 + 18.6);
});
