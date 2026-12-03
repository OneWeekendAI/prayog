// Eval n01 (Level 1): Why do things fall? A ball dropped from 45 m (phys_projectile vertical-drop mode).
// Numbers: g = 9.8 m/s^2; fallen distance d = g t^2 / 2 = 4.9, 19.6, 44.1 m at 1, 2, 3 s (cas-checked).
import { lesson } from "../../lib.mjs";

const g = 9.8, H = 45, S = 5, T0 = 0; // m/s^2, drop height (m), playback s per physical s, reveal time of ball (s)
const F0 = T0 + 0.6; // fall starts
await lesson("eval/n01", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Why do things fall?", aspect: "16:9", audience: "primary" });
  await call("text_title", { id: "title", text: "Why do things fall?", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 26, y_max: 50, g, y_axis: true, axes: false, scale_bar: false, axis_labels: true, rect: [60, 90, 780, 450], start: 0 });
  const p = await call("phys_projectile", { id: "ball", speed: 0.01, angle: -90, height: H, x0: 6, g, time_scale: S, size: 3, markers: false, trail: true, start: T0 });
  log(JSON.stringify(p.data ?? p).slice(0, 300));
  const end = p.data.end;
  await call("text_value", { id: "ro", template: "t = {ball_t:.1f} s\nv = {g*ball_t:.1f} m/s", at: [1100, 250], size: 46, align: "center", reveal: false });
  await call("anim_fade_in", { target: "ro", start: 0, duration: 0 });
  const d = [1, 2, 3].map((t) => g * t * t / 2);
  for (const t of [1, 2, 3]) await check(`d at ${t} s`, "g*t^2/2", { g, t }, d[t - 1]);
  await check("v at 3 s", "g*t", { g, t: 3 }, 29.4);
  for (let i = 0; i < 3; i++) {
    const t = i + 1, y = H - d[i], at = F0 + S * t;
    await call("shape_segment", { id: `m${t}`, from: [1, y], to: [17.5, y], space: "world", style: { color: "accent", width: 3, dash: "dashed" }, reveal: false });
    await call("text_add", { id: `ml${t}`, text: `${t} s: fell ${d[i].toFixed(1)} m`, space: "world", at: [18, y + (i === 2 ? 3 : 0)], size: 32, align: "left" });
    await call("anim_fade_in", { target: `m${t}`, start: at - 0.2, duration: 0.3 });
    await call("anim_fade_in", { target: `ml${t}`, start: at - 0.2, duration: 0.3 });
  }
  await call("text_add", { id: "gtxt", text: "Gravity: g = 9.8 m/s²", at: [1100, 400], size: 34, align: "center", reveal: false });
  await call("anim_fade_in", { target: "gtxt", start: 0, duration: 0 });
  await caption("c1", "A ball in the air falls down. Why?", 0.3, 2.3);
  await caption("c2", "The Earth pulls it down. We call that gravity.", 2.3, F0 + S - 0.3);
  await caption("c3", "After 1 second it has fallen 4.9 metres.", F0 + S - 0.1, F0 + 2 * S - 0.3);
  await caption("c4", "After 2 seconds: 19.6 metres. It keeps speeding up.", F0 + 2 * S - 0.1, F0 + 3 * S - 0.3);
  await caption("c5", "After 3 seconds: 44.1 metres. Gravity: 9.8 m/s² per second.", F0 + 3 * S - 0.1, end + 2);
});
