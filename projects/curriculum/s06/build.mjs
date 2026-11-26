// s06: Arithmetic and geometric series, built only through lemma-mcp tool calls.
//   node projects/curriculum/s06/build.mjs [--sheet-only]
import { copyFileSync, writeFileSync, existsSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/s06");
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { a: "#58c4dd", acc: "#ffd166", good: "#81c784", muted: "#c9ced6", warn: "#ff8a65", d: "#ba68c8" };

try {
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });

  // ---------------- CAS checks
  const cas = (args) => call("cas", args);
  const isTrue = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  assert.equal(await ev("n*(n+1)/2", { n: 5 }), 15);       // 1+2+3+4+5
  assert.equal(await ev("n*(n+1)", { n: 5 }), 30);         // the 5 x 6 rectangle
  assert.equal(await ev("n*(n+1)/2", { n: 100 }), 5050);
  // induction step: S(n+1) - S(n) = n+1
  assert.ok(isTrue(await cas({ op: "equivalent", expr: "(n+1)*(n+2)/2 - n*(n+1)/2", other: "n+1" })));
  // 2*S(n) = n(n+1): staircase + flipped staircase
  assert.ok(isTrue(await cas({ op: "equivalent", expr: "2*(n*(n+1)/2)", other: "n*(n+1)" })));
  // geometric: partial sums 1 - 1/2^n, step adds 1/2^(n+1), sum -> a/(1-r) = 1 for a=r=1/2
  assert.ok(isTrue(await cas({ op: "equivalent", expr: "(1-1/2^(n+1)) - (1-1/2^n)", other: "1/2^(n+1)" })));
  assert.equal(await ev("a/(1-r)", { a: 0.5, r: 0.5 }), 1);
  assert.ok(isTrue(await cas({ op: "equivalent", expr: "a*(1-r^n)/(1-r)", other: "a + r*a*(1-r^(n-1))/(1-r)" })));
  const partial6 = await ev("1-1/2^n", { n: 6 });
  log(`CAS ok; S5=15, S100=5050, geometric S6=${partial6}, limit=1`);

  // ---------------- scene
  await call("scene_new", {});
  await call("scene_settings", { title: "Arithmetic and geometric series" });
  const tx = (id, text, at, size = 40, color) => call("text_add", { id, text, at, size, style: color ? { color } : undefined });

  await tx("titleA", "Arithmetic series", [640, 70], 46, HEX.acc);
  await tx("titleB", "Geometric series", [640, 70], 46, HEX.acc);

  // staircase: n = 5, cell 56; blue rows from the left, orange complement from the right
  const S = 66, X0 = 110, Y0 = 130, N = 5;
  const cell = (id, col, row, color) => call("shape_rect", { id, at: [X0 + col * S + S / 2, Y0 + row * S + S / 2], width: S - 4, height: S - 4, style: { color, fill: color, fill_opacity: 0.85, width: 0 } });
  const blue = [], orange = [];
  for (let r = 0; r < N; r++) {
    for (let k = 0; k <= r; k++) { const id = `b${r}_${k}`; await cell(id, k, r, HEX.a); blue.push([r, id]); }
    for (let k = r + 1; k <= N; k++) { const id = `o${r}_${k}`; await cell(id, k, r, HEX.warn); orange.push(id); }
  }
  await call("text_math", { id: "e1", tex: `\\color{${HEX.a}}{1+2+3+4+5} = 15`, at: [930, 200], size: 46 });
  await call("text_math", { id: "e2", tex: `2S = \\color{${HEX.warn}}{5} \\times \\color{${HEX.warn}}{6} = 30`, at: [930, 340], size: 46 });
  await call("text_math", { id: "e3", tex: `1+2+\\cdots+n = \\frac{n(n+1)}{2}`, at: [640, 575], size: 54, color: HEX.acc });

  // geometric bar of length 1000 from x=140
  const BX = 140, BW = 1000, BY = 230, BH = 110;
  await call("shape_rect", { id: "bar", at: [BX + BW / 2, BY + BH / 2], width: BW, height: BH, style: { color: HEX.muted, width: 3 } });
  let x = BX; const pieces = [];
  for (let k = 1; k <= 6; k++) {
    const w = BW / 2 ** k, id = `p${k}`;
    await call("shape_rect", { id, at: [x + w / 2, BY + BH / 2], width: w - 3, height: BH - 6, style: { color: k % 2 ? HEX.a : HEX.good, fill: k % 2 ? HEX.a : HEX.good, fill_opacity: 0.85, width: 0 } });
    pieces.push(id); x += w;
  }
  await call("text_math", { id: "one", tex: "1", at: [BX + BW + 40, BY + BH / 2 + 10], size: 50, color: HEX.muted });
  const labs = [["\\frac12", 1], ["\\frac14", 2], ["\\frac18", 3], ["\\frac1{16}", 4]];
  let lx = BX;
  for (const [t, k] of labs) {
    const w = BW / 2 ** k;
    await call("text_math", { id: `l${k}`, tex: t, at: [lx + w / 2, BY - 40], size: 40, color: k % 2 ? HEX.a : HEX.good });
    lx += w;
  }
  await call("text_math", { id: "g1", tex: `\\frac12+\\frac14+\\frac18+\\frac1{16}+\\cdots = 1`, at: [640, 440], size: 54 });
  await call("text_math", { id: "g2", tex: `a + ar + ar^2 + \\cdots = \\frac{a}{1-r} \\quad (|r|<1)`, at: [640, 560], size: 50, color: HEX.acc });

  // ---------------- beats
  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "A series adds up a pattern of numbers. Stack 1, 2, 3, 4, 5 into a staircase.", [
    fi("titleA", 0),
    ...blue.map(([r, id], i) => fi(id, 0.5 + r * 0.55, 0.4)),
    wr("e1", 3.4, 1.2),
  ], { min_duration: 5.5 });
  await beat("B2", "Flip a copy and fit it on: the two staircases make a 5 by 6 rectangle of 30 squares.", [
    ...orange.map((id, i) => fi(id, 0.2 + (i % 5) * 0.1, 0.6)),
    wr("e2", 1.4, 1.4),
  ], { min_duration: 5.5 });
  await beat("B3", "One staircase is half the rectangle. In general, $1 + 2 + \\cdots + n = \\frac{n(n+1)}{2}$.", [
    wr("e3", 0.2, 1.8),
    { tool: "anim_pulse", args: { target: "e3" }, at: 2.4 },
  ], { min_duration: 5.5 });
  await beat("B4", "Geometric series: each term is a fixed multiple of the last. Cut a bar in half, then half of what is left.", [
    fo("titleA", 0), ...blue.map(([, id]) => fo(id, 0)), ...orange.map((id) => fo(id, 0)), fo("e1", 0), fo("e2", 0), fo("e3", 0),
    fi("titleB", 0.6), fi("bar", 0.6),
    ...pieces.map((id, i) => fi(id, 1.2 + i * 0.55, 0.45)), fi("one", 1.2),
    ...labs.map(([, k]) => fi(`l${k}`, 1.2 + (k - 1) * 0.55, 0.45)),
  ], { min_duration: 6.5 });
  await beat("B5", "The pieces $\\frac{1}{2}, \\frac{1}{4}, \\frac{1}{8}, \\ldots$ never overshoot the bar and fill it: the sum is 1.", [
    wr("g1", 0.2, 2),
    { tool: "anim_pulse", args: { target: "g1" }, at: 2.6 },
  ], { min_duration: 5.5 });
  await beat("B6", "For a first term $a$ and ratio $r$ with $|r| < 1$, the sum is $\\frac{a}{1 - r}$. Here $a = r = \\frac{1}{2}$ gives 1.", [
    wr("g2", 0.2, 2.2),
  ], { min_duration: 5.5 });

  // ---------------- quality loop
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
    await call("scene_save", { name: "eval_s06" });
    const copy = join(root, "web/src/scenes/eval_s06.json");
    if (existsSync(copy)) { copyFileSync(copy, join(here, "scene.json")); unlinkSync(copy); }
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s06.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/s06-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
