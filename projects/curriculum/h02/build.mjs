// h02: derivative as slope of the tangent, built only via lemma-mcp tool calls.
import { copyFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/h02");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { f: "#58c4dd", sec: "#ffd166", d: "#83e377", muted: "#c9ced6", bad: "#ff8a65" };
const casResult = {};

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------------------------------------------------- CAS checks (f = x^2/2)
  const cas = (a) => call("cas", a);
  const isTrue = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const d = String(await cas({ op: "derivative", expr: "x^2/2" }));
  assert.ok(isTrue(await cas({ op: "equivalent", expr: d, other: "x" })), `f' = ${d}`);
  const sl = String(await cas({ op: "simplify", expr: "(((a+h)^2/2) - (a^2/2))/h" }));
  assert.ok(isTrue(await cas({ op: "equivalent", expr: "(((a+h)^2/2) - (a^2/2))/h", other: "a + h/2" })), `secant slope = ${sl}`);
  // readouts: secant slope at a=1 for h=1.5, 0.5, 0.01 ; tangent slope f'(1)=1
  const ev = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const s1 = await ev("a + h/2", { a: 1, h: 1.5 }), s2 = await ev("a + h/2", { a: 1, h: 0.5 }), s3 = await ev("a + h/2", { a: 1, h: 0.01 });
  assert.deepEqual([s1, s2, s3], [1.75, 1.25, 1.005]);
  const raw = await ev("(((a+h)^2/2) - (a^2/2))/h", { a: 1, h: 0.01 });
  assert.ok(Math.abs(raw - 1.005) < 1e-9);
  assert.equal(await ev("x", { x: 1 }), 1);
  assert.equal(await ev("x", { x: 2.5 }), 2.5);
  const lim = String(await cas({ op: "limit", expr: "(((a+h)^2/2) - (a^2/2))/h", var: "h", to: "0" }).catch((e) => "ERR " + e.message.slice(0, 120)));
  log(`derivative ${d}; secant slope simplifies to ${sl}; readouts ${s1}, ${s2}, ${s3}; limit h->0: ${lim}`);
  casResult.ok = true;

  // ---------------------------------------------------------- scene
  await call("scene_new", {});
  await call("scene_settings", { title: "Derivative as the slope of the tangent" });
  await call("var_add", { name: "A", value: 1 });
  await call("var_add", { name: "H", value: 1.5 });
  await call("text_title", { text: "Derivative as the slope of the tangent", id: "ttl", size: 44 });

  await call("layout_axes", { id: "axL", x_range: [-1, 3, 1], y_range: [-1, 5, 1], rect: [60, 130, 560, 410] });
  await call("graph_function", { id: "fG", on: "axL", expr: "x^2/2", style: { color: HEX.f, width: 5 } });
  await call("text_math", { id: "fL", tex: `\\color{${HEX.f}}{f(x)=\\tfrac{x^2}{2}}`, at: [200, 190], size: 34 });
  await call("graph_point_on", { id: "P", graph: "fG", x: "A", radius: 8, style: { color: "#ffffff" } });
  await call("graph_point_on", { id: "Q", graph: "fG", x: "A+H", radius: 8, style: { color: HEX.sec } });
  await call("graph_secant", { id: "sec", graph: "fG", x1: "A", x2: "A+H", extend: 0.35, style: { color: HEX.sec, width: 4 } });
  await call("text_value", { id: "slope", template: "slope = {A+H/2:.2f}", at: [930, 470], size: 40, style: { color: HEX.sec } });
  await call("text_value", { id: "hv", template: "h = {H:.2f}", at: [930, 410], size: 34, style: { color: HEX.muted } });
  await call("text_math", { id: "rise", tex: `\\text{slope of } PQ = \\frac{f(a+h)-f(a)}{h}`, at: [930, 250], size: 40, color: HEX.sec });
  await call("text_math", { id: "lim", tex: `\\color{${HEX.d}}{f'(a)} = \\lim_{h\\to 0}\\frac{f(a+h)-f(a)}{h}`, at: [930, 250], size: 42 });
  await call("text_math", { id: "res", tex: `f'(a)=a \\;\\Rightarrow\\; f'(1)=1`, at: [930, 340], size: 38, color: HEX.d });

  await call("layout_axes", { id: "axR", x_range: [-1, 3, 1], y_range: [-1, 5, 1], rect: [700, 130, 540, 410] });
  await call("graph_derivative", { id: "dG", of: "fG", on: "axR", style: { color: HEX.d, width: 5 } });
  await call("text_math", { id: "dL", tex: `\\color{${HEX.d}}{f'(x)=x}`, at: [830, 190], size: 34 });
  await call("graph_point_on", { id: "Pd", graph: "dG", x: "A", radius: 8, style: { color: HEX.d } });
  await call("graph_tangent", { id: "tan", graph: "fG", x: "A", length: 170, style: { color: HEX.sec, width: 4 } });

  // ---------------------------------------------------------- beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const tw = (v, to, duration, at, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "Pick a point P on the curve and a second point Q, a distance h away. The line PQ is a secant.", [
    fi("ttl", 0, 0.6), dr("axL", 0, 0.8), dr("fG", 0.6, 1.2), fi("fL", 1.0), fi("P", 1.8), fi("Q", 2.3), dr("sec", 2.4, 0.8),
  ], { min_duration: 5.5 });
  await beat("B2", "Its slope is rise over run.", [
    fi("rise", 0, 0.9), fi("hv", 0.8), fi("slope", 0.8),
  ], { min_duration: 3 });
  await beat("B3", "Slide Q toward P: h shrinks and the secant settles into the tangent.", [
    tw("H", 0.01, 4, 0.2),
  ], { min_duration: 5 });
  await beat("B4", "That limit is the derivative: the slope of the tangent at P.", [
    fo("rise", 0), fo("hv", 0), fi("lim", 0.6, 1.0), fi("res", 1.8, 0.8),
  ], { min_duration: 4.5 });
  await beat("B5", "Move P along the curve. Plotting the tangent slope at each point draws the graph of f'.", [
    fo("lim", 0), fo("res", 0), fo("sec", 0), fo("Q", 0), fi("tan", 0.3),
    fo("slope", 0), dr("axR", 0.3, 0.8), dr("dG", 0.9, 1.3), fi("dL", 0.9), fi("Pd", 2.0),
    tw("A", -0.6, 1.4, 2.2), tw("A", 2.6, 4.0, 3.8),
  ], { min_duration: 8.5 });
  await beat("B6", "At every x, f'(x) is the slope of the tangent: here f'(x) = x.", [
    { tool: "anim_pulse", args: { target: "dL" }, at: 0.5 },
  ], { min_duration: 4 });

  // ---------------------------------------------------------- quality loop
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
  log(`retime: ${rt.summary ?? ""}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) { await call("lesson_autofix", {}); l2 = await lintLog(`autofix pass ${i + 2}`); }
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, duration: sum.data?.duration }));

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!process.argv.includes("--sheet-only")) {
    await call("scene_save", { name: "eval_h02" });
    copyFileSync(join(root, "web/src/scenes/eval_h02.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/h02.mp4" });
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
