// h01 v3: Limits. Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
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

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = (a) => call("cas", a);
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  assert.ok(ok(await cas({ op: "equivalent", expr: "sin(-x)/(-x)", other: "sin(x)/x" })), "even");
  for (const x of [0.5, 0.1, 0.01]) {
    const r = await num("sin(x)/x", { x }), l = await num("sin(x)/x", { x: -x });
    assert.ok(Math.abs(r - Math.sin(x) / x) < 1e-9 && Math.abs(l - r) < 1e-12 && Math.abs(1 - r) < x * x / 6 + 1e-9, `val ${x}`);
  }
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "sin(x)" })), other: "cos(x)" })), "d sin");
  assert.equal(Math.round(await num("cos(x)", { x: 0 })), 1);
  // degrees: sin(x deg)/x -> pi/180
  const k = await num("pi/180");
  assert.ok(Math.abs(k - 0.017453292519943295) < 1e-12, "pi/180");
  const nearDeg = await num("sin(x*pi/180)/x", { x: 0.001 });
  assert.ok(Math.abs(nearDeg - k) < 1e-9, "degree limit numeric");
  // squeeze cos x <= sin x/x <= 1 at x=0.7
  const s = await num("sin(x)/x", { x: 0.7 }), cs = await num("cos(x)", { x: 0.7 });
  assert.ok(cs <= s && s <= 1, "squeeze");
  log("CAS ok", k.toFixed(6));

  // ---- audience first, then the lesson
  await call("scene_new", { title: "Limits from both sides" });
  await call("scene_settings", { audience: "higher" });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });

  await call("lesson_storyboard", {
    title: "Limits: approaching from both sides",
    append: true, title_card: false, recap: false, show_titles: false,
    beats: [
      {
        caption: "What happens as $x\\to 0$?",
        steps: [
          { tool: "text_math", args: { id: "q", tex: "\\lim_{x\\to 0}\\ \\frac{\\sin x}{x}", at: [640, 300], size: 120 } },
          { tool: "anim_fade_in", args: { target: "q", duration: 0.3 }, at: 0 },
        ],
      },
    ],
  });

  // approach beat: full-width plot + live readouts
  await call("var_add", { name: "t", value: 3 });
  await call("layout_axes", { id: "ax1", rect: [50, 110, 840, 500], x_range: [-6.28318531, 6.28318531, 1.57079633], y_range: [-0.5, 1.25, 0.5], tick_format: "auto", tick_label_size: 26 });
  await call("graph_function", { id: "f1", on: "ax1", expr: "sin(x)/x", style: { color: A, width: 7 } });
  await call("graph_vline", { id: "v0", on: "ax1", x: 0, style: { color: M, width: 2, dash: true } }).catch(() => {});
  await call("graph_point_on", { id: "pl", graph: "f1", x: "-t", radius: 12, style: { color: A, fill: A, fill_opacity: 1 } });
  await call("graph_point_on", { id: "pr", graph: "f1", x: "t", radius: 12, style: { color: B, fill: B, fill_opacity: 1 } });
  await call("graph_point_on", { id: "h1", graph: "f1", x: 0.0001, radius: 11, style: { color: G, width: 5, fill_opacity: 0 } });
  await call("text_math", { id: "rl0", tex: `\\color{${A}}{\\text{from the left}}`, at: [1090, 150], size: 40 });
  await call("text_value", { id: "rl1", template: "x = {-t:.3f}", at: [1090, 215], size: 44, style: { color: A } });
  await call("text_value", { id: "rl2", template: "f = {sin(t)/t:.4f}", at: [1090, 275], size: 44, style: { color: A } });
  await call("text_math", { id: "rr0", tex: `\\color{${B}}{\\text{from the right}}`, at: [1090, 370], size: 40 });
  await call("text_value", { id: "rr1", template: "x = {t:.3f}", at: [1090, 435], size: 44, style: { color: B } });
  await call("text_value", { id: "rr2", template: "f = {sin(t)/t:.4f}", at: [1090, 495], size: 44, style: { color: B } });
  await call("text_math", { id: "rq", tex: `\\color{${G}}{f(0)=\\tfrac{0}{0}\\ ?\\ \\to\\ 1}`, at: [1090, 575], size: 44 });
  await call("var_add", { name: "u", value: 1.8 });

  // squeeze beat: cos x <= sin x / x <= 1
  await call("layout_axes", { id: "ax2", rect: [60, 110, 780, 500], x_range: [-3.14159265, 3.14159265, 1.57079633], y_range: [-0.5, 1.25, 0.5], tick_format: "auto", tick_label_size: 26 });
  await call("graph_function", { id: "top", on: "ax2", expr: "1", style: { color: G, width: 5 } });
  await call("graph_function", { id: "bot", on: "ax2", expr: "cos(x)", style: { color: B, width: 5 } });
  await call("graph_function", { id: "mid", on: "ax2", expr: "sin(x)/x", style: { color: A, width: 7 } });
  await call("graph_point_on", { id: "p_top", graph: "top", x: "u", radius: 10, style: { color: G, fill: G, fill_opacity: 1 } });
  await call("graph_point_on", { id: "p_bot", graph: "bot", x: "u", radius: 10, style: { color: B, fill: B, fill_opacity: 1 } });
  await call("graph_point_on", { id: "p_mid", graph: "mid", x: "u", radius: 12, style: { color: A, fill: A, fill_opacity: 1 } });
  await call("text_equation", { id: "sq", tex: true, at: [1060, 250], size: 60, line_height: 110, lines: [
    `\\color{${G}}{1}`, `\\color{${A}}{\\ge\\frac{\\sin x}{x}}`, `\\color{${B}}{\\ge\\cos x}` ] });
  await call("text_math", { id: "sq2", tex: `\\color{${B}}{\\cos x\\to 1}\\ \\Rightarrow\\ \\color{${A}}{\\frac{\\sin x}{x}\\to 1}`, at: [1000, 520], size: 36 });

  // recap: graph with the hole + formulas
  await call("layout_axes", { id: "ax3", rect: [60, 110, 700, 500], x_range: [-6.28318531, 6.28318531, 3.14159265], y_range: [-0.5, 1.25, 0.5], tick_format: "auto", tick_label_size: 26 });
  await call("graph_function", { id: "f3", on: "ax3", expr: "sin(x)/x", style: { color: A, width: 7 } });
  await call("graph_point_on", { id: "hole", graph: "f3", x: 0.0001, radius: 12, style: { color: G, width: 5, fill_opacity: 0 } });
  await call("text_math", { id: "lL", tex: `\\color{${A}}{\\lim_{x\\to 0^-}\\frac{\\sin x}{x}=1}`, at: [1030, 160], size: 50 });
  await call("text_math", { id: "lR", tex: `\\color{${B}}{\\lim_{x\\to 0^+}\\frac{\\sin x}{x}=1}`, at: [1030, 290], size: 50 });
  await call("text_math", { id: "fin", tex: `\\color{${G}}{\\lim_{x\\to 0}\\frac{\\sin x}{x}=1}`, at: [1030, 440], size: 76 });
  await call("text_math", { id: "deg", tex: `\\text{degrees: }\\ \\frac{\\sin(x^\\circ)}{x}\\to\\frac{\\pi}{180}\\approx 0.01745`, at: [1000, 590], size: 28, color: M });

  const tw = (v, to, at, duration) => ({ tool: "anim_tween_var", args: { var: v, to, duration }, at });
  const ids1 = ["ax1", "f1", "v0", "pl", "pr", "h1", "rl0", "rl1", "rl2", "rr0", "rr1", "rr2", "rq"];
  await call("timeline_beat", { id: "A1", start: "end", caption: "Slide in from both sides: the heights agree.", steps: [fo("q", 0, 0.4), fi("ax1", 0.2, 0.5), fi("f1", 0.4, 0.8), fi("v0", 0.6, 0.4), fi("pl", 1.0, 0.4), fi("pr", 1.0, 0.4), fi("rl0", 1.0, 0.4), fi("rl1", 1.1, 0.4), fi("rl2", 1.1, 0.4), fi("rr0", 1.2, 0.4), fi("rr1", 1.3, 0.4), fi("rr2", 1.3, 0.4), tw("t", 0.01, 1.6, 5.5), fi("h1", 7.2, 0.4), fi("rq", 7.4, 0.8)], min_duration: 9 });
  await call("timeline_beat", { id: "S1", start: "end", caption: "Geometric reason: $\\cos x\\le\\frac{\\sin x}{x}\\le 1$, and $\\cos x\\to 1$ squeezes it.", steps: [...ids1.map((x) => fo(x, 0, 0.5)), fi("ax2", 0.3, 0.5), fi("top", 0.3, 0.5), fi("bot", 0.3, 0.5), fi("mid", 0.3, 0.5), fi("p_top", 1.8, 0.3), fi("p_bot", 1.8, 0.3), fi("p_mid", 1.8, 0.3), tw("u", 0.05, 2.0, 4), fi("sq", 2.5, 0.9), fi("sq2", 5.5, 0.9)], min_duration: 8 });
  await call("timeline_beat", { id: "E1", start: "end", caption: "Left and right limits agree, so the limit is $1$, though $f(0)$ is undefined.", steps: [fo("ax2", 0, 0.5), fo("top", 0, 0.5), fo("bot", 0, 0.5), fo("mid", 0, 0.5), fo("p_top", 0, 0.5), fo("p_bot", 0, 0.5), fo("p_mid", 0, 0.5), fo("sq", 0, 0.5), fo("sq2", 0, 0.5), fi("ax3", 0, 0.6), fi("f3", 0, 0.6), fi("hole", 0.8, 0.5), { tool: "anim_pulse", args: { target: "hole" }, at: 1.4 }, fi("lL", 1.4, 0.8), fi("lR", 2.6, 0.8), fi("fin", 3.8, 0.9)], min_duration: 7 });
  await call("timeline_beat", { id: "E2", start: "end", caption: "This needs radians. In degrees the limit is $\\frac{\\pi}{180}$.", steps: [fi("deg", 0.3, 0.9)], min_duration: 4 });

  // ---- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 500)}`);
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
    await call("scene_save", { path: "projects/maths/curriculum-v3/h01/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/h01.mp4" });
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
