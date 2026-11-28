// h02 v3: Derivative as slope of the tangent (audience: higher; same as v2). Only prayog-mcp tool calls.
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const A = "#58c4dd", B = "#ffb74d", G = "#81c784", M = "#c9ced6";
const PI2 = 6.283185307179586;
let casCount = 0;

try {
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = async (a) => { casCount++; return call("cas", a); };
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const d = String(await cas({ op: "derivative", expr: "sin(x)" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d, other: "cos(x)" })), "d sin = cos");
  const c1 = await num("cos(x)", { x: 1 });
  let prev = Infinity;
  for (const h of [1, 0.1, 0.01, 0.001]) {
    const q = await num("(sin(x+h)-sin(x))/h", { x: 1, h });
    const err = Math.abs(q - c1);
    assert.ok(err < prev && err < h, `secant ${h}`);
    prev = err;
  }
  assert.ok(ok(await cas({ op: "equivalent", expr: "sin(x+h)-sin(x)", other: "sin(x)*(cos(h)-1)+cos(x)*sin(h)" })), "angle addition");
  assert.ok(Math.abs(await num("sin(h)/h", { h: 1e-4 }) - 1) < 1e-8, "sin h/h");
  assert.ok(Math.abs(await num("(cos(h)-1)/h", { h: 1e-4 })) < 1e-3, "(cos h-1)/h");
  assert.ok(Math.abs(await num("cos(x)", { x: Math.PI / 2 })) < 1e-12, "flat at pi/2");
  assert.ok(Math.abs(await num("sin(x)", { x: Math.PI / 2 }) - 1) < 1e-12, "peak at pi/2");
  log(`CAS ok (${casCount} calls); d=${d}; cos(1)=${c1.toFixed(6)}`);

  await call("scene_new", { title: "Derivative as the slope of the tangent" });
  await call("scene_settings", { audience: "higher" });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const tw = (v, to, at, duration, ease) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ...(ease ? { ease } : {}) }, at });
  const pu = (target, at, duration = 0.6) => ({ tool: "anim_pulse", args: { target, duration, factor: 1.6 }, at });
  const L = Math.PI;
  const P = (v) => v.toFixed(5);
  const dot = (id, graph, x, col, r = 12) => call("graph_point_on", { id, graph, x, radius: r, style: { color: col, fill: col, fill_opacity: 1 } });

  await call("var_add", { name: "h", value: 2 });
  await call("var_add", { name: "s", value: -5.7 });

  await call("text_math", { id: "q", tex: `\\color{${B}}{\\text{slope at a point}\\ =\\ ?}`, at: [640, 360], size: 120 });

  // ---- beat A: secant -> tangent, full frame, live readout
  await call("layout_axes", { id: "a1", rect: [30, 90, 860, 540], x_range: [-3.5, 3.5, 1], y_range: [-1.5, 1.5, 1], tick_label_size: 28 });
  await call("graph_function", { id: "f1", on: "a1", expr: "sin(x)", style: { color: "accent", width: 7 } });
  await call("graph_secant", { id: "sec", graph: "f1", x1: 1, x2: "1+h", extend: 0.5, style: { color: B, width: 5 } });
  await call("graph_slope_triangle", { id: "tri", graph: "f1", x: 1, dx: "h", style: { color: G, width: 4, fill: G, fill_opacity: 0.25 } });
  await dot("p1", "f1", 1, A);
  await dot("p2", "f1", "1+h", B);
  await call("text_math", { id: "r0", tex: `\\color{${B}}{\\frac{\\Delta y}{\\Delta x}=\\frac{f(1+h)-f(1)}{h}}`, at: [1085, 170], size: 38 });
  await call("text_value", { id: "r1", template: "h = {h:.3f}", at: [1085, 290], size: 48, style: { color: G } });
  await call("text_value", { id: "r2", template: "slope {(sin(1+h)-sin(1))/h:.4f}", at: [1085, 380], size: 42, style: { color: B } });
  await call("text_math", { id: "r3", tex: `\\color{${A}}{\\text{target }${Math.cos(1).toFixed(4)}}`, at: [1085, 480], size: 42 });
  const idsA = ["a1", "f1", "sec", "tri", "p1", "p2", "r0", "r1", "r2", "r3"];

  // ---- beat B: tangent rides, f' traced below, connector line
  await call("layout_axes", { id: "bt", rect: [30, 80, 1220, 300], x_range: [-6.6, 6.6, L], y_range: [-1.5, 1.5, 1], tick_format: "pi", tick_label_size: 26 });
  await call("layout_axes", { id: "bb", rect: [30, 380, 1220, 270], x_range: [-6.6, 6.6, L], y_range: [-1.5, 1.5, 1], tick_format: "pi", tick_label_size: 26 });
  await call("graph_function", { id: "f2", on: "bt", expr: "sin(x)", style: { color: "accent", width: 7 } });
  await call("graph_derivative", { id: "fd", of: "f2", on: "bb", helper: true });
  await call("graph_trace", { id: "trc", graph: "fd", x_from: -6.6, x_to: "s", style: { color: B, width: 7 } });
  await call("graph_tangent", { id: "tg", graph: "f2", x: "s", length: 230, style: { color: G, width: 5 } });
  await dot("q1", "f2", "s", G);
  await call("graph_vline", { id: "vt", on: "bt", x: "s", style: { color: M, width: 3, dash: true } });
  await call("graph_vline", { id: "vb", on: "bb", x: "s", style: { color: M, width: 3, dash: true } });
  await dot("q2", "fd", "s", B);
  await call("text_math", { id: "lf", tex: `\\color{${A}}{f=\\sin x}`, at: [140, 100], size: 40 });
  await call("text_math", { id: "ld", tex: `\\color{${B}}{f'=\\cos x}`, at: [140, 640], size: 40 });
  const idsB = ["bt", "bb", "f2", "trc", "tg", "q1", "vt", "vb", "q2", "lf", "ld"];

  // ---- recap: formula left, curve + tangent right
  await call("layout_axes", { id: "rax", rect: [630, 110, 600, 470], x_range: [-7, 7, L], y_range: [-1.5, 1.5, 1], tick_format: "pi", tick_label_size: 24 });
  await call("graph_function", { id: "rf", on: "rax", expr: "sin(x)", style: { color: "accent", width: 7 } });
  await call("graph_tangent", { id: "rt", graph: "rf", x: 1, length: 300, style: { color: B, width: 6 } });
  await call("graph_tangent_triangle", { id: "rtri", graph: "rf", x: 1, run: 1.2, labels: false, style: { color: G } });
  await dot("rp", "rf", 1, B, 11);
  await call("text_equation", { id: "lim", tex: true, at: [310, 300], size: 58, line_height: 170, lines: [
    `\\color{${B}}{f'(x)}=\\lim_{h\\to 0}\\frac{f(x+h)-f(x)}{h}`,
    `(\\sin x)'=\\color{${G}}{\\cos x}`,
  ], align_on: "=" });

  await call("timeline_beat", { id: "I1", start: "end", caption: "How steep is a curve?", steps: [fi("q", 0, 0.3)], min_duration: 1.5 });
  await call("timeline_beat", { id: "A1", start: "end", caption: "Slide the second point in: the secant becomes the tangent.",
    steps: [fo("q", 0, 0.4), ...idsA.slice(0, 5).map((x, i) => fi(x, 0.2 + 0.1 * i, 0.5)), fi("p2", 0.6, 0.4), ...["r0", "r1", "r2", "r3"].map((x, i) => fi(x, 0.8 + 0.2 * i, 0.5)), tw("h", 0.01, 1.8, 6, "smooth")], min_duration: 9 });
  const stops = [-1.5 * L, -0.5 * L, 0.5 * L, 1.5 * L];
  const stepsB = [...idsA.map((x) => fo(x, 0, 0.5)), ...["bt", "bb", "f2"].map((x) => fi(x, 0.4, 0.5)), ...["lf", "ld"].map((x) => fi(x, 0.6, 0.5)), ...["trc", "tg", "q1", "vt", "vb", "q2"].map((x) => fi(x, 1.0, 0.4))];
  let t0 = 1.6, cur = -5.7;
  stops.forEach((st) => { const dur = (st - cur) / 2.6; stepsB.push(tw("s", st, t0, dur, "linear")); t0 += dur; stepsB.push(pu("q1", t0 + 0.1), pu("q2", t0 + 0.1)); t0 += 0.9; cur = st; });
  stepsB.push(tw("s", 5.6, t0, (5.6 - cur) / 2.6, "linear"));
  await call("timeline_beat", { id: "B1", start: "end", caption: "The tangent rides along; its slope traces $f'$. Flat tangent, $f'=0$.", steps: stepsB, min_duration: t0 + 2 });
  await call("timeline_beat", { id: "E1", start: "end", caption: "$f'(x)=\\lim_{h\\to 0}\\frac{f(x+h)-f(x)}{h}$ is the slope of the tangent.",
    steps: [...idsB.map((x) => fo(x, 0, 0.5)), fi("rax", 0.4, 0.5), fi("rf", 0.5, 0.8), fi("rt", 1.0, 0.5), fi("rp", 1.0, 0.5), fi("rtri", 1.2, 0.5), fi("lim", 0.6, 0.9)], min_duration: 6 });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const lf = await call("lint_scene", {});
  writeFileSync(join(here, "lint.json"), JSON.stringify(lf.data ?? lf, null, 1));
  log(`final lint clean: ${lf.data?.clean}`);
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/h02/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/h02.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ runLog }, null, 1));
  c.close();
}
