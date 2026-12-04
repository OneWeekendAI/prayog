// Eval m05: EM wave. phys_wavefield plane wave (3 m wavelength: f = c/lambda = 100 MHz), then lambda = 1.5 m (double f) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m05", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "EM wave", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Light is an EM wave: c = f x wavelength", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 12, y_min: 0, y_max: 3.0, y_axis: false, scale_bar: false, axes: false, ground: false, rect: [30, 232, 1220, 420], start: 0 });
  const a = await call("phys_wavefield", { id: "wa", mode: "plane", wavelength: 3, angle: 0, grid: [40, 20], color: "#e07a6a", gain: 0.75, time_range: [0, 3], duration: 14, fade_out: false, start: 0 });
  log(JSON.stringify(a.data).slice(0, 500));
  const dur = a.data.end ?? 14;
  const T2 = dur;
  const b = await call("phys_wavefield", { id: "wb", mode: "plane", wavelength: 1.5, angle: 0, grid: [40, 20], color: "#e07a6a", gain: 0.75, time_range: [0, 3], duration: 14, fade_out: false, start: T2 });
  log(JSON.stringify(b.data).slice(0, 500));
    const beats = [
    { k: "a", from: 0, to: dur, w: 3, f: "100", len: 305 },
    { k: "b", from: T2, to: T2 + 14, w: 1.5, f: "200", len: 152 },
  ];
  for (const b of beats) {
    const rows = [`wavelength = ${b.w} m`, `f = c / wavelength = $${b.f}$ MHz`, "c = 3.00e8 m/s"];
    const ids = [];
    for (let i = 0; i < 3; i++) {
      const id = `ro_${b.k}${i}`;
      await call("text_add", { id, text: rows[i], at: [640, 92 + 34 * i], size: 30 });
      ids.push(id);
    }
    await call("shape_arrow", { id: `wl_${b.k}`, from: [260, 205], to: [260 + b.len, 205], double: true });
    await call("text_add", { id: `wlt_${b.k}`, text: `one wavelength = ${b.w} m`, at: [260 + b.len + 20, 213], size: 26, align: "left" });
    ids.push(`wl_${b.k}`, `wlt_${b.k}`);
    for (const id of ids) {
      await call("anim_fade_in", { target: id, start: b.from, duration: b.from === 0 ? 0 : 0.05 });
      if (b.k === "a") await call("anim_fade_out", { target: id, start: b.to - 0.05, duration: 0.05 });
    }
  }
  for (const [k, w, p, from, to] of [["a", 3, "wa_p", 0, dur], ["b", 1.5, "wb_p", T2, T2 + 14]]) {
    await call("graph_function", { id: `ef_${k}`, on: "world", expr: `1.5+1.1*cos(${p}-2*pi*x/${w})`, x_range: [0.36, 11.64], style: { color: "#ffffff", width: 5 }, reveal: false });
    await call("anim_fade_in", { target: `ef_${k}`, start: from, duration: from === 0 ? 0 : 0.05 });
    if (k === "a") await call("anim_fade_out", { target: `ef_${k}`, start: to - 0.05, duration: 0.05 });
  }
  const c = 299792458;
  await check("c = 1/sqrt(mu0 eps0)", "1/sqrt(m0*e0)", { m0: 1.25663706212e-6, e0: 8.8541878128e-12 }, c, 1e-4);
  await check("f = c / 3 m (MHz)", "c/l/1000000", { c, l: 3 }, 99.93, 2e-3);
  await check("f = c / 1.5 m (MHz)", "c/l/1000000", { c, l: 1.5 }, 199.86, 2e-3);
  await check("half wavelength, double f", "2*f", { f: 99.93 }, 199.86, 2e-3);
  await caption("c1", "An electromagnetic wave travels at c = 1 / sqrt(mu0 eps0) = 3.00e8 m/s.", 0.8, 6);
  await caption("c2", "White curve = E field; red and blue are its sign. Crest to crest is 3 m.", 6, 10.5);
  await caption("c3", "wavelength = 3 m: f = c / wavelength = 3.00e8 / 3 = about 100 MHz.", 10.5, dur);
  await caption("c4", "Double it: wavelength = 1.5 m, so f = 3.00e8 / 1.5 = about 200 MHz.", T2 + 0.8, T2 + 7);
  await caption("c5", "Shorter wave, higher frequency: c stays the same.", T2 + 7, T2 + 14);
});
