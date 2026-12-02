// Eval n02 (Level 1): Light travels in straight lines: shadows (phys_rays shadow mode, twice).
// Numbers: block 0.5 m tall; source-block 2 m, source-screen 6 m: shadow = 0.5 * 3 / 1 = 1.5 m; block moved to 4 m: 0.75 m (cas-checked).
import { lesson } from "../../lib.mjs";

const h = 0.5, D = 6;
await lesson("eval/n02", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Light and shadows", aspect: "16:9", audience: "primary" });
  await call("text_title", { id: "title", text: "Light travels in straight lines", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 8.7, y_min: 1.5, y_max: 4.5, rect: [60, 90, 1160, 480], axis_labels: true, y_axis: false, ground: false, scale_bar: false, start: 0 });
  const a = await call("phys_rays", { id: "s1", mode: "shadow", source: [0.5, 3], block: [2.5, 2.75, 3.25], screen_x: 6.5, duration: 9, start: 0 });
  log(JSON.stringify(a.data ?? a).slice(0, 500));
  const e1 = a.data.end;
  const b = await call("phys_rays", { id: "s2", mode: "shadow", source: [0.5, 3], block: [4.5, 2.75, 3.25], screen_x: 6.5, duration: 9, start: e1 + 3.8 });
  log(JSON.stringify(b.data ?? b).slice(0, 500));
  const s1 = a.data.shadow_height, s2 = b.data.shadow_height;
  await check("shadow 1: h D / d", "h*D/d", { h, D, d: 2 }, 1.5);
  await check("shadow 2: h D / d", "h*D/d", { h, D, d: 4 }, 0.75);
  await check("tool shadow 1", "h*D/d", { h, D, d: 2 }, s1);
  await check("tool shadow 2", "h*D/d", { h, D, d: 4 }, s2);
    for (const id of ["block", "screen", "source", "source_lbl", "block_lbl", "screen_lbl", "ray_up1", "ray_up2", "ray_down1", "ray_down2", "shadow_region", "shadow", "shadow_lbl"])
    await call("anim_fade_out", { target: `s1_${id}`, start: e1 + 3.2, duration: 0.45 });
  await caption("c1", "A small lamp sends light out in straight lines.", 0.5, 5);
  await caption("c2", "A block stops the rays. Behind it is a shadow.", 5, 8.5);
  await caption("c3", "The block is 0.5 m tall. The shadow is 1.5 m tall.", e1 - 1, e1 + 3.1);
  await caption("c4", "Block farther from the lamp: shadow only 0.75 m.", e1 + 4, b.data.end + 3);
});
