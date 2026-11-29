// Eval h07: wave speed v = f * lambda. MCP tool calls only; phys_wave with duration.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const A = 0.8, lam = 4, f = 0.5, DUR = 26;
await lesson("eval/h07", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Wave speed v = f lambda", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Wave speed", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Wave speed: v = f λ" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_max: 12, y_min: -1.2, y_max: 1.75, rect: [50, 90, 1180, 450], y_axis: false, scale_bar: false, start: 0 });
  const p = await call("phys_wave", { id: "wv", mode: "travelling", amplitude: A, wavelength: lam, frequency: f, periods: 6, duration: DUR, marks: false, info: false, start: 0 });
  const d = p.data; log(JSON.stringify(d).slice(0, 700));
  const G = { color: "#81c784", width: 3 };
  const xa = "((1.2)+mod(1+(2)*wv_t-(1.2),4))";
  await call("shape_polyline", { id: "lam_br", space: "world", points: [[xa, "1.38"], [xa + "+4", "1.38"]], style: G, arrow: "both" });
  await call("text_add", { id: "lam_lbl", text: "λ = 4 m", space: "world", at: [xa + "+2", "1.58"], size: 26, align: "center", style: { color: "#81c784" } });
  await call("shape_polyline", { id: "amp_br", space: "world", points: [[xa, "0"], [xa, "0.8"]], style: G, arrow: "end" });
  await call("text_add", { id: "amp_lbl", text: "A = 0.8 m", space: "world", at: [xa, "1.0"], size: 26, align: "center", style: { color: "#81c784" } });
  for (const t of ["lam_br", "lam_lbl", "amp_br", "amp_lbl"]) await call("anim_fade_in", { target: t, start: 0, duration: 0 });
  await call("text_value", { id: "ro", template: `t = {${d.time}*1:.1f} s    periods elapsed = {${d.time}/${d.period}:.2f}\nparticle (x = 5 m): y = {${d.y_expr.replaceAll("x", "(5)")}:.2f} m`, at: [60, 590], size: 30, align: "left", reveal: false });
  await call("text_add", { id: "ro2", text: `λ = ${lam} m,  f = ${f} Hz,  v = f λ = ${f * lam} m/s`, at: [1220, 590], size: 30, align: "right", style: { color: "#ffd166" } });
  await call("anim_fade_in", { target: "ro", start: 0, duration: 0 });
  await call("anim_fade_in", { target: "ro2", start: 0, duration: 0 });
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  await check("v = f lambda", "f*lam", { f, lam }, d.speed);
  await check("T = 1/f", "1/f", { f }, d.period);
  await check("v = lambda / T", "lam/T", { lam, T: d.period }, d.speed);
  await check("omega = 2 pi f", "2*pi*f", { f }, d.omega);
  await check("k = 2 pi / lambda", "2*pi/lam", { lam }, d.wave_number);
  await check("particle max speed = A omega", "A*2*pi*f", { A, f }, d.particle_max_speed);
  const E = d.end;
  // static rulers: amplitude (left) and one wavelength (below the wave)
  await caption("c1", `A wave: wavelength λ = ${lam} m, frequency f = ${f} Hz, amplitude A = ${A} m.`, 0, 7);
  await caption("c2", `Watch one particle: it only moves up and down, once every T = 1/f = ${d.period} s.`, 7.2, 14);
  await caption("c3", `In one period the pattern moves one wavelength: v = λ/T = f λ.`, 14.2, 21);
  await caption("c4", `v = ${f} × ${lam} = ${d.speed} m/s. Doubling f halves λ at the same speed.`, 21.2, E);
});
