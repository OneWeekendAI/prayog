// Eval m04: double slit. phys_wavefield slits: animated waves, the intensity fringes, then slit separation doubled + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m04", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Double slit", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "Double slit: spacing = lambda L / d", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 8.4, rect: [40, 90, 1200, 540], y_axis: false, scale_bar: false, axis_labels: false, ground: false, start: 0 });
  await call("object_set", { id: "world", fields: { label: "Wave world", show_x_axis: false } });
  const D = 15, T = [0, 15, 30];
  const base = { mode: "slits", n_slits: 2, slit_width: 0.3, wavelength: 1.4, grid: [40, 20], size: [15.6, 8.0], gain: 2, barrier_x: 3 };
  const runs = [
    { slit_separation: 3, duration: D },
    { slit_separation: 3, intensity: true, duration: D },
    { slit_separation: 6, intensity: true, duration: D },
  ];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_wavefield", { id: "w" + i, ...base, ...runs[i], fade_out: i === 2, start: T[i] });
    o.push(r.data);
    log(JSON.stringify(r.data).slice(0, 600));
  }
  for (const i of [1, 2]) {
    const spc = o[i].fringe_spacing;
    await call("graph_parametric", { id: "fr" + i, on: "world", x: `15.9-1.6*cos(pi*(s-4.2)/${spc})^2`, y: "s", s_range: [0.3, 8.1], style: { color: "#ffe066", width: 5 }, reveal: false });
    await call("anim_fade_in", { target: "fr" + i, start: T[i], duration: 0.4 });
    if (i === 1) await call("anim_fade_out", { target: "fr" + i, start: T[2] - 0.4, duration: 0.4 });
  }
  const sp = o.map((x) => x.fringe_spacing);
  const L = o[0].screen_distance;
  await check("fringe spacing = lambda L / d (picture units)", "lam*L/d", { lam: 1.4, L, d: 3 }, sp[0], 5e-3);
  await check("real numbers: 500 nm, d = 0.1 mm, L = 1 m gives 5 mm", "lam*L/d*1000", { lam: 500e-9, L: 1, d: 1e-4 }, 5, 1e-6);
  await check("d doubled: spacing halves", "lam*L/d", { lam: 1.4, L, d: 6 }, sp[2], 5e-3);
  await check("d doubled: 500 nm, 0.2 mm, 1 m gives 2.5 mm", "lam*L/d*1000", { lam: 500e-9, L: 1, d: 2e-4 }, 2.5, 1e-6);
  await caption("c1", "Light of 500 nm hits two slits d = 0.1 mm apart. The waves overlap and interfere.", 0.9, 15.0);
  await caption("c2", "On a screen L = 1 m away the bright fringes are lambda L / d = 5 mm apart.", T[1] + 0.9, T[1] + 14.4);
  await caption("c3", "Double it: d = 0.2 mm halves the spacing to 2.5 mm.", T[2] + 0.9, T[2] + 14.4);
});
