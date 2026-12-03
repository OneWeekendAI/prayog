// Eval m10: tunnelling. phys_quantum barrier, electron: V0 = 1 eV, E = ... , a = 0.5 nm, then double width a = 1 nm, then a lighter/closer case + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m10", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Tunnelling", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Tunnelling: T ~ exp(-2 kappa a)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 7.5, y_axis: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 1220, 575], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false, show: false } });
  const D = 10.5, T = [0, 0, 0];
  const specs = [
    { v0: 2, energy: 1, barrier_width: 0.5 },
    { v0: 2, energy: 1, barrier_width: 1.0 },
    { v0: 2, energy: 1.5, barrier_width: 1.0 },
  ];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_quantum", { id: "q" + i, mode: "barrier", ...specs[i], size: [15.2, 7.2], duration: D, fade_out: i < 2, start: i === 0 ? 0 : T[i] });
    o.push(r.data);
    if (i < 2) T[i + 1] = r.data.chain_start;
    const bigT = `T = ${(100 * r.data.transmission).toPrecision(2)} %, kappa = ${r.data.kappa_per_nm.toFixed(2)} nm⁻¹`;
    await call("text_add", { id: "big" + i, text: bigT, at: [640, 250], size: 44 });
    await call("anim_fade_in", { target: "big" + i, start: i === 0 ? 0 : T[i], duration: 0 });
    if (i < 2) await call("anim_fade_out", { target: "big" + i, start: r.data.fade_out_at, duration: 0.3 });
    log(JSON.stringify(r.data).slice(0, 500));
  }
  const k = o[0].kappa_per_nm;
  const pc = (x) => (100 * x).toPrecision(2);
  await check("kappa, V - E = 1 eV", "sqrt(2*m*d*q)/hb/10^9", { m: 9.1093837015e-31, d: 1, q: 1.602176634e-19, hb: 1.054571817e-34 }, k, 5e-3);
  await check("T thick estimate, a = 0.5 nm", "16*(E/V)*(1-E/V)*exp(-2*k*a)", { E: 1, V: 2, k, a: 0.5 }, o[0].thick_estimate, 5e-3);
  await check("T thick estimate, a = 1 nm", "16*(E/V)*(1-E/V)*exp(-2*k*a)", { E: 1, V: 2, k, a: 1 }, o[1].thick_estimate, 5e-3);
  await check("double the width squares the exp factor", "exp(-2*k*1)/exp(-2*k*0.5)^2", { k }, 1, 1e-6);
  await check("kappa, V - E = 0.5 eV", "sqrt(2*m*d*q)/hb/10^9", { m: 9.1093837015e-31, d: 0.5, q: 1.602176634e-19, hb: 1.054571817e-34 }, o[2].kappa_per_nm, 5e-3);
  await caption("c1", `Electron, E = 1 eV, V = 2 eV, a = 0.5 nm: kappa = ${k.toFixed(2)} /nm, T = ${pc(o[0].transmission)} %.`, 0.9, 6.4);
  await caption("c2", "The wave decays as exp(-kappa x) inside; a little leaks out.", 6.4, 10.5);
  await caption("c3", `Double the width to a = 1 nm: T falls 166 times to ${pc(o[1].transmission)} %.`, T[1] + 0.9, T[1] + 10.2);
  await caption("c4", `Raise E to 1.5 eV, V - E = 0.5 eV: kappa = ${o[2].kappa_per_nm.toFixed(2)} /nm, T = ${pc(o[2].transmission)} %.`, T[2] + 0.9, T[2] + 10.2);
});
