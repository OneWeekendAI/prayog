// Eval m02: double pendulum chaos. phys_coupled double_pendulum: two runs 0.001 rad apart (L = 1 m), a small-angle run, and a bigger drop + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m02", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Double pendulum", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "Double pendulum: chaos", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 8.4, y_axis: false, scale_bar: false, axis_labels: false, ground: false, start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  const D = 8, T = [0, 0, 0];
  const specs = [
    { theta1: 114.6, theta2: 114.6, delta: 0.001 },
    { theta1: 5.7, theta2: 5.7, delta: 0.001 },
    { theta1: 114.6, theta2: 114.6, delta: 0.002 },
  ];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_coupled", { id: "p" + i, mode: "double_pendulum", l1: 1, l2: 1, rect: [0.2, 0.2, 15.8, 7.7], trail: i === 0, duration: D, fade_out: i < 2, start: i === 0 ? 0 : T[i], ...specs[i] });
    if (i < 2) {
      T[i + 1] = r.data.chain_start;
      for (let k = 18; k < 24; k++) await call("anim_fade_out", { target: `p${i}_g_c${k}`, start: r.data.fade_out_at + 0.6, duration: 0.2 });
    }
    if (i === 2) T.end = r.data.end;
    o.push(r.data);
    log(JSON.stringify(r.data).slice(0, 500));
  }
  await check("energy drift below 0.5 percent", "1", {}, o[0].energy_drift < 0.005 ? 1 : 0, 1e-9);
  await check("big drop: difference grew 100x", "1", {}, o[0].divergence_ratio > 100 ? 1 : 0, 1e-9);
  await check("small drop stays regular (ratio below 5)", "1", {}, o[1].divergence_ratio < 5 ? 1 : 0, 1e-9);
  await check("small-angle period 2 pi sqrt(L/g) near 2.01 s", "2*pi*sqrt(L/g)", { L: 1, g: 9.81 }, 2.006, 5e-3);
  await check("delta doubled: 2 x 0.001 rad = 0.002 rad", "2*d", { d: 0.001 }, 0.002, 1e-9);
  await caption("c1", "Two pendulums, L = 1 m, 114.6 deg, 0.001 rad apart.", 0.9, 5.0);
  await caption("c2", "Tiny gaps grow: the paths split. Chaos.", 5.0, 8.6);
  await caption("c3", "Small start, 5.7 deg: both stay together. Energy E stays constant in every run.", T[1] + 0.9, T[1] + 7.8);
  await caption("c4", "Double it: gap 0.002 rad instead of 0.001 rad. The gap still grows to order 1 rad.", T[2] + 0.9, T[2] + 7.9);
});
