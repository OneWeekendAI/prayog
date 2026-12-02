// Eval l02 (level 3): electric potential. phys_world + phys_field (potential fill + contours + probe) for 1 nC at r = 0.1, 0.2, 0.3 m, plus cas checks.
import { lesson } from "../../lib.mjs";

const K = 8.99e9, Q = 1e-9;
const V = (r) => (K * Q) / r;
await lesson("eval/l02", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Electric potential", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Electric potential: V = k q / r", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -9, x_max: 9, y_min: -5.0625, y_max: 5.0625, y_axis: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 980, 551], start: 0 });
  await call("object_set", { id: "world", fields: { label: "Field world", show_x_axis: false } });
  // 0.04 m per world unit: probe at x = 2.5, 5, 7.5 units = 0.1, 0.2, 0.3 m from the 1 nC charge
  const R = [0.1, 0.2, 0.3], X = [2.5, 5, 7.5], T = [0.2, 10.4, 20.6, 30.8], Qs = [1, 1, -1];
  for (let k = 0; k < 3; k++) {
    const o = await call("phys_field", { id: "p" + k, charges: [{ x: 0, y: 0, q: Qs[k] }], scale: 0.04, arrows: false, lines: true, lines_per_charge: 12, potential: true, potential_grid: 24, contours: 1, probe: [X[k], 0], duration: 10, fade_out: true, start: T[k] });
    log(JSON.stringify(o.data).slice(0, 400));
  }
  // dipole beat: +1 nC at x = -3, -1 nC at x = +3 (0.12 m each side of the midpoint); probe on the midpoint
  const dp = await call("phys_field", { id: "pd", charges: [{ x: -3, y: 0, q: 1 }, { x: 3, y: 0, q: -1 }], scale: 0.04, arrows: false, lines: true, lines_per_charge: 12, potential: true, potential_grid: 24, contours: 1, probe: [0, 0], duration: 10, fade_out: false, start: T[3] });
  log(JSON.stringify(dp.data).slice(0, 400));
  const line = async (id, text, y, t, color, out) => {
    await call("text_add", { id, text, at: [1020, y], size: 28, align: "left", reveal: false, style: { color } });
    await call("anim_fade_in", { target: id, start: t, duration: 0.5 });
    if (out) await call("anim_fade_out", { target: id, start: out, duration: 0.5 });
  };
  await call("text_add", { id: "intro", text: "One charge\n+1e-9 C", at: [1020, 190], size: 28, align: "left", reveal: false, style: { color: "#e8ecf4" } });
  await call("anim_fade_in", { target: "intro", start: 0, duration: 0 });
  await call("anim_fade_out", { target: "intro", start: 1.0, duration: 0.4 });
  const col = ["#ff6b6b", "#ffd166", "#6aa8ff", "#c3a6ff"];
  const vv = [V(0.1), V(0.2), -V(0.3)];
  for (let k = 0; k < 3; k++) {
    await line(`r${k}`, `r = ${R[k].toFixed(1)} m`, 190, T[k] + 1.2, "#4ecdc4", T[k] + 9.6);
    await line(`v${k}`, `V = k q / r\n  = ${vv[k].toFixed(1)} V`, 260, T[k] + 3.5, col[k], T[k] + 9.6);
  }
  await line("w1", "Red: high V\nblue: low V", 420, 3, "#c3a6ff", 9.6);
  await line("w2", "Twice as far:\nhalf the V", 420, 13.5, "#ffd166", 19.6);
  await line("w2b", "E = 224.8 N/C\nat this point", 500, 15.5, "#8ab4ff", 19.6);
  await line("w3", "Negative charge:\nV < 0, blue map", 420, 23.5, "#6aa8ff", 29.6);
  await line("w3b", "Rings: equal V", 500, 26, "#ffd166", 29.6);
  await line("d0", "Dipole:\n+1 nC and -1 nC", 190, T[3] + 1.2, "#4ecdc4", null);
  await line("d1", "At the midpoint\nV = 0 V", 280, T[3] + 3.5, "#c3a6ff", null);
  await line("d2", "+k q/r and\n-k q/r cancel", 380, T[3] + 6, "#ffd166", null);
  await line("d3", "Lines run from\n+ to -", 480, T[3] + 8, "#8ab4ff", null);
  await check("V at 0.1 m", "k*q/r", { k: K, q: Q, r: 0.1 }, V(0.1), 5e-3);
  await check("V at 0.2 m", "k*q/r", { k: K, q: Q, r: 0.2 }, V(0.2), 5e-3);
  await check("V at 0.3 m", "k*q/r", { k: K, q: Q, r: 0.3 }, V(0.3), 5e-3);
  await check("V at 0.1 m is 89.9 V", "k*q/r", { k: K, q: Q, r: 0.1 }, 89.9, 5e-3);
  await check("doubling r halves V", "(k*q/(2*r))/(k*q/r)", { k: K, q: Q, r: 0.1 }, 0.5);
  await check("V at 0.3 m, negative charge", "k*q/r", { k: K, q: -Q, r: 0.3 }, -V(0.3), 5e-3);
  await check("dipole midpoint V = 0", "k*q/r + k*(-q)/r", { k: K, q: Q, r: 0.12 }, 0, 5e-3);
  await caption("c1", "Potential V = k q / r is energy per charge. Red is high V near +1 nC.", 0.9, 5.5);
  await caption("c2", "At r = 0.1 m: V = 8.99e9 x 1e-9 / 0.1 = 89.9 V. Rings join equal V.", 5.5, 10.2);
  await caption("c3", "At r = 0.2 m, twice as far: V = 44.9 V, half as much.", 11, 20.2);
  await caption("c4", "Now -1 nC at r = 0.3 m: V = -30.0 V. Negative charge, blue map.", 21, 30.4);
  await caption("c5", "A +1 nC and a -1 nC together: the potentials cancel at the midpoint, V = 0 V.", 31.6, 40.6);
});
