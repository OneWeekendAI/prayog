// V2c: build projects/maths/v2c-icons-lesson/scene.json (compound interest, 4 Iconify libraries + one SVG file) ONLY through MCP tools,
// then export MP4 + GIF + contact sheet into exports/v2c/. Needs the network for icon_add by name (cached under .cache/icons).
// Usage: node scripts/v2c-lesson.mjs [--no-export]
import { start, root } from "./v1c-mcp.mjs";
import { mkdirSync } from "node:fs";
const noExport = process.argv.includes("--no-export");
const m = await start();
const c = (n, a) => m.call(n, a);
await c("scene_new", {});
await c("scene_settings", { title: "Compound interest: money grows", duration: 30, background: "#0f1117" });
await c("text_title", { id: "title", text: "Compound interest: money grows", reveal: false });
await c("anim_draw", { target: "title", start: 0.2, duration: 1.0 });

const cap = async (id, text, t0, t1) => {
  await c("text_caption", { id, text });
  await c("anim_fade_in", { target: id, start: t0, duration: 0.5 });
  await c("anim_fade_out", { target: id, start: t1, duration: 0.5 });
};
// search real names first (live) so the lesson uses what Iconify really offers
const find = async (q, prefix) => (await c("icon_search", { query: q, prefix, limit: 5 })).data.icons;
for (const [q, p] of [["bank", "mdi"], ["savings", "material-symbols"], ["percent", "lucide"], ["clock", "lucide"], ["sprout", "lucide"], ["chart-line", "tabler"]]) console.log("search", q, (await find(q, p)).slice(0, 3).join(" "));

// A. bank + coin from an SVG file
await c("icon_add", { id: "bank", name: "mdi:bank", at: [170, 210], size: 130, style: { color: "#60a5fa", preset: "raised", gradient: { kind: "linear", angle: 90, stops: ["#93c5fd", "#1d4ed8"] } } });
await c("icon_add", { id: "coin", file: "projects/maths/v2c-icons-lesson/coin.svg", at: [420, 210], size: 90, style: { preset: "soft" } });
await c("anim_draw", { target: "bank", start: 1.3, duration: 1.6 });
await c("anim_draw", { target: "coin", start: 2.0, duration: 1.2 });
await c("anim_move", { target: "coin", to: [170, 215], start: 3.6, duration: 1.0 });
await c("anim_fade_out", { target: "coin", start: 4.6, duration: 0.4 });
await c("anim_pulse", { target: "bank", start: 4.8, duration: 0.6 });
await cap("cap1", "Put money in a bank and it earns interest.", 1.5, 5.5);

// B. three ingredients
const items = [["pot", "material-symbols:savings", 110, "start money P", "#f5b700"], ["rate", "lucide:percent", 270, "rate r = 10%", "#34d399"], ["time", "lucide:clock", 430, "years t", "#c084fc"]];
let t = 6.0;
for (const [id, name, x, label, col] of items) {
  await c("icon_add", { id, name, at: [x, 340], size: 84, style: { color: col, preset: "raised" } });
  await c("text_add", { id: id + "_l", text: label, at: [x, 410], size: 22, align: "center", style: { color: "#e8eaed" } });
  await c("anim_draw", { target: id, start: t, duration: 1.2 });
  await c("anim_fade_in", { target: id + "_l", start: t + 0.8, duration: 0.5 });
  t += 1.4;
}
await cap("cap2", "Three things matter: the amount, the rate and the time.", 6.0, 11.0);

// C. formula
await c("text_math", { id: "formula", tex: "A=P\\,(1+r)^{t}", at: [270, 520], size: 48, align: "center" });
await c("anim_draw", { target: "formula", start: 11.5, duration: 1.4 });
await cap("cap3", "Together they give the amount after t years.", 11.5, 15.0);

// D. graph + growing sprout
await c("var_add", { name: "yr", value: 0 });
await c("layout_axes", { id: "ax", rect: [640, 140, 580, 400], x_range: [0, 20, 5], y_range: [0, 7000, 1000], style: { color: "#9aa0a6" } });
await c("anim_draw", { target: "ax", start: 14.5, duration: 1.2 });
await c("graph_function", { id: "simple", on: "ax", expr: "1000+100*x", x_range: [0, "yr"], style: { color: "#9aa0a6", width: 3, dash: [10, 8] } });
await c("graph_function", { id: "comp", on: "ax", expr: "1000*1.1^x", x_range: [0, "yr"], style: { color: "#34d399", width: 5 } });
await c("anim_draw", { target: "simple", start: 15.5, duration: 0.2 });
await c("anim_draw", { target: "comp", start: 15.5, duration: 0.2 });
await c("icon_add", { id: "sprout", name: "lucide:sprout", at: ["640+620*yr/20", "540-390*(1000*1.1^yr)/7000-30"], size: "34+2.2*yr", style: { color: "#34d399", preset: "soft" } });
await c("anim_fade_in", { target: "sprout", start: 15.5, duration: 0.4 });
await c("anim_tween_var", { var: "yr", to: 20, start: 16, duration: 10, ease: "linear" });
await cap("cap4", "Simple interest climbs in a straight line.", 15.6, 19.5);
await cap("cap5", "Compound interest earns interest on interest, so it curves upward.", 19.7, 25.2);

// E. result
await c("text_value", { id: "result", template: "After {yr:.0f} years: {1000*1.1^yr:.0f}", at: [270, 600], size: 34, align: "center", style: { color: "#e8eaed" } });
await c("anim_fade_in", { target: "result", start: 16, duration: 0.5 });
await c("icon_add", { id: "chart", name: "tabler:chart-line", at: [1130, 190], size: 70, style: { color: "#9aa0a6", preset: "soft" } });
await c("anim_draw", { target: "chart", start: 24.5, duration: 1.0 });
await c("anim_recolor", { target: "sprout", to: "#f5b700", start: 26.2, duration: 1.0 });
await c("anim_recolor", { target: "chart", to: "#f5b700", start: 26.2, duration: 1.0 });
await c("anim_style", { target: "sprout", prop: "extrude.depth", from: 0, to: 14, start: 26.2, duration: 1.0 });
await c("anim_pulse", { target: "sprout", start: 27.2, duration: 0.6 });
await cap("cap6", "In 20 years, 1000 grows to about 6700.", 26.0, 29.4);

const fix = await c("lesson_autofix", {});
console.log("autofix:", fix.summary);
const lint = await c("lint_scene", {});
console.log("lint clean:", lint.data.clean, lint.data.clean ? "" : JSON.stringify(lint.data.issues).slice(0, 1500));
mkdirSync(`${root}/projects/maths/v2c-icons-lesson`, { recursive: true });
await c("scene_save", { path: "projects/maths/v2c-icons-lesson/scene.json" });
if (!noExport) {
  mkdirSync(`${root}/exports/v2c`, { recursive: true });
  console.log("sheet", JSON.stringify(await c("export_contact_sheet", { frames: 20, width: 2000, path: "exports/v2c/v2c-sheet.png" })).slice(0, 160));
  console.log("mp4", JSON.stringify(await c("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/v2c/v2c.mp4" })).slice(0, 200));
  console.log("gif", JSON.stringify(await c("export_video", { format: "gif", width: 640, fps: 12, path: "exports/v2c/v2c.gif" })).slice(0, 200));
}
m.close();
