// m02: Ratio and percentages (30% of 80, bar model), middle school, built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/m02");
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { whole: "#58c4dd", part: "#ffd166", good: "#81c784", muted: "#c9ced6", warn: "#ff8a65" };
const X0 = 140, SEG = 100, Y0 = 330, H = 90, N = 10;

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });

  // ---- 1. CAS checks on every claimed number/step
  const eqv = async (a, b) => { const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`); };
  const ev = async (e) => Number(await call("cas", { op: "evaluate", expr: e, vars: { x: 0 } })); // WORKAROUND 1: evaluate demands vars even for constants
  await eqv("30/100", "3/10");
  assert.equal(await ev("80/10"), 8);
  assert.equal(await ev("3*8"), 24);
  assert.equal(await ev("30/100*80"), 24);
  await eqv("30/100*80", "3*(80/10)");
  await eqv("24/80", "3/10");
  assert.equal(await ev("24/80*100"), 30); // reverse check: 24 is 30% of 80
  log("cas ok: 30/100=3/10, 80/10=8, 3*8=24, 30%*80=24, 24/80=30%");

  // ---- 2. title + first beat (storyboard, recap off)
  await call("lesson_storyboard", {
    title: "Percent of a number: 30% of 80",
    recap: false,
    beats: [{
      title: "What percent means",
      caption: "Percent means out of 100. So 30% is 30 out of every 100, or 3 out of every 10.",
      steps: [
        { tool: "text_math", args: { id: "pc", tex: `\\color{${HEX.part}}{30\\%} = \\frac{30}{100} = \\frac{3}{10}`, at: [640, 330], size: 72 } },
        { tool: "anim_write", args: { target: "pc", duration: 2 }, at: 0.3 },
      ],
    }],
  });

  // ---- 3. objects: the bar model
  for (let i = 0; i < N; i++) {
    await call("shape_rect", { id: `s${i}`, at: [X0 + i * SEG, Y0], width: SEG, height: H, anchor: "vertex:0", style: { color: HEX.whole, width: 3 } });
    await call("text_math", { id: `n${i}`, tex: "8", at: [X0 + i * SEG + SEG / 2, Y0 + H / 2 + 14], size: 44, color: HEX.muted });
  }
  for (let i = 0; i < 3; i++) {
    await call("shape_rect", { id: `f${i}`, at: [X0 + i * SEG, Y0], width: SEG, height: H, anchor: "vertex:0", style: { color: HEX.part, width: 3, fill: HEX.part, fill_opacity: 0.45 } });
  }
  await call("shape_brace", { id: "bTop", from: [X0, Y0 - 14], to: [X0 + N * SEG, Y0 - 14], side: "left", depth: 18, style: { color: HEX.whole, width: 3 } });
  await call("text_math", { id: "whole", tex: `\\color{${HEX.whole}}{\\text{whole} = 80}`, at: [640, 250], size: 48 });
  await call("text_math", { id: "div", tex: `80 \\div 10 = \\color{${HEX.muted}}{8}`, at: [640, 170], size: 52 });
  await call("shape_brace", { id: "bLow", from: [X0, Y0 + H + 14], to: [X0 + 3 * SEG, Y0 + H + 14], side: "right", depth: 18, style: { color: HEX.part, width: 3 } });
  await call("text_math", { id: "p30", tex: `\\color{${HEX.part}}{3 \\text{ parts} = 30\\%}`, at: [X0 + 150, Y0 + H + 90], size: 40 });
  await call("text_math", { id: "calc", tex: `\\color{${HEX.part}}{3} \\times 8 = \\id{ans}{24}`, at: [840, Y0 + H + 95], size: 52 });
  await call("text_math", { id: "chk", tex: `\\frac{24}{80} = \\frac{3}{10} = \\color{${HEX.part}}{30\\%}`, at: [640, 540], size: 64 });
  await call("text_math", { id: "fin", tex: `\\color{${HEX.part}}{30\\%} \\text{ of } 80 = \\color{${HEX.good}}{24}`, at: [640, 540], size: 64 });

  // ---- 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const segs = [...Array(N).keys()];

  await beat("B2", "Draw a bar for the whole, 80, and cut it into 10 equal parts.", [
    fo("pc", 0),
    ...segs.map((i) => dr(`s${i}`, 0.5 + i * 0.12, 0.4)),
    dr("bTop", 1.8, 0.6), fi("whole", 2.2),
  ], { min_duration: 4.5 });
  await beat("B3", "Each part is 80 divided by 10, which is 8.", [
    fi("div", 0, 0.6), ...segs.map((i) => fi(`n${i}`, 0.5 + i * 0.1, 0.4)),
  ], { min_duration: 3.5 });
  await beat("B4", "30% is 3 of the 10 parts, so shade 3 parts.", [
    fo("div", 0), fo("whole", 0), fo("bTop", 0),
    ...[0, 1, 2].map((i) => fi(`f${i}`, 0.3 + i * 0.4, 0.5)),
    dr("bLow", 1.6, 0.6), fi("p30", 2.0),
  ], { min_duration: 4 });
  await beat("B5", "3 parts of 8 make 24. So 30% of 80 is 24.", [
    wr("calc", 0, 1.2),
    { tool: "anim_highlight", args: { target: "calc", parts: ["ans"], color: HEX.good, duration: 1 }, at: 1.4 },
    fo("p30", 2.6), fo("bLow", 2.6), fo("calc", 2.6),
    wr("fin", 3.0, 1.4),
  ], { min_duration: 5.5 });
  await beat("B6", "Check it: 24 out of 80 is 3 out of 10, the same ratio as 30%.", [
    fo("fin", 0),
    wr("chk", 0.6, 1.6),
  ], { min_duration: 6 });

  // ---- 5. quality loop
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
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ---- 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 16, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "m02" });
    copyFileSync(join(root, "web/src/scenes/m02.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/m02.json"));
    await call("export_vtt", { path: "exports/curriculum/m02.vtt" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/m02.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m02-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
