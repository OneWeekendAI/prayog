// p04 v3: area and perimeter of rectangles and triangles, primary. Only MCP tool calls.
//   node projects/maths/curriculum-v3/p04/build.mjs [--sheet-only] [--no-video]
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect } from "../../taylor/mcp.mjs";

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
const CELL = 120, CX = 320, CY = 370, W = 4, H = 3;
const X0 = CX - W * CELL / 2, X1 = CX + W * CELL / 2, Y0 = CY - H * CELL / 2, Y1 = CY + H * CELL / 2;
const PX = 950;

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Area and perimeter of rectangles and triangles", length: "45 seconds", audience: "primary school" } });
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
  await call("grid_of_squares", { id: "g", rows: H, cols: W, at: [CX, CY], cell: CELL, gap: 0, style: { color: HEX.a, fill: HEX.a, fill_opacity: 0.35, width: 3 } });
  const cells = []; for (let r = 0; r < H; r++) for (let k = 0; k < W; k++) cells.push(`g_r${r}c${k}`);
  await call("shape_rect", { id: "R", at: [CX, CY], width: W * CELL, height: H * CELL, style: { color: HEX.a, width: 7 } });
  const lab = (id, tex, at, color = HEX.a) => call("text_math", { id, tex, at, size: 64, color });
  await lab("lw", "4", [CX, Y1 + 46]); await lab("lh", "3", [X1 + 44, CY]);
  await lab("lt", "4", [CX, Y0 - 46], HEX.warn); await lab("ll", "3", [X0 - 44, CY], HEX.warn);
  await lab("lwp", "4", [CX, Y1 + 46], HEX.warn); await lab("lhp", "3", [X1 + 44, CY], HEX.warn);
  const kw = (id, tex, color) => call("text_math", { id, tex, at: [PX, 190], size: 104, color });
  await kw("kA", "\\text{Area}", HEX.acc); await kw("kP", "\\text{Perimeter}", HEX.warn);
  await kw("kT", "\\text{Triangle}", HEX.good); await kw("kTP", "\\text{Perimeter}", HEX.warn);
  const sub = (id, tex, color) => call("text_math", { id, tex, at: [PX, 330], size: 54, color });
  await sub("sA", "\\text{squares inside}", HEX.acc); await sub("sP", "\\text{the way around}", HEX.warn);
  await sub("sT", "\\text{half of the rectangle}", HEX.good); await sub("sTP", "\\text{add the 3 sides}", HEX.warn);
  const eqn = (id, tex) => call("text_math", { id, tex, at: [PX, 500], size: 62 });
  await eqn("eqA", `\\color{${HEX.acc}}{A} = 4 \\times 3 = \\color{${HEX.acc}}{12}`);
  await eqn("eqP", `\\color{${HEX.warn}}{P} = 4+3+4+3 = \\color{${HEX.warn}}{14}`);
  await eqn("eqT", `\\color{${HEX.good}}{A} = \\tfrac{1}{2} \\times 12 = \\color{${HEX.good}}{6}`);
  await eqn("eqTP", `\\color{${HEX.warn}}{P} = 3+4+5 = \\color{${HEX.warn}}{12}`);
  const side = (id, a, b, color) => call("shape_segment", { id, from: a, to: b, style: { color, width: 12 } });
  await side("sTop", [X0, Y0], [X1, Y0], HEX.warn); await side("sRight", [X1, Y0], [X1, Y1], HEX.warn);
  await side("sBot", [X1, Y1], [X0, Y1], HEX.warn); await side("sLeft", [X0, Y1], [X0, Y0], HEX.warn);
  await call("shape_segment", { id: "diag", from: [X0, Y1], to: [X1, Y0], style: { color: HEX.acc, width: 8 } });
  await call("shape_polygon", { id: "triA", points: [[X0, Y1], [X1, Y1], [X1, Y0]], style: { color: HEX.good, width: 5, fill: HEX.good, fill_opacity: 0.6 } });
  await call("shape_polygon", { id: "triB", points: [[X0, Y1], [X0, Y0], [X1, Y0]], style: { color: HEX.pur, width: 5, fill: HEX.pur, fill_opacity: 0.6 } });
  await lab("l5", "5", [CX - 20, CY - 52], HEX.acc);
  await side("tBot", [X0, Y1], [X1, Y1], HEX.warn); await side("tRight", [X1, Y1], [X1, Y0], HEX.warn); await side("tHyp", [X1, Y0], [X0, Y1], HEX.warn);

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const fw = (target, at = 0, duration = 1.2) => ({ tool: "anim_write", args: { target, duration, mode: "fade" }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, color, at = 0, duration = 0.8) => ({ tool: "anim_highlight", args: { target, color, duration }, at });
  const mv = (target, to, at, duration = 1) => ({ tool: "anim_move", args: { target, to, duration }, at });

  await call("lesson_storyboard", {
    title: "Area and perimeter", append: true, audience: "primary", recap: false, show_titles: false,
    beats: [
      { caption: "This rectangle is $4$ squares wide and $3$ squares tall.", steps: [
        fi("R", 0.1), ...cells.map((id, i) => fi(id, 0.5 + Math.floor(i / W) * 0.45 + (i % W) * 0.1, 0.35)),
        fi("lw", 2.2), fi("lh", 2.5), fi("kA", 0.1, 0.8), fi("sA", 1.0, 0.8) ] },
      { caption: "Area counts the unit squares inside: $4 \\times 3 = 12$.", steps: [
        ...cells.map((id, i) => hl(id, "accent", 0.2 + i * 0.16, 0.6)),
        fw("eqA", 2.4, 1.4) ] },
      { caption: "Perimeter is the way around: walk along every side.", steps: [
        fo("kA", 0), fo("sA", 0), fo("eqA", 0), fo("lw", 0, 0.3), fo("lh", 0, 0.3),
        fi("kP", 0.2), fi("sP", 0.6),
        dr("sTop", 1.2, 0.9), fi("lt", 1.8, 0.4), dr("sRight", 2.2, 0.8), fi("lhp", 2.8, 0.4),
        dr("sBot", 3.2, 0.9), fi("lwp", 3.8, 0.4), dr("sLeft", 4.2, 0.8), fi("ll", 4.8, 0.4) ] },
      { caption: "Add the four sides: $4+3+4+3 = 14$.", steps: [ fw("eqP", 0.2, 1.6), { tool: "anim_pulse", args: { target: "eqP", duration: 0.8 }, at: 2.2 } ] },
      { caption: "Now a triangle. Cut the rectangle along its diagonal.", steps: [
        fo("kP", 0, 0.3), fo("sP", 0, 0.3), fo("eqP", 0, 0.3), ...["sTop", "sRight", "sBot", "sLeft", "lt", "ll", "lwp", "lhp"].map((o) => fo(o, 0, 0.4)),
        ...cells.map((id) => fo(id, 0.3, 0.5)), fo("R", 0.5, 0.4),
        fi("triA", 0.1, 0.6), fi("triB", 0.1, 0.6), dr("diag", 0.7, 1.0), fi("kT", 0.3, 0.8), fi("sT", 1.4, 0.8) ] },
      { caption: "Lift one half, flip it, and lay it on the other. A perfect match!", steps: [
        fo("diag", 0, 0.3),
        mv("triB", [CX, CY - 100], 0.2, 1.0),
        { tool: "anim_rotate", args: { target: "triB", angle: 180, duration: 1.4 }, at: 1.3 },
        mv("triB", [CX, CY], 2.8, 1.0),
        hl("triA", "accent", 4.0, 1.0) ] },
      { caption: "So a triangle is half of the rectangle: half of $12$ is $6$.", steps: [ fo("triB", 0, 0.4), fw("eqT", 0.4, 1.6), { tool: "anim_pulse", args: { target: "eqT", duration: 0.8 }, at: 2.4 } ] },
      { caption: "Perimeter again: add the three sides, $3+4+5 = 12$.", steps: [
        fo("kT", 0, 0.3), fo("sT", 0, 0.3), fo("eqT", 0, 0.3), fi("lw", 0.1, 0.4), fi("lh", 0.1, 0.4),
        fi("kTP", 0.1), fi("sTP", 0.6),
        dr("tBot", 1.3, 0.8), dr("tRight", 2.2, 0.8), dr("tHyp", 3.1, 0.9), fi("l5", 3.6, 0.5),
        fw("eqTP", 4.0, 1.4) ] },
    ],
  });

  // 5. quality loop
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

  // 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/p04/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/p04.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p04v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
