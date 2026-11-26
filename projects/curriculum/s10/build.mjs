// s10: Binomial theorem and Pascal's triangle, only lemma-mcp tool calls.
//   node projects/eval/s10/build.mjs [--sheet-only]
import { copyFileSync, writeFileSync, existsSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s10");
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { c: "#ffd166", a: "#58c4dd", b: "#ff8a65", sum: "#81c784", mut: "#c9ced6" };
const choose = (n, k) => (k === 0 || k === n ? 1 : choose(n - 1, k - 1) + choose(n - 1, k));
const row = (n) => Array.from({ length: n + 1 }, (_, k) => choose(n, k));
const expand = (n) => row(n).map((co, k) => {
  const pa = n - k, pb = k;
  const mono = (pa ? (pa === 1 ? "a" : `a^{${pa}}`) : "") + (pb ? (pb === 1 ? "b" : `b^{${pb}}`) : "");
  const cs = co === 1 ? "" : `\\color{${HEX.c}}{${co}}`;
  return (k ? "+" : "") + cs + mono;
}).join("");
const caExpr = (n) => row(n).map((co, k) => `${co}*a^${n - k}*b^${k}`).join("+");

try {
  const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Binomial theorem and Pascal's triangle", length: "45", audience: "secondary school" } });
  log(`make_lesson prompt: ${p.messages.map((m) => m.content.text).join("").length} chars`);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log(`read ${u}: ${r.contents.map((x) => x.text).join("").length} chars`); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---- CAS checks
  const cas = (args) => call("cas", args);
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  const eqv = async (expr, other) => String(await cas({ op: "equivalent", expr, other })).toLowerCase().startsWith("equivalent");
  for (const n of [2, 3, 4, 5]) {
    assert.equal(await eqv(`(a+b)^${n}`, caExpr(n)), true, `expansion n=${n}`);
    assert.equal(await ev(row(n).join("+")), 2 ** n, `row sum n=${n}`);
  }
  assert.equal(await ev("3+3"), 6);
  assert.equal(await ev("(a+b)^4", { a: 1, b: 1 }), 16);
  assert.equal(await eqv("(a+b)^4", "a^4+4*a^3*b+5*a^2*b^2+4*a*b^3+b^4"), false); // negative control

  await call("scene_new", {});
  await call("scene_settings", { title: "Binomial theorem and Pascal's triangle" });
  await call("text_title", { id: "ttl", text: "Pascal's triangle and the binomial theorem", size: 36 });
  const tm = (id, tex, at, size = 40, color, extra = {}) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}), ...extra });
  const rowTex = (n) => row(n).join("\\;\\;\\;\\;");
  for (let n = 0; n <= 5; n++) await tm(`r${n}`, rowTex(n), [640, 120 + n * 68], 46);
  await tm("rule", `\\color{${HEX.c}}{6} = \\color{${HEX.a}}{3} + \\color{${HEX.a}}{3}\\qquad\\text{each number is the sum of the two above}`, [640, 535], 36);
  await tm("sums", `1,\\;2,\\;4,\\;8,\\;16,\\;32 = 2^n`, [640, 600], 40, HEX.sum);
  for (const n of [2, 3, 4]) await tm(`e${n}`, `(a+b)^{${n}} = ${expand(n)}`, [640, 150 + (n - 2) * 95], 44);
  await tm("rowL", `\\text{row } 4:\\quad \\color{${HEX.c}}{1\\;\\;\\;4\\;\\;\\;6\\;\\;\\;4\\;\\;\\;1}`, [640, 470], 44);
  await tm("note", `\\text{powers of } a \\text{ go down, powers of } b \\text{ go up}`, [640, 570], 38, HEX.a);
  await tm("e5", `(a+b)^{5} = ${expand(5)}`, [640, 250], 42);
  await tm("row5", `\\text{row } 5:\\quad \\color{${HEX.c}}{1\\;\\;\\;5\\;\\;\\;10\\;\\;\\;10\\;\\;\\;5\\;\\;\\;1}`, [640, 370], 44);
  await tm("end", `\\text{row } n \\text{ gives the coefficients of } (a+b)^n`, [640, 520], 44, HEX.sum);

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, min_duration) => call("timeline_beat", { id, caption, steps, min_duration });
  await beat("B1", "Pascal's triangle starts with a 1 at the top. Every row starts and ends with 1.", [
    fi("ttl", 0), ...[0, 1, 2, 3, 4, 5].map((n) => wr(`r${n}`, 0.6 + n * 0.5, 0.6)),
  ], 6);
  await beat("B2", "Each number is the sum of the two above it: 3 + 3 = 6.", [wr("rule", 0, 1.8)], 5);
  await beat("B3", "Row n adds up to 2 to the n: 1, 2, 4, 8, 16, 32.", [fi("sums", 0, 0.8)], 5);
  await beat("B4", "Now expand brackets. (a+b) squared, cubed and to the fourth. Look at the coefficients.", [
    ...[0, 1, 2, 3, 4, 5].map((n) => fo(`r${n}`, 0)), fo("rule", 0), fo("sums", 0),
    wr("e2", 0.7, 1.5), wr("e3", 2.4, 1.8), wr("e4", 4.4, 2.0),
  ], 8);
  await beat("B5", "They are exactly row 4 of the triangle: 1, 4, 6, 4, 1.", [wr("rowL", 0, 1.8)], 5);
  await beat("B6", "In each term the power of a goes down and the power of b goes up.", [wr("note", 0, 1.5)], 5);
  await beat("B7", "So (a+b) to the fifth uses row 5: 1, 5, 10, 10, 5, 1.", [
    ...["e2", "e3", "e4", "rowL", "note"].map((o) => fo(o, 0)), wr("e5", 0.7, 2.2), wr("row5", 3.0, 1.8),
  ], 8);
  await beat("B8", "Recap: row n of Pascal's triangle gives the coefficients of (a+b) to the n.", [fo("e5", 0), fo("row5", 0), wr("end", 0.6, 1.8)], 6);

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
    await call("scene_save", { name: "eval_s10" });
    const src = join(root, "web/src/scenes/eval_s10.json");
    copyFileSync(src, join(here, "scene.json"));
    if (existsSync(src)) unlinkSync(src);
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s10.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/s10-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
