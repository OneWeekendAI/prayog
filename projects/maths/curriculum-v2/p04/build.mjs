// p04 v2: area and perimeter of rectangles and triangles, primary. Only MCP tool calls.
//   node projects/maths/curriculum-v2/p04/build.mjs [--sheet-only] [--no-video]
import { writeFileSync, mkdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const wantVideo = !argv.includes("--no-video") && !sheetOnly;
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
let casCount = 0;
const HEX = { a: "#58c4dd", acc: "#ffd166", good: "#81c784", warn: "#ff8a65", pur: "#b39ddb" };
const W = 4, H = 3, CELL = 110, X0 = 90, Y0 = 150;
const X1 = X0 + W * CELL, Y1 = Y0 + H * CELL;

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Area and perimeter of rectangles and triangles", length: "40 seconds", audience: "primary school" } });
  for (const u of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri: u });
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "primary", title: "Area and perimeter" });

  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr })); casCount++;
    assert.equal(v, want, `${expr} = ${v}`);
    log(`cas: ${expr} = ${v}`);
  };
  const eq = async (a, b) => {
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); casCount++;
    assert.ok(/^equivalent/i.test(r), `${a} ~ ${b}: ${r}`);
    log(`cas equivalent ${a} ~ ${b}: ${r}`);
  };
  await ev("4*3", 12); await ev("4+3+4+3", 14); await ev("(1/2)*4*3", 6); await ev("12/2", 6);
  await ev("3+4+5", 12); await ev("sqrt(3^2+4^2)", 5);
  await eq("2*(4+3)", "14"); await eq("(1/2)*4*3", "12/2");

  // objects
  const cells = [];
  for (let r = 0; r < H; r++) for (let k = 0; k < W; k++) {
    const id = `u${r}${k}`; cells.push(id);
    await call("shape_rect", { id, at: [X0 + CELL / 2 + k * CELL, Y0 + CELL / 2 + r * CELL], width: CELL, height: CELL, style: { color: HEX.a, width: 2, fill: HEX.a, fill_opacity: 0.3 } });
  }
  await call("shape_rect", { id: "R", at: [(X0 + X1) / 2, (Y0 + Y1) / 2], width: W * CELL, height: H * CELL, style: { color: HEX.a, width: 6 } });
  await call("text_math", { id: "lw", tex: "4", at: [(X0 + X1) / 2, Y1 + 42], size: 56, color: HEX.a });
  await call("text_math", { id: "lh", tex: "3", at: [X1 + 44, (Y0 + Y1) / 2], size: 56, color: HEX.a });
  await call("text_math", { id: "cnt", tex: "12\\ \\text{squares}", at: [900, 250], size: 56, color: HEX.acc });
  await call("text_math", { id: "eqA", tex: `\\color{${HEX.acc}}{A} = 4 \\times 3 = \\color{${HEX.acc}}{12}`, at: [900, 250], size: 64 });
  await call("shape_polyline", { id: "per", points: [[X0, Y0], [X1, Y0], [X1, Y1], [X0, Y1], [X0, Y0]], style: { color: HEX.warn, width: 10 } });
  await call("text_math", { id: "eqP", tex: `\\color{${HEX.warn}}{P} = 4 + 3 + 4 + 3 = \\color{${HEX.warn}}{14}`, at: [900, 400], size: 64 });
  await call("shape_polygon", { id: "tri", points: [[X0, Y1], [X1, Y1], [X1, Y0]], style: { color: HEX.good, width: 5, fill: HEX.good, fill_opacity: 0.6 } });
  await call("shape_polygon", { id: "tri2", points: [[X0, Y1], [X0, Y0], [X1, Y0]], style: { color: HEX.pur, width: 5, fill: HEX.pur, fill_opacity: 0.55 } });
  await call("shape_segment", { id: "diag", from: [X0, Y1], to: [X1, Y0], style: { color: HEX.acc, width: 7 } });
  await call("text_math", { id: "half", tex: `\\tfrac{1}{2}\\ \\text{of the rectangle}`, at: [900, 250], size: 52, color: HEX.good });
  await call("text_math", { id: "eqT", tex: `\\color{${HEX.good}}{A} = \\tfrac{1}{2} \\times 12 = \\color{${HEX.good}}{6}`, at: [900, 250], size: 64 });
  await call("shape_polyline", { id: "per2", points: [[X0, Y1], [X1, Y1], [X1, Y0], [X0, Y1]], style: { color: HEX.warn, width: 10 } });
  await call("text_math", { id: "l5", tex: "5", at: [(X0 + X1) / 2 - 36, (Y0 + Y1) / 2 - 40], size: 56, color: HEX.acc });
  await call("text_math", { id: "eqT2", tex: `\\color{${HEX.warn}}{P} = 3 + 4 + 5 = \\color{${HEX.warn}}{12}`, at: [900, 400], size: 64 });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });

  await call("lesson_storyboard", {
    title: "Area and perimeter", append: true, audience: "primary", recap: false, show_titles: true,
    beats: [
      { title: "Area and perimeter", caption: "This rectangle is $4$ squares wide and $3$ squares tall.", steps: [
        fi("R", 0.2), ...cells.map((id, i) => fi(id, 0.6 + Math.floor(i / W) * 0.4 + (i % W) * 0.08, 0.35)), fi("lw", 2.2), fi("lh", 2.4)] },
      { title: false, caption: "Area counts the unit squares inside: $4 \\times 3 = 12$ squares.", steps: [fi("cnt", 0.3), fo("cnt", 1.4, 0.3), wr("eqA", 1.7, 1.4)] },
      { title: "Perimeter", caption: "Perimeter is the way around: $4+3+4+3 = 14$.", steps: [dr("per", 0.2, 2), wr("eqP", 1.0, 1.6)] },
      { title: "Triangles", caption: "Cut along the diagonal: two equal triangles!", steps: [
        fo("eqA", 0), fo("eqP", 0), fo("per", 0), dr("diag", 0.4, 1.0), fi("tri", 1.2, 0.7), fi("tri2", 1.6, 0.7), fi("l5", 2.0)] },
      { title: false, caption: "A triangle is half a rectangle, so its area is half of $12$, which is $6$.", steps: [fi("half", 0.2), fo("half", 1.8, 0.3), wr("eqT", 2.1, 1.6)] },
      { title: false, caption: "Perimeter adds the three sides: $3+4+5 = 12$.", steps: [dr("per2", 0.2, 1.6), wr("eqP2x", 1.0, 1.6)] },
    ].map((b) => ({ ...b, steps: b.steps.map((s) => (s.args.target === "eqP2x" ? { ...s, args: { ...s.args, target: "eqT2" } } : s)) })),
  });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {}); log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 13 }); log(`retime: ${rt.summary ?? ""}`);
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, issues: l2.data?.issues ?? [], cas: casCount, duration: sum.data?.duration }));

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/p04/scene.json" });
    if (wantVideo) {
      mkdirSync(join(root, "exports/curriculum-v2"), { recursive: true });
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/p04.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p04v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
