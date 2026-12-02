// Eval l10: rolling without slipping. Hoop, solid cylinder, solid sphere roll down a big 30 deg incline in turn (size 2.5, no dead tail); a scoreboard fills in after each run + cas checks.
import { lesson } from "../../lib.mjs";

const g = 9.81;
const shapes = [["hoop", 1], ["cylinder", 0.5], ["sphere", 0.4]];
await lesson("eval/l10", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Rolling without slipping", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Rolling down an incline: a = g sin(theta) / (1 + k)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 8.4, y_axis: false, scale_bar: false, axis_labels: false, rect: [30, 85, 1220, 575], start: 0 });
  const D = 10, T = [0, 11.2, 22.4];
  const out = [];
  for (let i = 0; i < 3; i++) {
    const o = await call("phys_rotation", { id: shapes[i][0], mode: "rolling", shape: shapes[i][0], angle: 30, length: 3.5, size: 2.5, energy: true, duration: D, fade_out: true, start: T[i] });
    out.push(o.data);
    const nt = o.data.trail_dots;
    for (let j = nt - 14; j < nt; j++) await call("anim_fade_out", { target: `${shapes[i][0]}_trail${j}`, start: T[i] + D + 1.65, duration: 0.3 });
    log(shapes[i][0], JSON.stringify(o.data).slice(0, 300));
  }
  for (let i = 0; i < 3; i++) await check(`a for ${shapes[i][0]}`, "g*sin(th*pi/180)/(1+k)", { g, th: 30, k: shapes[i][1] }, out[i].a, 5e-3);
  await check("solid cylinder = 2/3 g sin", "2/3*g*sin(th*pi/180)", { g, th: 30 }, out[1].a, 5e-3);
  const a = out.map((o) => o.a.toFixed(2));
  const rows = [["hoop (k = 1)", a[0], "#ff6b6b"], ["cylinder (k = 1/2)", a[1], "#ffd166"], ["sphere (k = 2/5)", a[2], "#4ecdc4"]];
  for (let i = 0; i < 3; i++) {
    await call("text_add", { id: `sb${i}`, text: `${rows[i][0]}: a = ${rows[i][1]} m/s^2`, at: [1255, 420 + 36 * i], size: 24, align: "right", reveal: false, style: { color: rows[i][2] } });
    await call("anim_fade_in", { target: `sb${i}`, start: T[i] + 9.6, duration: 0.4 });
  }
  await caption("c1", `Hoop, k = 1: a = g sin 30 / 2 = ${a[0]} m/s^2. Slowest.`, T[0] + 0.9, T[0] + 9.8);
  await caption("c2", `Solid cylinder, k = 1/2: a = 2/3 g sin 30 = ${a[1]} m/s^2.`, T[1] + 0.9, T[1] + 9.8);
  await caption("c3", `Solid sphere, k = 2/5: a = ${a[2]} m/s^2. Smaller k, bigger a: it wins.`, T[2] + 0.9, T[2] + 9.8);
});
