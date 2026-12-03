// Eval m09: particle in a box. phys_quantum box, electron: L = 1 nm, then L = 2 nm (double it), then a proton in 1 nm + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m09", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Particle in a box", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Particle in a box: E_n = n^2 h^2 / (8 m L^2)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 7.5, y_axis: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 1220, 575], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false, show: false } });
  const D = 11, T = [0, 11.3, 22.6];
  const specs = [
    { width: 1, mass: 1 },
    { width: 2, mass: 1 },
    { width: 1, mass: 1836.15 },
  ];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_quantum", { id: "q" + i, mode: "box", width: specs[i].width, mass: specs[i].mass, n_levels: 3, size: [15.2, 7.2], duration: D, fade_out: i < 2, start: T[i], show: ["levels", "labels", "density", "readout"] });
    o.push(r.data);
    if (i === 2) await call("object_set", { id: "q2_info", fields: { text: "Infinite square well, proton, m = 1.67e-27 kg" } });
    log(JSON.stringify(r.data).slice(0, 400));
  }
  const e1 = o[0].e1_ev;
  await check("E1 electron, L = 1 nm", "h^2/(8*m*L^2)/q", { h: 6.62607015e-34, m: 9.1093837015e-31, L: 1e-9, q: 1.602176634e-19 }, e1, 5e-3);
  await check("E2 = 4 E1", "4*a", { a: e1 }, 4 * e1, 1e-6);
  await check("E1 electron, L = 2 nm (quarter)", "h^2/(8*m*L^2)/q", { h: 6.62607015e-34, m: 9.1093837015e-31, L: 2e-9, q: 1.602176634e-19 }, o[1].e1_ev, 5e-3);
  await check("E1 proton, L = 1 nm", "h^2/(8*m*L^2)/q", { h: 6.62607015e-34, m: 1.67262192e-27, L: 1e-9, q: 1.602176634e-19 }, o[2].e1_ev, 5e-3);
  await caption("c1", `Electron in a 1 nm box: E1 = ${e1.toFixed(3)} eV, E2 = ${(4 * e1).toFixed(2)} eV, E3 = ${(9 * e1).toFixed(2)} eV.`, 0.9, 5.8);
  await caption("c2", "Energy goes as n^2; the wave has n - 1 nodes and is zero at both walls.", 5.8, 11.0);
  await caption("c3", `Double the width to L = 2 nm: E1 falls 4 times to ${o[1].e1_ev.toFixed(3)} eV.`, T[1] + 0.9, T[1] + 5.6);
  await caption("c3b", `E goes as 1 / L^2, so E2 = ${(4 * o[1].e1_ev).toFixed(3)} eV and E3 = ${(9 * o[1].e1_ev).toFixed(3)} eV.`, T[1] + 5.6, T[1] + 10.4);
  await caption("c4", `A proton in 1 nm: E1 = ${o[2].e1_ev.toExponential(2)} eV, so 1836 times heavier gives 1836 times less.`, T[2] + 0.9, T[2] + 5.6);
  await caption("c4b", `Heavy and confined, its levels are packed 1836 times closer than the electron's.`, T[2] + 5.6, T[2] + 10.4);
});
