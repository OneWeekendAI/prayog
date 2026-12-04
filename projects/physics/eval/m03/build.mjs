// Eval m03: Gauss and Laplace. phys_field one charge (potential map + field lines + probe), 1 nC at 0.1 m = 89.9 V, probe at 0.2 m, then 2 nC + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m03", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Gauss and Laplace", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "Gauss and Laplace: V = kq/r", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 8.4, y_axis: false, scale_bar: false, axis_labels: false, ground: false, rect: [20, 70, 1260, 650], start: 0 });
  await call("object_set", { id: "world", fields: { label: "Field world", show_x_axis: false } });
  const D = 8, T = [0, 0, 0];
  const runs = [
    { q: 1, probe: [9, 4.2] },
    { q: 1, probe: [10, 4.2] },
    { q: 2, probe: [9, 4.2] },
  ];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_field", {
      id: "f" + i, charges: [{ x: 8, y: 4.2, q: runs[i].q }], arrows: false, lines: true, lines_per_charge: i === 2 ? 24 : 12,
      potential: true, probe: runs[i].probe, scale: 0.1, size: [15.6, 6.8], duration: D, fade_out: i < 2, start: i === 0 ? 0 : T[i],
    });
    if (i < 2) T[i + 1] = r.data.end - 0.4;
    const t0 = i === 0 ? 0 : T[i], rr = runs[i].probe[0] - 8;
    await call("object_set", { id: `f${i}_e`, fields: { size: 32, at: ["0.152381", "8.12"] } });
    await call("object_set", { id: `f${i}_v`, fields: { size: 32, at: ["0.152381", "7.55"] } });
    await call("object_set", { id: `f${i}_cq0`, fields: { size: 30, at: ["8", "3.55"] } });
    await call("shape_circle", { id: `gs${i}`, center: [8, 4.2], radius: rr, space: "world", style: { color: "#ffd166", width: 4 } });
    await call("anim_draw", { target: `gs${i}`, start: t0 + 1, duration: 1.6 });
    await call("anim_scale", { target: `gs${i}`, factor: rr > 1.5 ? 1.5 : 2.6, start: t0 + 2.4, duration: 4.5, ease: "linear" });
    await call("text_add", { id: `gf${i}`, text: `Gauss surface: flux = q/eps0 = ${runs[i].q * 113} N m^2/C`, space: "world", at: [8, 0.3], size: 32, style: { color: "#ffd166" } });
    await call("anim_fade_in", { target: `gf${i}`, start: t0 + 1.6, duration: 0.5 });
    if (i < 2) for (const id of [`gs${i}`, `gf${i}`]) await call("anim_fade_out", { target: id, start: r.data.fade_out_at, duration: 0.4 });
    if (i === 2) {
      await call("object_set", { id: "f2_e", fields: { color: "#ffd166" } });
      await call("object_set", { id: "f2_v", fields: { color: "#06d6a0" } });
    }
    o.push(r.data);
    log(JSON.stringify(r.data).slice(0, 500));
  }
  const p = o.map((x) => x.probe);
  await check("V = kq/r, 1 nC at 0.1 m", "k*q/r", { k: 8.99e9, q: 1e-9, r: 0.1 }, p[0].v_volts, 5e-3);
  await check("E = kq/r^2, 1 nC at 0.1 m", "k*q/r^2", { k: 8.99e9, q: 1e-9, r: 0.1 }, p[0].e_n_per_c, 5e-3);
  await check("r doubled to 0.2 m: V = 44.95 V", "k*q/r", { k: 8.99e9, q: 1e-9, r: 0.2 }, p[1].v_volts, 5e-3);
  await check("q doubled to 2 nC: V = 179.8 V", "k*q/r", { k: 8.99e9, q: 2e-9, r: 0.1 }, p[2].v_volts, 5e-3);
  await check("Laplace: V'' + 2V'/r = 0 for V = kq/r", "2*k*q/r^3 + 2*(-k*q/r^2)/r", { k: 8.99e9, q: 1e-9, r: 0.1 }, 0, 1e-6);
  await check("Gauss flux q/eps0, 1 nC", "q/e0", { q: 1e-9, e0: 8.854e-12 }, 112.94, 5e-3);
  await caption("c1", "1 nC: V = kq/r = 89.9 V at r = 0.1 m. All lines leave it.", 0.9, 5.2);
  await caption("c2", "Gauss: flux through any closed surface = q/eps0.", 5.2, 8.6);
  await caption("c3", "Twice as far, r = 0.2 m: V = 44.9 V. Laplace: V'' + 2V'/r = 0.", T[1] + 0.9, T[1] + 8.3);
  await caption("c4", "Double it: q = 2 nC gives 180 V at 0.1 m, and flux 226 N m^2/C.", T[2] + 0.9, T[2] + 8.3);
});
