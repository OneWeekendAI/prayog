// h06: Differential equations: exponential growth y' = ky and slope fields, built only through lemma-mcp tool calls.
// node projects/curriculum/h06/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/h06");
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
const HEX = { pos: "#58c4dd", neg: "#ff8a65", zero: "#c9ced6", cur: "#ffd166", good: "#83e377", muted: "#c9ced6", k: "#ba68c8" };
const K = 0.5;

try {
  // ============================================================ 0. orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Differential equations: exponential growth and slope fields", length: "45s", audience: "senior high school" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "lemma://catalog" });
  const sg = await c.request("resources/read", { uri: "lemma://style-guide" });
  log(`catalog ${cat.contents[0].text.length} chars, style guide ${sg.contents[0].text.length} chars`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  // y = C e^{kt}  =>  y' = k C e^{kt} = k y  (t is written x in the CAS)
  const d = String(await cas({ op: "derivative", expr: "C*exp(k*x)", var: "x" }));
  assert.ok(yes(await cas({ op: "equivalent", expr: d, other: "k*(C*exp(k*x))" })), `y' = ky: ${d}`);
  const d2 = String(await cas({ op: "derivative", expr: "0.8*exp(0.5*x)", var: "x" }));
  assert.ok(yes(await cas({ op: "equivalent", expr: d2, other: "0.5*(0.8*exp(0.5*x))" })), `specific curve: ${d2}`);
  // slope readouts for k = 1/2: slope = y/2
  for (const [y, m] of [[2, 1], [0, 0], [-2, -1], [4, 2]]) assert.ok(near(await ev("0.5*y", { y }), m), `slope at y=${y}`);
  // y(0) = C
  assert.ok(near(await ev("1.6*exp(0.5*x)", { x: 0 }), 1.6), "y(0)=C");
  // curve slope equals field slope at sample points
  for (const [C, t] of [[0.8, 1], [1.6, -1], [-0.8, 2]]) {
    const dy = await ev(String(await cas({ op: "derivative", expr: `${C}*exp(0.5*x)`, var: "x" })), { x: t });
    assert.ok(near(dy, 0.5 * (await ev(`${C}*exp(0.5*x)`, { x: t }))), `tangent matches field C=${C}`);
  }
  // k>0 grows, k<0 decays: e^{kt} at t=2
  assert.ok((await ev("exp(1*x)", { x: 2 })) > 1 && (await ev("exp(-1*x)", { x: 2 })) < 1, "growth/decay");
  log("CAS: d/dt(Ce^{kt}) = kCe^{kt} = ky (symbolic + numeric), slope y/2 at y=2,0,-2,4 = 1,0,-1,2, y(0)=C, tangents match field, growth/decay");

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Exponential growth and slope fields",
    recap: false,
    beats: [{
      title: "The question",
      caption: "A population grows at a rate proportional to its size. What do the solutions look like?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\text{rate of growth} \\propto \\text{size:}\\qquad \\color{${HEX.cur}}{y' = k\\,y}`, at: [640, 330], size: 52 } },
        { tool: "anim_write", args: { target: "q", duration: 1.8 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  const AX = [70, 110, 560, 470], XR = [-3, 3], YR = [-4, 4];
  await call("layout_axes", { id: "ax", x_range: [XR[0], XR[1], 1], y_range: [YR[0], YR[1], 2], rect: AX });
  await call("text_math", { id: "axT", tex: "t", at: [650, 345], size: 28, color: HEX.muted });
  await call("text_math", { id: "axY", tex: "y", at: [345, 98], size: 28, color: HEX.muted });
  // slope field: unit-length (28 px) segments centred on a grid, slope = K*y
  const sx = AX[2] / (XR[1] - XR[0]), sy = AX[3] / (YR[1] - YR[0]), L = 28;
  const segs = [];
  for (let i = -3; i <= 3; i++) for (let j = -4; j <= 4; j++) {
    const t = i * 0.8, y = j * 0.8, m = K * y;
    const vx = sx, vy = sy * m, n = Math.hypot(vx, vy);
    const dx = (L * vx) / n / sx, dy = (L * vy) / n / sy;
    const id = `s_${i + 3}_${j + 4}`;
    const color = j > 0 ? HEX.pos : j < 0 ? HEX.neg : HEX.zero;
    await call("shape_segment", { id, space: "ax", from: [+(t - dx).toFixed(4), +(y - dy).toFixed(4)], to: [+(t + dx).toFixed(4), +(y + dy).toFixed(4)], style: { color, width: 3 } });
    segs.push(id);
  }
  // solution curves y = C e^{kt}
  const Cs = [[0.8, "c1"], [0.3, "c2"], [-0.3, "c3"], [-0.8, "c4"], [1.6, "c5"]];
  for (const [C, id] of Cs) await call("graph_function", { id, on: "ax", expr: `${C}*exp(${K}*x)`, style: { color: HEX.cur, width: 5 } });

  const RX = 950;
  await call("text_equation", { id: "r0", tex: true, align_on: "=", at: [RX, 190], size: 42, line_height: 80, lines: [
    `\\color{${HEX.cur}}{y'} = \\color{${HEX.cur}}{k\\,y}`,
    `k = \\tfrac12`,
    `\\text{slope at } (t, y) = \\tfrac{y}{2}`,
  ] });
  await call("text_equation", { id: "r1", tex: true, at: [RX, 470], size: 38, line_height: 66, lines: [
    `\\color{${HEX.pos}}{y = 4 \\ \\Rightarrow\\ \\text{slope } 2}`,
    `\\color{${HEX.zero}}{y = 0 \\ \\Rightarrow\\ \\text{slope } 0}`,
    `\\color{${HEX.neg}}{y = -4 \\ \\Rightarrow\\ \\text{slope } -2}`,
  ] });
  await call("text_math", { id: "fam", tex: `y = C\\,e^{kt}`, at: [RX, 190], size: 56, color: HEX.cur });
  await call("text_math", { id: "famN", tex: `\\text{one curve for each constant } C`, at: [RX, 290], size: 32, color: HEX.muted });
  await call("text_equation", { id: "chk", tex: true, align_on: "=", at: [RX, 460], size: 42, line_height: 78, lines: [
    `y = C\\,e^{kt}`,
    `y' = k\\,\\id{ce}{C\\,e^{kt}}`,
    `{} = k\\,\\id{yy}{y}`,
  ] });
  await call("text_math", { id: "dec", tex: `\\color{${HEX.pos}}{k>0:\\ \\text{growth}} \\qquad \\color{${HEX.neg}}{k<0:\\ \\text{decay}}`, at: [RX, 470], size: 34 });
  await call("text_math", { id: "y0", tex: `y(0) = C`, at: [RX, 330], size: 44, color: HEX.good });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, parts, at, color = HEX.k, duration = 1.2) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const fieldSteps = (fn, at, lag = 0.03) => ({ tool: "timeline_stagger", args: { tool: fn, targets: segs, lag, args: { duration: 0.5 } }, at });

  await beat("B2", "The equation gives a slope at every point (t, y): here the slope is y/2.", [
    fo("q", 0),
    dr("ax", 0.4, 0.8), fi("axT", 0.9), fi("axY", 0.9),
    wr("r0", 1.2, 2.4),
  ], { min_duration: 6 });
  // staggered field reveal as its own step inside B3 (many targets)
  await beat("B3", "Draw a short tick with that slope at each grid point: this is the slope field. Steeper higher up, flat on y = 0, falling below.", [
    { tool: "anim_fade_in", args: { target: segs[0], duration: 0.1 }, at: 0 },
    ...segs.slice(1).map((s, i) => fi(s, (i + 1) * 0.04, 0.4)),
    wr("r1", 3.0, 2.6),
  ], { min_duration: 8 });
  await beat("B4", "A solution is a curve that follows these slopes everywhere. Each starting value gives its own curve.", [
    fo("r0", 0), fo("r1", 0),
    ...Cs.map(([, id], i) => dr(id, 0.5 + i * 0.7, 1.3)),
    wr("fam", 3.0, 1.2), fi("famN", 4.2),
  ], { min_duration: 8 });
  await beat("B5", "Check it: the derivative of C e to the kt is k times y, so every such curve solves y' = ky.", [
    fo("famN", 0), fo("fam", 0),
    wr("chk", 0.6, 3.2), hl("chk.l1", ["ce"], 4.0), hl("chk.l2", ["yy"], 4.6, HEX.cur),
  ], { min_duration: 8 });
  await beat("B6", "The constant C is the starting value y(0). If k > 0 it grows exponentially; if k < 0 it decays.", [
    fo("chk", 0), wr("fam", 0.6, 1.2), wr("y0", 1.8, 1.0), fi("dec", 3.0, 0.8),
  ], { min_duration: 8 });

  // ============================================================ 5. quality loop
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
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""} ${JSON.stringify(f2.data?.remaining ?? []).slice(0, 600)}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ============================================================ 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "h06" });
    copyFileSync(join(root, "web/src/scenes/h06.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/h06.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/h06.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/h06-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
