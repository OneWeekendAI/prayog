// Eval n05: refraction and Snell's law. Composed from phys_world + phys_rays (air to glass at 30/45/60 deg, then glass to air past the critical angle) + captions.
import { lesson } from "../../lib.mjs";

const n = 1.5;
const rr = (i) => Math.asin(Math.sin((i * Math.PI) / 180) / n) * (180 / Math.PI);
const crit = Math.asin(1 / n) * (180 / Math.PI);
await lesson("eval/n05", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Refraction and Snell's law", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Refraction: Snell's law", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -6, x_max: 6, y_min: -3.2, y_max: 3.2, y_axis: false, scale_bar: false, axis_labels: false, rect: [30, 85, 1220, 575], start: 0 });
  const data = [];
  const T = [0, 6, 12];
  const A = [30, 45, 60];
  let nextStart;
  for (let k = 0; k < 3; k++) {
    const o = await call("phys_rays", { id: "a" + A[k], mode: "refraction", n1: 1, n2: n, angle: A[k], size: 3.0, duration: 4, hold: 1.0, fade_out: true, start: nextStart });
    nextStart = o.data.fade_out_at + 0.45;
    data.push(o.data);
    log(`i=${A[k]} r=${o.data.r}`);
  }
  const tc = await call("phys_rays", { id: "tir", mode: "refraction", n1: n, n2: 1, angle: 50, size: 3.0, duration: 4, hold: 1, fade_out: false, start: nextStart });
  log(`tir=${tc.data.tir} crit=${tc.data.critical_angle_deg}`);
  await check("r at 30 deg", "asin(sin(i*pi/180)/n)*180/pi", { i: 30, n }, data[0].r, 5e-3);
  await check("r at 45 deg", "asin(sin(i*pi/180)/n)*180/pi", { i: 45, n }, data[1].r, 5e-3);
  await check("r at 60 deg", "asin(sin(i*pi/180)/n)*180/pi", { i: 60, n }, data[2].r, 5e-3);
  await check("critical angle", "asin(1/n)*180/pi", { n }, tc.data.critical_angle_deg, 5e-3);
  const w = (o, a, b) => [o.start + 0.9, o.end + (b ?? 0)];
  const cs = [`Air to glass (n = ${n}): i = 30 deg bends to r = ${rr(30).toFixed(1)} deg.`, `i = 45 deg gives r = ${rr(45).toFixed(1)} deg. Light bends toward the normal.`, `i = 60 deg gives r = ${rr(60).toFixed(1)} deg. Snell: sin i = ${n} sin r.`];
  for (let k = 0; k < 3; k++) { const o = data[k]; await caption("c" + (k + 1), cs[k], o.start + 0.9, o.end - 0.1); log(`run ${k}: ${o.start} ${o.end}`); }
  await caption("c4", `Glass to air: past ${crit.toFixed(1)} deg all light reflects. At i = 50 deg, no light leaves.`, tc.data.start + 0.9, tc.data.end);
});
