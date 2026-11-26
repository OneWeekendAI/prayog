// s09: Vectors: addition and scalar multiples (components, tip-to-tail), only lemma-mcp tool calls.
//   node projects/eval/s09/build.mjs [--sheet-only]
import { copyFileSync, writeFileSync, existsSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s09");
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { a: "#58c4dd", b: "#ffd166", sum: "#81c784", k: "#ff8a65", comp: "#c9ced6" };
const A = [3, 1], B = [2, 3], S = [5, 4], K = [6, 2];

try {
  const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Vectors: addition and scalar multiples", length: "45", audience: "secondary school" } });
  log(`make_lesson prompt: ${p.messages.map((m) => m.content.text).join("").length} chars`);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log(`read ${u}: ${r.contents.map((x) => x.text).join("").length} chars`); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---- CAS checks
  const cas = (args) => call("cas", args);
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  assert.equal(await ev("3+2"), 5); assert.equal(await ev("1+3"), 4);
  assert.equal(await ev("2*3"), 6); assert.equal(await ev("2*1"), 2);
  // commutative: b+a = a+b componentwise, and tip-to-tail endpoint equals the sum
  assert.equal(await ev("2+3"), 5); assert.equal(await ev("3+1"), 4);
  // length of a+b is sqrt(41); length of 2a is 2*length of a
  assert.equal(await ev("5^2+4^2"), 41);
  assert.equal(await ev("6^2+2^2"), 40); assert.equal(await ev("4*(3^2+1^2)"), 40);
  assert.equal(String(await cas({ op: "equivalent", expr: "sqrt(6^2+2^2)", other: "2*sqrt(3^2+1^2)" })).toLowerCase().startsWith("equivalent"), true);

  await call("scene_new", {});
  await call("scene_settings", { title: "Vectors: addition and scalar multiples" });
  await call("text_title", { id: "ttl", text: "Vectors: addition and scalar multiples", size: 36 });
  const tm = (id, tex, at, size = 40, color, extra = {}) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}), ...extra });
  await call("layout_axes", { id: "ax", x_range: [0, 8, 1], y_range: [0, 5, 1], rect: [320, 80, 640, 390] });
  const arrow = (id, from, to, color, width = 6, extra = {}) => call("shape_arrow", { id, space: "ax", from, to, style: { color, width, ...extra } });
  // a and its components
  await arrow("a", [0, 0], A, HEX.a);
  await arrow("ax_", [0, 0], [A[0], 0], HEX.comp, 3);
  await arrow("ay_", [A[0], 0], A, HEX.comp, 3);
  await tm("aL", `\\vec{a}`, [1.4, 0.75], 40, HEX.a, { space: "ax" });
  await tm("axL", `3`, [1.5, -0.6], 32, HEX.comp, { space: "ax" });
  await tm("ayL", `1`, [3.3, 0.5], 32, HEX.comp, { space: "ax" });
  await tm("eqA", `\\color{${HEX.a}}{\\vec{a}} = \\begin{pmatrix} 3 \\\\ 1 \\end{pmatrix} = \\text{3 right, 1 up}`, [640, 580], 46);
  // b tip-to-tail
  await arrow("b0", [0, 0], B, HEX.b, 4, { dash: [8, 6] });
  await arrow("b", A, S, HEX.b);
  await tm("bL", `\\vec{b}`, [4.45, 2.3], 40, HEX.b, { space: "ax" });
  await arrow("s", [0, 0], S, HEX.sum, 7);
  await tm("sL", `\\vec{a}+\\vec{b}`, [2.1, 2.9], 40, HEX.sum, { space: "ax" });
  await tm("eqS", `\\color{${HEX.a}}{\\begin{pmatrix} 3 \\\\ 1 \\end{pmatrix}} + \\color{${HEX.b}}{\\begin{pmatrix} 2 \\\\ 3 \\end{pmatrix}} = \\color{${HEX.sum}}{\\begin{pmatrix} 5 \\\\ 4 \\end{pmatrix}}`, [640, 580], 46);
  // scalar multiple
  await arrow("k", [0, 0], K, HEX.k, 7);
  await tm("kL", `2\\vec{a}`, [5.0, 2.5], 40, HEX.k, { space: "ax" });
  await tm("eqK", `2\\color{${HEX.a}}{\\begin{pmatrix} 3 \\\\ 1 \\end{pmatrix}} = \\color{${HEX.k}}{\\begin{pmatrix} 6 \\\\ 2 \\end{pmatrix}}\\quad \\text{same direction, twice as long}`, [640, 580], 44);

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, min_duration) => call("timeline_beat", { id, caption, steps, min_duration });
  await beat("B1", "A vector has a direction and a length. Its components say how far across and how far up.", [
    fi("ttl", 0), dr("ax", 0.2, 0.8), dr("a", 1.0, 0.8), fi("aL", 1.6),
    dr("ax_", 2.0, 0.6), fi("axL", 2.5), dr("ay_", 2.8, 0.6), fi("ayL", 3.3), dr("eqA", 3.5, 1.4),
  ], 6);
  await beat("B2", "To add b, slide it so its tail sits on the tip of a. Tip to tail.", [
    fo("eqA", 0), fi("b0", 0.4), dr("b", 1.2, 1.0), fi("bL", 2.0), fo("b0", 2.0),
  ], 5);
  await beat("B3", "The sum runs from the first tail to the last tip. Add components: 3+2 = 5 and 1+3 = 4.", [
    dr("s", 0, 1.0), fi("sL", 0.8), dr("eqS", 1.0, 1.8),
  ], 5);
  await beat("B4", "A scalar multiple stretches a vector. 2a has twice the components and twice the length.", [
    ...["s", "sL", "b", "bL", "eqS", "axL", "ayL", "ax_", "ay_"].map((o) => fo(o, 0)),
    dr("k", 0.6, 1.0), fi("kL", 1.4), dr("eqK", 1.6, 1.8),
  ], 6);

  await tm("eqEnd", `\\text{add tip to tail, component by component}\\qquad \\text{scale every component}`, [640, 580], 34);
  await beat("B5", "Recap: add vectors tip to tail, component by component. Multiplying by a number scales every component.", [fo("eqK", 0), dr("eqEnd", 0.6, 1.6)], 6);

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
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
  log(`duration: ${sum.data?.duration}s clean=${l2.data?.clean}`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval_s09" });
    const src = join(root, "web/src/scenes/eval_s09.json");
    copyFileSync(src, join(here, "scene.json"));
    if (existsSync(src)) unlinkSync(src);
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s09.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/s09-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
