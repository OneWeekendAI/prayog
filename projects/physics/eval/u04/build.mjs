// u04: Kepler's laws. Part 1: recipe (ellipse, equal areas). Part 2: two nested orbits (a = 2, 3 m) at one scale plus a T^2 vs a^3 plot.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const GM = 4 * Math.PI ** 2;
await lesson("eval/u04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Kepler's laws", length: "35", audience: "university" }));
  await call("scene_new", { title: "Kepler's laws", aspect: "16:9", audience: "university" });
  const r = await call("recipe_kepler_orbit", { a: 2, e: 0.5, wedges: 3, gm: GM, id: "k1", title: "Kepler's laws: ellipse and equal areas", captions: false, duration: 14, fade_out: true });
  const d = r.data;
  log("recipe data: " + JSON.stringify(d).slice(0, 500));
  const s = d.end;
  await check("T^2 = 4 pi^2 a^3/GM (a=2)", "4*pi^2*a^3/GM", { a: 2, GM }, d.period ** 2, 5e-3);
  await check("T = 2 pi sqrt(a^3/GM) (a=2)", "2*pi*sqrt(a^3/GM)", { a: 2, GM }, d.period_kepler);
  await call("text_caption", { id: "c1", text: "Law 1: the planet moves on an ellipse with the Sun at one focus." });
  await call("anim_fade_in", { target: "c1", start: 0, duration: 0.01 });
  await call("anim_fade_out", { target: "c1", start: 4.6, duration: 0.4 });
  await caption("c2", "Law 2: equal times sweep equal areas, so it speeds up near the Sun.", 5.3, s - 0.6);

  // part 2: nested orbits, one scale, shared focus
  const ts = 2.4;
  await call("text_title", { id: "t2", text: "Kepler's third law: T² = 4π² a³ / (G M)", reveal: false });
  await call("anim_fade_in", { target: "t2", start: s, duration: 0.01 });
  await call("phys_world", { id: "w2", x_min: -5, x_max: 5, y_min: -3.2, y_max: 3.2, ground: false, scale_bar: false, axis_labels: false, rect: [30, 150, 790, 505], start: s - 0.3 });
  const orb = async (id, a, orbits, color) => {
    const o = await call("phys_orbit", { id, world: "w2", a, e: 0.5, gm: GM, orbits, time_scale: ts, sun: [0, 0], hide_axes: true, wedges: 0, marks: false, velocity_arrow: false, start: s - 0.3 });
    await call("style_set", { ids: [`${id}_path`, `${id}_trail`], style: { color } });
    const q = o.data;
    log(`${id}: ` + JSON.stringify(q).slice(0, 300));
    await check(`T^2 = 4 pi^2 a^3/GM (a=${a})`, "4*pi^2*a^3/GM", { a, GM }, q.period ** 2, 5e-3);
    await check(`T^2/a^3 = 4 pi^2/GM (a=${a})`, "4*pi^2/GM", { GM }, q.t2_over_a3, 5e-3);
    return q;
  };
  const p2 = await orb("o2", 2, 2, "#4fc3f7");
  const p3 = await orb("o3", 3, 1, "#ffb74d");
  await call("style_set", { ids: ["o2_shape"], style: { color: "#4fc3f7" } });
  await call("style_set", { ids: ["o3_shape"], style: { color: "#ffb74d" } });
  await call("style_set", { ids: ["o2_sun_lbl", "o2_info", "o3_info"], style: { opacity: 0 } });
  
  for (const [id, a, y, col] of [["lg2", 2, 135, "#4fc3f7"], ["lg3", 3, 168, "#ffb74d"]]) {
    await call("text_add", { id, text: `a = ${a} m: T = ${(a === 2 ? p2 : p3).period.toFixed(2)} s`, at: [300, y], max_width: 400, style: { color: col } });
    await call("anim_fade_in", { target: id, start: s - 0.2, duration: 0.5 });
  }
  await call("var_add", { name: "tp", value: 0 });
  await call("anim_tween_var", { var: "tp", from: 0, to: 15.5, start: s - 0.3, duration: 15.5, ease: "linear" });
  await call("text_value", { id: "ro2", template: "orbits: a = 2 m  {tp*2.4/2.8284:.1f}   a = 3 m  {tp*2.4/5.1962:.1f}", at: [415, 612], size: 28, align: "center", reveal: false });
  await call("anim_fade_in", { target: "ro2", start: s + 0.5, duration: 0.3 });
  // T^2 vs a^3 plot
  const x3 = (a) => a ** 3;
  await call("layout_axes", { id: "ax", x_range: [0, 30, 10], y_range: [0, 30, 10], rect: [880, 160, 340, 340], tick_format: "int" });
  await call("anim_fade_in", { target: "ax", start: s - 0.2, duration: 0.5 });
  await call("text_add", { id: "axx", text: "a³ (m³)", at: [1050, 560] });
  await call("text_add", { id: "axy", text: "T² (s²)", at: [905, 140] });
  await call("graph_function", { id: "gl", on: "ax", expr: "x", style: { color: "#bbbbbb", dash: true } });
  for (const t of ["axx", "axy", "gl"]) await call("anim_fade_in", { target: t, start: s - 0.2, duration: 0.5 });
  const t2a = p2.period ** 2, t2b = p3.period ** 2;
  const dot = async (id, a, t2, color, at) => {
    await call("shape_point", { id, at: [x3(a), t2], space: "ax", radius: 9, style: { color } });
    await call("anim_fade_in", { target: id, start: at, duration: 0.5 });
    await call("text_add", { id: id + "l", text: `a = ${a} m: T² = ${t2.toFixed(1)} s²` , at: [1050, a === 2 ? 605 : 640], max_width: 340, style: { color } });
    await call("anim_fade_in", { target: id + "l", start: at, duration: 0.5 });
  };
  await dot("d2", 2, t2a, "#4fc3f7", s + 6);
  await dot("d3", 3, t2b, "#ffb74d", s + 11);
  await caption("c3", `Bigger orbit, longer year: a = 3 m gives T = ${p3.period.toFixed(2)} s.`, s + 0.8, s + 7);
  await caption("c4", `T² / a³ = ${p3.t2_over_a3.toFixed(3)} s²/m³ for both: the points fall on one line.`, s + 7.3, s + 13.5);
});
