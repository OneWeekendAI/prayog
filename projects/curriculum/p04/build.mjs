// p04: area and perimeter of rectangles and triangles, built only through lemma-mcp tool calls.
//   node projects/curriculum/p04/build.mjs [--sheet-only] [--no-video]
import { copyFileSync, writeFileSync, unlinkSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/p04");
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const wantVideo = !argv.includes("--no-video") && !sheetOnly;
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { a: "#58c4dd", acc: "#ffd166", good: "#81c784", warn: "#ff8a65", muted: "#c9ced6" };
const W = 4, H = 3, CELL = 80, X0 = 120, Y0 = 170;
const X1 = X0 + W * CELL, Y1 = Y0 + H * CELL;

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---- CAS: verify every number/equation step
  const ev = async (expr) => Number(await call("cas", { op: "evaluate", expr, vars: { x: 0 } })); // WORKAROUND 1: evaluate demands vars even for constants
  assert.equal(await ev("4*3"), 12);
  assert.equal(await ev("4+3+4+3"), 14);
  assert.equal(await ev("2*(4+3)"), 14);
  assert.equal(await ev("(1/2)*4*3"), 6);
  assert.equal(await ev("12/2"), 6);
  assert.equal(await ev("3+4+5"), 12);
  assert.equal(await ev("sqrt(3^2+4^2)"), 5);
  const eqv = String(await call("cas", { op: "equivalent", expr: "4*3 - 2*6", other: "0" }));
  log("cas equivalent sanity:", eqv);
  assert.ok(/true|equivalent|yes/i.test(eqv) && !/not/i.test(eqv));
  log("CAS: 4*3=12, 4+3+4+3=14=2(4+3), 1/2*4*3=6=12/2, 3+4+5=12, sqrt(9+16)=5");

  // ---- intro beat via storyboard (replaces scene)
  await call("lesson_storyboard", {
    title: "Area and perimeter",
    title_card: false,
    recap: false,
    beats: [{
      title: "Intro",
      caption: "Let's measure a rectangle and a triangle.",
      steps: [
        { tool: "text_math", args: { id: "ttl", tex: `\\color{${HEX.acc}}{\\text{Area}}\\ \\text{and}\\ \\color{${HEX.warn}}{\\text{perimeter}}`, at: [640, 330], size: 64 } },
        { tool: "anim_write", args: { target: "ttl", duration: 1.5 }, at: 0.2 },
      ],
    }],
  });

  // ---- objects
  await call("shape_rect", { id: "R", at: [(X0 + X1) / 2, (Y0 + Y1) / 2], width: W * CELL, height: H * CELL, style: { color: HEX.a, width: 5 } });
  const cells = [];
  for (let r = 0; r < H; r++) for (let k = 0; k < W; k++) {
    const id = `u${r}${k}`; cells.push(id);
    await call("shape_rect", { id, at: [X0 + CELL / 2 + k * CELL, Y0 + CELL / 2 + r * CELL], width: CELL, height: CELL, style: { color: HEX.a, width: 2, fill: HEX.a, fill_opacity: 0.3 } });
  }
  await call("text_math", { id: "lw", tex: "4", at: [(X0 + X1) / 2, Y1 + 38], size: 44, color: HEX.a });
  await call("text_math", { id: "lh", tex: "3", at: [X1 + 40, (Y0 + Y1) / 2], size: 44, color: HEX.a });
  await call("text_math", { id: "eqA", tex: `\\color{${HEX.acc}}{A} = 4 \\times 3 = \\color{${HEX.acc}}{12}`, at: [900, 230], size: 52 });
  await call("shape_polyline", { id: "per", points: [[X0, Y0], [X1, Y0], [X1, Y1], [X0, Y1], [X0, Y0]], style: { color: HEX.warn, width: 9 } });
  await call("text_math", { id: "eqP", tex: `\\color{${HEX.warn}}{P} = 4 + 3 + 4 + 3 = \\color{${HEX.warn}}{14}`, at: [900, 390], size: 52 });
  // triangle half
  await call("shape_polygon", { id: "tri", points: [[X0, Y1], [X1, Y1], [X1, Y0]], style: { color: HEX.good, width: 5, fill: HEX.good, fill_opacity: 0.55 } });
  await call("shape_segment", { id: "diag", from: [X0, Y1], to: [X1, Y0], style: { color: HEX.acc, width: 6 } });
  await call("text_math", { id: "l5", tex: "5", at: [(X0 + X1) / 2 - 30, (Y0 + Y1) / 2 - 36], size: 44, color: HEX.acc });
  await call("text_math", { id: "eqT", tex: `\\color{${HEX.good}}{A} = \\tfrac{1}{2} \\times 4 \\times 3 = \\color{${HEX.good}}{6}`, at: [900, 230], size: 52 });
  await call("shape_polyline", { id: "per2", points: [[X0, Y1], [X1, Y1], [X1, Y0], [X0, Y1]], style: { color: HEX.warn, width: 9 } });
  await call("text_math", { id: "eqT2", tex: `\\color{${HEX.warn}}{P} = 3 + 4 + 5 = \\color{${HEX.warn}}{12}`, at: [900, 390], size: 52 });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "This rectangle is 4 squares wide and 3 squares tall.", [
    fo("ttl", 0), fi("R", 0.4),
    ...cells.map((id, i) => fi(id, 0.8 + Math.floor(i / W) * 0.5 + (i % W) * 0.1, 0.4)),
    fi("lw", 2.6), fi("lh", 2.8),
  ], { min_duration: 4.5 });
  await beat("B2", "Area counts the unit squares inside: 4 times 3 is 12.", [
    wr("eqA", 0.2, 1.6),
    { tool: "anim_pulse", args: { target: "R", duration: 1 }, at: 2 },
  ], { min_duration: 4.5 });
  await beat("B3", "Perimeter is the distance all the way around: 4 + 3 + 4 + 3 is 14.", [
    dr("per", 0.2, 2.4), wr("eqP", 1.2, 1.8),
  ], { min_duration: 5 });
  await beat("B4", "Now cut the rectangle along its diagonal into two equal triangles.", [
    fo("eqA", 0), fo("eqP", 0), fo("per", 0),
    dr("diag", 0.4, 1.2), fi("tri", 1.4, 0.8), fi("l5", 1.8),
  ], { min_duration: 5 });
  await beat("B5", "A triangle is half a rectangle, so its area is half of 12, which is 6.", [
    wr("eqT", 0.2, 2),
  ], { min_duration: 5 });
  await beat("B6", "Its perimeter adds the three sides: 3 + 4 + 5 is 12.", [
    dr("per2", 0.2, 2), wr("eqT2", 1, 1.8),
  ], { min_duration: 5 });

  // ---- quality loop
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
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, duration: sum.data?.duration }));

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { name: "curriculum_p04" });
    copyFileSync(join(root, "web/src/scenes/curriculum_p04.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/curriculum_p04.json"));
    if (wantVideo) {
      mkdirSync(join(root, "exports/curriculum"), { recursive: true });
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/p04.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p04-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
