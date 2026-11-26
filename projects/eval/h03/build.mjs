// h03: chain rule and product rule, built only via lemma-mcp tool calls.
import { copyFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/h03");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { inner: "#ffd166", outer: "#58c4dd", muted: "#c9ced6", good: "#83e377", a: "#ff8a65" };
const col = (k, s) => `\\color{${HEX[k]}}{${s}}`;
let casChecked = 0;

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------------------------------------------------- CAS checks
  const cas = (a) => call("cas", a);
  const isTrue = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const ev = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const eqv = async (e, o) => { const r = await cas({ op: "equivalent", expr: e, other: o }); assert.ok(isTrue(r), `${e} vs ${o}: ${r}`); casChecked++; };
  const d1 = String(await cas({ op: "derivative", expr: "sin(x^2)" }));
  await eqv(d1, "cos(x^2)*2*x");
  await eqv("cos(x^2)*2*x", "2*x*cos(x^2)");
  const d2 = String(await cas({ op: "derivative", expr: "x^2*sin(x)" }));
  await eqv(d2, "2*x*sin(x) + x^2*cos(x)");
  // composition boxes: g(x)=x^2, f(u)=sin(u), at x=1.5 the output is sin(2.25)
  const u = await ev("x^2", { x: 1.5 });
  assert.equal(u, 2.25); casChecked++;
  assert.ok(Math.abs((await ev("sin(x^2)", { x: 1.5 })) - Math.sin(2.25)) < 1e-12); casChecked++;
  // chain rule numerically: derivative of sin(x^2) at 1.5 vs cos(2.25)*3 vs a central difference
  const exact = await ev("2*x*cos(x^2)", { x: 1.5 });
  const h = 1e-5, fd = (Math.sin((1.5 + h) ** 2) - Math.sin((1.5 - h) ** 2)) / (2 * h);
  assert.ok(Math.abs(exact - fd) < 1e-6, `${exact} vs ${fd}`); casChecked++;
  const ex2 = await ev("2*x*sin(x) + x^2*cos(x)", { x: 1.5 });
  const fd2 = (((1.5 + h) ** 2) * Math.sin(1.5 + h) - ((1.5 - h) ** 2) * Math.sin(1.5 - h)) / (2 * h);
  assert.ok(Math.abs(ex2 - fd2) < 1e-6, `${ex2} vs ${fd2}`); casChecked++;
  // inner derivative 2x and outer derivative cos
  await eqv(String(await cas({ op: "derivative", expr: "x^2" })), "2*x");
  await eqv(String(await cas({ op: "derivative", expr: "sin(u)", var: "u" })), "cos(u)");
  log(`CAS: d/dx sin(x^2) = ${d1}; d/dx x^2 sin x = ${d2}; ${casChecked} checks; values at 1.5: ${exact.toFixed(5)}, ${ex2.toFixed(5)}`);

  // ---------------------------------------------------------- scene
  await call("scene_new", {});
  await call("scene_settings", { title: "Chain rule and product rule" });
  await call("text_title", { text: "Chain rule and product rule", id: "ttl", size: 44 });

  // composition boxes (row y=215)
  const Y = 215;
  await call("text_math", { id: "cx", tex: "x", at: [110, Y], size: 52 });
  await call("shape_arrow", { id: "ar1", from: [150, Y], to: [290, Y], style: { color: HEX.muted, width: 3 } });
  await call("shape_rect", { id: "bg", at: [390, Y], width: 170, height: 110, style: { color: HEX.inner, width: 4 } });
  await call("text_math", { id: "tg", tex: col("inner", "(\\ \\cdot\\ )^2"), at: [390, Y], size: 46 });
  await call("shape_arrow", { id: "ar2", from: [480, Y], to: [580, Y], style: { color: HEX.muted, width: 3 } });
  await call("text_math", { id: "cu", tex: col("inner", "x^2"), at: [650, Y], size: 52 });
  await call("shape_arrow", { id: "ar3", from: [715, Y], to: [810, Y], style: { color: HEX.muted, width: 3 } });
  await call("shape_rect", { id: "bf", at: [910, Y], width: 170, height: 110, style: { color: HEX.outer, width: 4 } });
  await call("text_math", { id: "tf", tex: col("outer", "\\sin(\\ \\cdot\\ )"), at: [910, Y], size: 46 });
  await call("shape_arrow", { id: "ar4", from: [1000, Y], to: [1060, Y], style: { color: HEX.muted, width: 3 } });
  await call("text_math", { id: "co", tex: `\\sin(x^2)`, at: [1150, Y], size: 50 });
  await call("text_add", { id: "lin", text: "inner g", at: [390, Y + 90], size: 28, style: { color: HEX.inner } });
  await call("text_add", { id: "lou", text: "outer f", at: [910, Y + 90], size: 28, style: { color: HEX.outer } });

  // chain rule formula and the worked example
  await call("text_math", { id: "chain", tex: `\\frac{d}{dx}\\,${col("outer", "f")}(${col("inner", "g(x)")}) = \\id{o}{f'(g(x))}\\cdot\\id{i}{g'(x)}`, node_colors: { o: HEX.outer, i: HEX.inner }, at: [640, 400], size: 52 });
  await call("text_math", { id: "ex", tex: `\\frac{d}{dx}\\sin(x^2) = \\id{o}{\\cos(x^2)}\\cdot\\id{i}{2x} = 2x\\cos(x^2)`, node_colors: { o: HEX.outer, i: HEX.inner }, at: [640, 540], size: 52 });

  // product rule
  await call("text_math", { id: "prod", tex: `(uv)' = \\id{a}{u'v} + \\id{b}{uv'}`, node_colors: { a: HEX.a, b: HEX.good }, at: [640, 170], size: 64 });
  await call("text_math", { id: "uvdef", tex: `u = x^2, \\quad v = \\sin x`, at: [640, 290], size: 40, color: HEX.muted });
  await call("text_math", { id: "pex", tex: `\\frac{d}{dx}\\left(x^2\\sin x\\right) = \\id{a}{2x\\sin x} + \\id{b}{x^2\\cos x}`, node_colors: { a: HEX.a, b: HEX.good }, at: [640, 430], size: 52 });
  await call("text_add", { id: "mnem", text: "change the first, keep the second; keep the first, change the second", at: [640, 540], size: 30, style: { color: HEX.muted } });

  // recap
  await call("text_math", { id: "rc1", tex: `\\frac{d}{dx}\\,f(g(x)) = f'(g(x))\\,g'(x)`, at: [640, 230], size: 56 });
  await call("text_math", { id: "rc2", tex: `(uv)' = u'v + uv'`, at: [640, 400], size: 56 });

  // ---------------------------------------------------------- beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const hl = (target, parts, at, color = "#ffffff", duration = 1.0) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "A composite function is a chain of two steps: square x first, then take the sine.", [
    fi("ttl", 0, 0.5), fi("cx", 0.3), dr("ar1", 0.6, 0.4), dr("bg", 0.9, 0.6), fi("tg", 1.0), fi("lin", 1.2), dr("ar2", 1.6, 0.4),
    fi("cu", 1.9), dr("ar3", 2.3, 0.4), dr("bf", 2.6, 0.6), fi("tf", 2.7), fi("lou", 2.9), dr("ar4", 3.3, 0.4), fi("co", 3.6),
  ], { min_duration: 6 });
  await beat("B2", "Chain rule: differentiate the outer function, keep the inner one inside, then multiply by the inner derivative.", [
    wr("chain", 0.2, 2.0), hl("chain", ["o"], 3.0), hl("chain", ["i"], 4.2),
  ], { min_duration: 7 });
  await beat("B3", "For sin(x²): the outer derivative is cos(x²), the inner derivative is 2x.", [
    wr("ex", 0.2, 2.2), hl("ex", ["o"], 2.8, HEX.outer), hl("ex", ["i"], 3.8, HEX.inner),
  ], { min_duration: 7 });
  await beat("B4", "Product rule: for two functions multiplied, differentiate one factor at a time.", [
    fo("chain", 0), fo("ex", 0), fo("cx", 0), fo("ar1", 0), fo("bg", 0), fo("tg", 0), fo("lin", 0), fo("ar2", 0), fo("cu", 0), fo("ar3", 0), fo("bf", 0), fo("tf", 0), fo("lou", 0), fo("ar4", 0), fo("co", 0),
    wr("prod", 0.7, 1.6), fi("uvdef", 2.4),
  ], { min_duration: 6 });
  await beat("B5", "Example: x² sin x gives 2x sin x plus x² cos x.", [
    wr("pex", 0.2, 2.0), hl("pex", ["a"], 2.6, HEX.a), hl("pex", ["b"], 3.6, HEX.good), fi("mnem", 4.4),
  ], { min_duration: 7 });
  await beat("B6", "Chain rule for nesting, product rule for multiplying: together they cover most derivatives you will meet.", [
    fo("prod", 0), fo("uvdef", 0), fo("pex", 0), fo("mnem", 0), wr("rc1", 0.7, 1.8), wr("rc2", 2.6, 1.4),
  ], { min_duration: 6.5 });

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
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, duration: sum.data?.duration, casChecked }));

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!process.argv.includes("--sheet-only")) {
    await call("scene_save", { name: "eval_h03" });
    copyFileSync(join(root, "web/src/scenes/eval_h03.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/h03.mp4" });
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
