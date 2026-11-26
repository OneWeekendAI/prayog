// m05: Area of a circle (sectors -> near-rectangle, pi r^2), middle school, built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/m05");
const sheetOnly = process.argv.slice(2).includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { A: "#58c4dd", B: "#ffd166", C: "#ff8a65", good: "#81c784", muted: "#c9ced6" };
const R = 3;

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "shape", "text", "layout", "group", "anim", "timeline", "math", "geometry", "recipes", "lesson", "output"] });

  // ---- 1. CAS checks
  const ev = async (e, x = 0) => Number(await call("cas", { op: "evaluate", expr: e, vars: { x } })); // WORKAROUND 1: evaluate demands vars even for constants
  const same = async (a, b) => { const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`); };
  await same("pi*r*r", "pi*r^2");            // width x height = pi r * r
  await same("(2*pi*r/2)*r", "pi*r^2");      // half the circumference times r
  await same("pi*3^2", "9*pi");
  assert.ok(Math.abs(await ev(`pi*${R}^2`) - 28.2743) < 1e-3);
  assert.ok(Math.abs(await ev(`pi*${R}*${R}`) - await ev(`pi*${R}^2`)) < 1e-9);
  log("cas ok: (2 pi r / 2) * r = pi r^2; r=3: 9 pi = 28.27");

  // ---- 2. build: recipe beat (cut circle, rearrange), then the formula and an example
  await call("lesson_storyboard", {
    title: "Area of a circle",
    recap: false,
    beats: [{
      title: "Cut and rearrange",
      caption: "Cut a circle into thin slices and rearrange them side by side: they form a near-rectangle.",
      recipe: { name: "area_of_circle", args: { color: HEX.A, accent: HEX.B, slices: 16, speed: 1.5 } },
    }],
  });

  await call("text_math", { id: "dims", tex: `\\text{width} = \\color{${HEX.A}}{\\pi r} \\qquad \\text{height} = \\color{${HEX.B}}{r}`, at: [640, 300], size: 64 });
  await call("text_math", { id: "area", tex: `A = \\color{${HEX.A}}{\\pi r} \\times \\color{${HEX.B}}{r} = \\color{${HEX.good}}{\\pi r^2}`, at: [640, 300], size: 80 });
  await call("text_math", { id: "ex", tex: `r = ${R} \\;\\Rightarrow\\; A = \\pi \\cdot ${R}^2 = \\color{${HEX.C}}{9\\pi \\approx 28.27}`, at: [640, 300], size: 64 });

  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  await beat("B2", "The rectangle is about pi r wide, half the circumference, and r tall.", [wr("dims", 0.3, 1.8)], { min_duration: 4 });
  await beat("B3", "Area is width times height, so the area of a circle is pi r squared.", [fo("dims", 0), wr("area", 0.6, 1.8)], { min_duration: 4 });
  await beat("B4", "Try a radius of 3: area is pi times 9, about 28.27 square units.", [fo("area", 0), wr("ex", 0.6, 1.8)], { min_duration: 5 });

  // ---- 3. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ---- 4. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 16, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "m05" });
    copyFileSync(join(root, "web/src/scenes/m05.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/m05.json"));
    await call("export_vtt", { path: "exports/curriculum/m05.vtt" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/m05.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m05-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
