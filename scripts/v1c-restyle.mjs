// V1c: restyle COPIES of three curriculum-v3 lessons using only MCP tools (style_set, anim_style).
// Usage: node scripts/v1c-restyle.mjs [m06|m03|h02 ...]
import { start, root } from "./v1c-mcp.mjs";
import { mkdirSync } from "node:fs";
const LESSONS = {
  pythagoras: { src: "m06", styles: [
    [["p1", "p2", "p3", "p4"], "raised"],
    [["csq"], { gradient: { kind: "linear", angle: 60, stops: ["#3b82f6", "#1e3a8a"] }, shadow: { dx: 6, dy: 10, blur: 14, color: "#000000", opacity: 0.5 }, border: { color: "#93c5fd", width: 2 } }],
    [["asq", "bsq"], "extruded"],
    [["frame"], "soft"],
  ], anims: [
    ["p1", "extrude.depth", 0, 16, 34.0], ["p2", "extrude.depth", 0, 16, 34.2], ["p3", "extrude.depth", 0, 16, 34.4], ["p4", "extrude.depth", 0, 16, 34.6],
    ["p1", "shadow.blur", 4, 18, 34.0], ["p3", "shadow.blur", 4, 18, 34.4],
    ["asq", "extrude.depth", 4, 22, 50.5], ["bsq", "shadow.blur", 4, 20, 50.5],
  ]},
  balance: { src: "m03", styles: [
    [["bs_base", "bs_pillar", "bs_bar"], "extruded"],
    [["bs_Ldish", "bs_Rdish"], "raised"],
    [["bs_L0_b", "bs_L1_b", "bs_L2_b", "bs_R0_b", "bs_R1_b", "bs_R2_b", "bs_R3_b"], { preset: "raised", gradient: { kind: "radial", angle: 0, stops: ["#fde68a", "#f59e0b"] }, corner_radius: 6 }],
    [["fb_box"], { preset: "glass", border: { color: "#a5b4fc", width: 3 }, shadow: { dx: 0, dy: 12, blur: 20, color: "#000000", opacity: 0.45 } }],
  ], anims: [
    ["bs_L0_b", "extrude.depth", 0, 14, 3.2], ["bs_L0_b", "shadow.blur", 4, 16, 3.2],
    ["bs_R0_b", "extrude.depth", 0, 14, 3.5],
    ["fb_box", "extrude.depth", 0, 18, 33.0], ["fb_box", "shadow.blur", 6, 24, 33.0],
  ]},
  derivative: { src: "h02", styles: [
    [["tri", "rtri"], { preset: "raised", gradient: { kind: "linear", angle: 90, stops: ["#f59e0b", "#b45309"] } }],
    [["p1", "p2", "q1", "rp"], "soft"],
    [["f1", "f2", "rf"], { shadow: { dx: 2, dy: 4, blur: 6, color: "#000000", opacity: 0.5 } }],
  ], anims: [
    ["tri", "extrude.depth", 0, 12, 3.6], ["tri", "shadow.blur", 4, 14, 3.6],
    ["q1", "shadow.blur", 3, 14, 9.0], ["rtri", "extrude.depth", 0, 12, 14.5],
  ]},
};
const only = process.argv.slice(2);
const m = await start();
for (const [name, L] of Object.entries(LESSONS)) {
  if (only.length && !only.includes(L.src)) continue;
  console.log("==", name);
  await m.call("scene_open", { path: `projects/maths/curriculum-v3/${L.src}/scene.json` });
  for (const [ids, style] of L.styles) {
    const r = await m.raw("style_set", { ids, style });
    console.log(" style_set", ids.join(","), r.isError ? "ERR " + m.text(r) : "ok");
  }
  for (const [target, prop, from, to, start] of L.anims) {
    const r = await m.raw("anim_style", { target, prop, from, to, start, duration: 1.2 });
    console.log(" anim_style", target, prop, r.isError ? "ERR " + m.text(r) : "ok");
  }
  const fix = await m.call("lesson_autofix", {});
  console.log(" autofix:", fix.summary);
  const lint = await m.call("lint_scene", {});
  console.log(" lint clean:", lint.data.clean, lint.data.clean ? "" : JSON.stringify(lint.data.issues).slice(0, 800));
  mkdirSync(`${root}/projects/maths/v1c-${name}`, { recursive: true });
  mkdirSync(`${root}/exports/v1c`, { recursive: true });
  await m.call("scene_save", { path: `projects/maths/v1c-${name}/scene.json` });
  const sh = await m.call("export_contact_sheet", { frames: 12, width: 1800, path: `exports/v1c/${name}-sheet.png` });
  const v = await m.call("export_video", { format: "mp4", preset: "720p", fps: 30, path: `exports/v1c/${name}.mp4` });
  console.log(" video:", JSON.stringify(v).slice(0, 200));
}
m.close();
