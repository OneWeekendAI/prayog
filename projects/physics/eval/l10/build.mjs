// Eval l10: rolling without slipping. Hoop, solid cylinder, solid sphere race side by side on three stacked, identical inclines (same start, one shared slow-motion factor); live v readouts + cas checks.
import { lesson } from "../../lib.mjs";

const g = 9.81;
const shapes = [["hoop", 1], ["cylinder", 0.5], ["sphere", 0.4]];
await lesson("eval/l10", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Rolling without slipping", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Rolling race: a = g sin(theta) / (1 + k)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  const RECT = [30, 70, 1220, 560], Y = 9.2;
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: Y, axes: false, scale_bar: false, rect: RECT, start: 0 });
  const L = 10, R = 0.3, th = 6, D = 8, dys = [4.7, 1.8, -1.1];
  const cols = ["#ff6b6b", "#ffd166", "#4ecdc4"];
  const tp = shapes.map((s) => Math.sqrt((2 * (L - 2.2 * R)) / ((g * Math.sin((th * Math.PI) / 180)) / (1 + s[1]))));
  const dur = tp.map((t) => (D * t) / tp[0]);
  const out = [];
  for (let i = 0; i < 3; i++) {
    const o = await call("phys_rotation", { id: shapes[i][0], mode: "rolling", shape: shapes[i][0], angle: th, length: L, radius: R, size: 0.78, trail: false, readouts: false, duration: dur[i], start: 0, at: [0, dys[i]] });
    out.push(o.data);
    log(shapes[i][0], JSON.stringify(o.data).slice(0, 200));
  }
  for (let i = 0; i < 3; i++) await check(`a for ${shapes[i][0]}`, "g*sin(th*pi/180)/(1+k)", { g, th, k: shapes[i][1] }, out[i].a, 5e-3);
  await check("solid cylinder = 2/3 g sin", "2/3*g*sin(th*pi/180)", { g, th }, out[1].a, 5e-3);
  const nm = ["hoop (k = 1)", "cylinder (k = 1/2)", "sphere (k = 2/5)"];
  for (let i = 0; i < 3; i++) {
    const a = out[i].a;
    const ypx = RECT[1] + (Y - (dys[i] + 1.26)) * (RECT[3] / Y) - 85;
    await call("text_add", { id: `lab${i}`, text: `${nm[i]}: a = ${a.toFixed(2)} m/s^2, v = {${a.toFixed(5)}*${shapes[i][0]}_t:.2f} m/s`, at: [1250, Math.round(ypx)], size: 24, align: "right", reveal: false, style: { color: cols[i] } });
    await call("anim_fade_in", { target: `lab${i}`, start: 0, duration: 0 });
  }
  await caption("c1", "Same start, same incline: smaller k wins. Sphere, cylinder, hoop.", 0.9, 0.8 + D - 0.2);
});
