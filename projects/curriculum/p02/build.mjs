// p02: Multiplication as area (arrays), primary level. Built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/eval/p02");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const okEq = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
let casCount = 0;

try {
  // 1. orient (as the make_lesson prompt says)
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Multiplication as area (arrays)", length: "45 seconds", audience: "primary school (age 8)" } });
  log("prompt ok", JSON.stringify(pr).length);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log("resource", u, r.contents[0].text.length); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // 2. CAS checks
  const cas = async (args) => { casCount++; return call("cas", args); };
  assert.equal(Number(await cas({ op: "evaluate", expr: "3*4", vars: { x: 0 } })), 12);
  assert.equal(Number(await cas({ op: "evaluate", expr: "4*3", vars: { x: 0 } })), 12);
  assert.equal(Number(await cas({ op: "evaluate", expr: "4+4+4", vars: { x: 0 } })), 12); // 3 rows of 4
  assert.ok(okEq(await cas({ op: "equivalent", expr: "3*4", other: "4*3" })));
  assert.ok(okEq(await cas({ op: "equivalent", expr: "a*b", other: "b*a" })));
  log("cas checks:", casCount);

  // 3. objects
  await call("scene_new", {});
  await call("scene_settings", { title: "Multiplication as area" });
  await call("text_title", { id: "ttl", text: "Multiplication is area", style: { color: "accent" } }).catch(async (e) => { log("text_title failed", e.message.slice(0, 200)); });
  const CELL = 80, CX = 420, CY = 340;
  const rowColor = ["a", "accent", "d"];
  const cells = [];
  for (let r = 0; r < 3; r++) for (let k = 0; k < 4; k++) {
    const id = `s${r}${k}`; cells.push(id);
    await call("shape_rect", { id, at: [CX + (k - 1.5) * CELL, CY + (r - 1) * CELL], width: CELL, height: CELL, style: { color: "primary", width: 3, fill: rowColor[r], fill_opacity: 0.55 } });
  }
  await call("group_create", { id: "grid", ids: cells });
  const nums = [];
  for (let i = 0; i < 12; i++) {
    const r = Math.floor(i / 4), k = i % 4; const id = `n${i + 1}`; nums.push(id);
    await call("text_add", { id, text: String(i + 1), at: [CX + (k - 1.5) * CELL, CY + (r - 1) * CELL], size: 36, style: { color: "primary" } });
  }
  // braces + labels
  await call("shape_brace", { id: "bL", from: [240, 220], to: [240, 460], side: "right", depth: 14, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lL", tex: "3\\text{ rows}", at: [140, 340], size: 40, color: "muted" });
  await call("shape_brace", { id: "bT", from: [260, 205], to: [580, 205], side: "left", depth: 14, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lT", tex: "4\\text{ squares in each row}", at: [420, 160], size: 36, color: "muted" });
  // equations
  await call("text_math", { id: "e0", tex: "4 + 4 + 4 = 12", at: [960, 170], size: 56, color: "muted" });
  await call("text_math", { id: "e1", tex: "3 \\times 4 = 12", at: [960, 290], size: 72, color: "primary" });
  await call("text_math", { id: "e2", tex: "4 \\times 3 = 12", at: [960, 420], size: 72, color: "primary" });
  await call("text_math", { id: "e3", tex: "3 \\times 4 = 4 \\times 3", at: [960, 550], size: 56, color: "accent" });

  // 4. beats
  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "Here is a grid: 3 rows, with 4 squares in each row.", [
    { tool: "anim_write", args: { target: "ttl", duration: 1.2 }, at: 0 },
    ...[0, 1, 2].flatMap((r) => [0, 1, 2, 3].map((k) => fi(`s${r}${k}`, 0.8 + r * 0.9 + k * 0.15, 0.4))),
    fi("bL", 3.3), fi("lL", 3.4), fi("bT", 3.8), fi("lT", 3.9),
  ], { min_duration: 5.5 });
  await beat("B2", "Count every square: there are 12 in all!", [
    fo("bL", 0), fo("lL", 0), fo("bT", 0), fo("lT", 0),
    ...nums.map((n, i) => fi(n, 0.4 + i * 0.3, 0.25)),
  ], { min_duration: 5 });
  await beat("B3", "3 rows of 4 squares is 3 times 4. That makes 12.", [
    wr("e1", 0.3, 1.5),
    { tool: "anim_pulse", args: { target: "e1" }, at: 2.2 },
  ], { min_duration: 4.5 });
  await beat("B3b", "Each row has 4 squares, so 4 plus 4 plus 4 is 12 too.", [
    wr("e0", 0.3, 1.5),
  ], { min_duration: 4.5 });
  await beat("B4", "Now turn the grid a quarter turn. Still 12 squares!", [
    ...nums.map((n) => fo(n, 0, 0.4)),
    { tool: "anim_rotate", args: { target: "grid", angle: 90, duration: 2.2 }, at: 0.8 },
    wr("e2", 3.2, 1.5),
  ], { min_duration: 6 });
  await beat("B5", "Now it is 4 rows of 3. So 3 times 4 is the same as 4 times 3.", [
    wr("e3", 0.3, 1.8),
    { tool: "anim_pulse", args: { target: "e3" }, at: 2.4 },
  ], { min_duration: 5.5 });
  await beat("B6", "Turn it any way you like. The number of squares stays the same!", [
    { tool: "anim_pulse", args: { target: "grid" }, at: 0.5 },
    { tool: "anim_pulse", args: { target: "e3" }, at: 2.5 },
  ], { min_duration: 4.5 });

  // 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: l2.data?.clean, issues: l2.data?.issues ?? [], duration: sum.data?.duration }));

  // 6. look
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!process.argv.includes("--sheet-only")) {
    await call("scene_save", { name: "eval_p02" });
    copyFileSync(join(root, "web/src/scenes/eval_p02.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/eval_p02.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/p02.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p02-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
