// Eval n12 (level 2): the lever and moments. phys_world + phys_lever twice (balanced 20 N at 0.5 m vs 10 N at 1.0 m, then the pivot moved) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/n12", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "The lever", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "The lever: moments", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_max: 16, y_max: 9, y_axis: false, axes: false, scale_bar: false, rect: [40, 90, 1200, 540], start: 0 });
  const a = await call("phys_lever", { id: "lv1", left: { force: 20, arm: 0.5 }, right: { force: 10, arm: 1 }, duration: 13, fade_out: true, rect: [1.2, 1.2, 14.8, 8.2], start: 0 });
  log(JSON.stringify(a.data).slice(0, 700));
  const T2 = a.data.fade_out_at + 0.2;
  // pivot moved toward the load: arms 0.25 m and 1.25 m, effort found by the tool
  const b = await call("phys_lever", { id: "lv2", left: { force: 20, arm: 0.25 }, right: { arm: 1.25 }, duration: 10, fade_out: false, rect: [1.2, 1.2, 14.8, 8.2], start: T2 });
  log(JSON.stringify(b.data).slice(0, 700));
  await check("left moment 20 x 0.5", "F*d", { F: 20, d: 0.5 }, a.data.moment_left);
  await check("right moment 10 x 1.0", "F*d", { F: 10, d: 1 }, a.data.moment_right);
  await check("mechanical advantage = arm_effort / arm_load", "d2/d1", { d1: 0.5, d2: 1 }, a.data.ma);
  await check("MA = load / effort", "W/E", { W: 20, E: 10 }, 2);
  await check("moved pivot: effort = 20 x 0.25 / 1.25", "W*d1/d2", { W: 20, d1: 0.25, d2: 1.25 }, b.data.effort);
  await check("moved pivot: MA = 1.25 / 0.25", "d2/d1", { d1: 0.25, d2: 1.25 }, b.data.ma);
  log("ends", a.data.end, b.data.end, "fo", a.data.fade_out_at, "T2", T2, "bstart", b.data.start, b.data.motion_starts);
  await caption("c1", "A lever turns on a pivot. Moment = force x distance.", 0.8, 5.9);
  await caption("c2", "Left 20 N x 0.5 m = 10 N m. Right 10 N x 1.0 m = 10 N m.", 6.0, 10.2);
  await caption("c3", "Equal moments: it balances. MA = 20 N / 10 N = 2.", 10.2, a.data.end);
  await caption("c4", "Move the pivot closer to the load: arms 0.25 m and 1.25 m.", T2, T2 + 4.8);
  await caption("c5", "Now 20 N x 0.25 m = 5 N m, so 4 N x 1.25 m balances it. MA = 5.", T2 + 5.0, b.data.end + 1.5);
});
