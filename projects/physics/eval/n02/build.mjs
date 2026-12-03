// Eval n02 (Level 1): Light travels in straight lines: shadows (phys_rays shadow mode, twice).
// Numbers: block 0.5 m tall; source-block 2 m, source-screen 6 m: shadow = 0.5 * 3 / 1 = 1.5 m; block moved to 4 m: 0.75 m (cas-checked).
import { lesson } from "../../lib.mjs";

const h = 0.5, D = 6;
await lesson("eval/n02", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Light and shadows", aspect: "16:9", audience: "primary" });
  await call("text_title", { id: "title", text: "Light travels in straight lines", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0.2, x_max: 8.0, y_min: 2.0, y_max: 4.0, rect: [30, 80, 1220, 560], axis_labels: false, axes: false, y_axis: false, ground: false, scale_bar: false, start: 0 });
  const a = await call("phys_rays", { id: "s1", mode: "shadow", source: [0.5, 3], block: [2.5, 2.75, 3.25], screen_x: 6.5, duration: 6.3, hold: 1.0, fade_out: false, start: 0 });
  log(JSON.stringify(a.data ?? a).slice(0, 500));
  const e1 = a.data.end;
  for (const q of a.created || []) if (!/_(source|screen)(_lbl)?$/.test(q)) await call("anim_fade_out", { target: q, start: e1, duration: 0.05 });
  const b = await call("phys_rays", { id: "s2", mode: "shadow", source: [0.5, 3], block: [4.5, 2.75, 3.25], screen_x: 6.5, duration: 4.5, hold: 0.3, start: e1 - 0.8 });
  await call("object_delete", { ids: ["s2_source", "s2_screen", "s2_source_lbl", "s2_screen_lbl"] });
  log(JSON.stringify(b.data ?? b).slice(0, 500));
  const s1 = a.data.shadow_height, s2 = b.data.shadow_height;
  await check("shadow 1: h D / d", "h*D/d", { h, D, d: 2 }, 1.5);
  await check("shadow 2: h D / d", "h*D/d", { h, D, d: 4 }, 0.75);
  await check("tool shadow 1", "h*D/d", { h, D, d: 2 }, s1);
  await check("tool shadow 2", "h*D/d", { h, D, d: 4 }, s2);
  await caption("c1", "A lamp sends light in straight lines.", 0.3, 3.0);
  await caption("c2", "A block stops rays: a shadow forms.", 3.0, 5.3);
  await caption("c3", "Block 0.5 m tall: shadow 1.5 m tall.", 5.3, e1);
  await caption("c4", "Block farther away: shadow only 0.75 m.", b.data.start + 0.9, b.data.end);
});
