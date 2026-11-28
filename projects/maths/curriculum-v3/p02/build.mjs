// p02 v3: multiplication as area (arrays), primary. Only MCP tool calls.
//   node projects/maths/curriculum-v3/p02/build.mjs [--sheet-only] [--no-video]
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

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Multiplication as area (arrays)", length: "45 seconds", audience: "primary school" } });
  for (const u of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri: u });
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "primary", title: "Multiplication as area" });

  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr })); casCount++;
    assert.equal(v, want, `${expr} = ${v}`);
    log(`cas: ${expr} = ${v}`);
  };
  await ev("3*4", 12); await ev("4*3", 12); await ev("4+4+4", 12); await ev("3+3+3+3", 12);
  for (const [a, b] of [["3*4", "4*3"], ["a*b", "b*a"], ["4+4+4", "3*4"], ["3+3+3+3", "4*3"]]) {
    const eq = String(await call("cas", { op: "equivalent", expr: a, other: b })); casCount++;
    assert.ok(/^equivalent/i.test(eq), eq);
    log(`cas equivalent ${a} ~ ${b}: ${eq}`);
  }

  const CELL = 140, CX = 540, CY = 365, ROWS = 3, COLS = 4;
  const rowColor = ["a", "accent", "d"];
  const fills = [];
  for (let r = 0; r < ROWS; r++) for (let k = 0; k < COLS; k++) fills.push({ row: r, col: k, color: rowColor[r], opacity: 0.65 });
  const g = await call("grid_of_squares", { id: "g", rows: ROWS, cols: COLS, at: [CX, CY], cell: CELL, fills, style: { color: "primary", width: 3 } });
  log("grid ids: " + JSON.stringify(g).slice(0, 200));
  const nums = [];
  for (let i = 0; i < 12; i++) {
    const r = Math.floor(i / COLS), k = i % COLS; const id = `n${i + 1}`; nums.push(id);
    await call("text_add", { id, text: String(i + 1), at: [CX + (k - 1.5) * CELL, CY + (r - 1) * CELL], size: 56, style: { color: "primary" } });
  }
  const W = COLS * CELL / 2, H = ROWS * CELL / 2; // half sizes 260, 195
  // braces for 3 rows x 4 columns
  await call("shape_brace", { id: "bL", from: [CX - W - 20, CY - H], to: [CX - W - 20, CY + H], side: "right", depth: 18, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lL", tex: "3\\text{ rows}", at: [CX - W - 130, CY], size: 44, color: "primary" });
  await call("shape_brace", { id: "bT", from: [CX - W, CY - H - 20], to: [CX + W, CY - H - 20], side: "left", depth: 18, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lT", tex: "4\\text{ in each row}", at: [CX, CY - H - 85], size: 44, color: "primary" });
  // braces after the quarter turn: 4 rows x 3 columns
  await call("shape_brace", { id: "bL2", from: [CX - H - 20, CY - W], to: [CX - H - 20, CY + W], side: "right", depth: 18, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lL2", tex: "4\\text{ rows}", at: [CX - H - 130, CY], size: 44, color: "primary" });
  await call("shape_brace", { id: "bT2", from: [CX - H, CY - W - 20], to: [CX + H, CY - W - 20], side: "left", depth: 18, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lT2", tex: "3\\text{ in each row}", at: [CX, CY - W - 62], size: 38, color: "primary" });
  const EX = 1060;
  await call("text_math", { id: "e0", tex: "4 + 4 + 4 = 12", at: [EX, CY], size: 62, color: "primary" });
  await call("text_math", { id: "e1", tex: "3 \\times 4 = 12", at: [EX, CY], size: 90, color: "primary" });
  await call("text_math", { id: "e2", tex: "4 \\times 3 = 12", at: [EX, CY], size: 90, color: "primary" });
  await call("text_math", { id: "e3", tex: "3 \\times 4 = 4 \\times 3", at: [EX, CY], size: 62, color: "accent" });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1.2) => ({ tool: "anim_write", args: { target, duration, mode: "fade" }, at });
  const pu = (target, at = 0, duration = 0.8) => ({ tool: "anim_pulse", args: { target, duration, factor: 1.15 }, at });
  const hl = (target, at = 0, duration = 1) => ({ tool: "anim_highlight", args: { target, duration }, at });
  const mv = (target, to, at = 0, duration = 1.2) => ({ tool: "anim_move", args: { target, to, duration }, at });
  const cellFades = [0, 1, 2].flatMap((r) => [0, 1, 2, 3].map((k) => fi(`g_r${r}c${k}`, 0.4 + r * 0.7 + k * 0.1, 0.4)));
  const rowMid = (r, off = 0) => CY + (r - 1) * (CELL + off);
  const rowsAt = (off) => [0, 1, 2].flatMap((r) => [
    mv(`g_row${r}`, [CX, rowMid(r, off)]),
    ...[0, 1, 2, 3].map((k) => mv(`n${r * 4 + k + 1}`, [CX + (k - 1.5) * CELL, rowMid(r, off)]))]);

  await call("lesson_storyboard", {
    title: "Multiplication is area", append: true, audience: "primary", recap: false, show_titles: false,
    beats: [
      { id: "b1", title: false, caption: "Here is a grid: $3$ rows, with $4$ squares in each row.", steps: [...cellFades, fi("bL", 2.6), fi("lL", 2.7), fi("bT", 3.2), fi("lT", 3.3)] },
      { id: "b2", caption: "Count every square: there are $12$ in all!", steps: [fo("bL", 0), fo("lL", 0), fo("bT", 0), fo("lT", 0), ...nums.map((n, i) => fi(n, 0.3 + i * 0.25, 0.25))] },
      { id: "b3", caption: "Pull the rows apart: each row has $4$, so $4 + 4 + 4$ is $12$ too.", steps: [...rowsAt(40), wr("e0", 1.4)] },
      { id: "b4", caption: "Push them together: $3$ rows of $4$ is $3 \\times 4$. That makes $12$.", steps: [...rowsAt(0), fo("e0", 0.5, 0.4), wr("e1", 1.4), hl("e1", 3)] },
      { id: "b5", caption: "Now turn the grid a quarter turn. It is $4$ rows of $3$.", steps: [
        ...nums.map((n) => fo(n, 0, 0.4)), fo("e1", 0.2, 0.4),
        { tool: "anim_rotate", args: { target: "g", angle: 90, duration: 2.2 }, at: 0.8 },
        fi("bL2", 3.2), fi("lL2", 3.3), fi("bT2", 3.6), fi("lT2", 3.7), wr("e2", 3.4)] },
      { id: "b6", caption: "So $3 \\times 4$ is the same as $4 \\times 3$.", steps: [fo("e2", 0, 0.4), wr("e3", 0.5, 1.4), pu("e3", 2.2)] },
      { id: "b7", caption: "Turn it any way: still $12$ squares!", steps: [fo("bL2", 0), fo("lL2", 0), fo("bT2", 0), fo("lT2", 0), { tool: "anim_rotate", args: { target: "g", angle: -90, duration: 2 }, at: 0.6 }, fi("bL", 2.8), fi("lL", 2.9), fi("bT", 3.1), fi("lT", 3.2)] },
    ],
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
    await call("scene_save", { path: "projects/maths/curriculum-v3/p02/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/p02.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p02v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
