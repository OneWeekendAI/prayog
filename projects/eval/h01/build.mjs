// h01: Limits (approach from both sides, sin x / x). Built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/eval/h01");
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { L: "#58c4dd", R: "#ffb74d", f: "#ffd166", good: "#81c784", muted: "#c9ced6" };

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------- CAS checks
  const cas = (a) => call("cas", a);
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const f = (x) => Number(x);
  // sin x / x is even, so the left and right limits must agree
  const ev = String(await cas({ op: "equivalent", expr: "sin(-x)/(-x)", other: "sin(x)/x" }));
  assert.ok(ok(ev), "even: " + ev);
  // table values
  const xs = [0.5, 0.1, 0.01];
  const vals = {};
  for (const x of xs) {
    const r = f(await cas({ op: "evaluate", expr: "sin(x)/x", vars: { x } }));
    const l = f(await cas({ op: "evaluate", expr: "sin(x)/x", vars: { x: -x } }));
    vals[x] = [l, r];
    assert.ok(Math.abs(r - Math.sin(x) / x) < 1e-9 && Math.abs(l - r) < 1e-12, `table ${x}`);
    assert.ok(Math.abs(r - 1) < x * x / 6 + 1e-9, `near 1 at ${x}`);
  }
  // L'Hopital cross-check: d/dx sin x = cos x, cos 0 = 1
  const d = String(await cas({ op: "derivative", expr: "sin(x)" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d, other: "cos(x)" })), "d sin");
  assert.equal(Math.round(f(await cas({ op: "evaluate", expr: "cos(x)", vars: { x: 0 } }))), 1);
  log("CAS ok; table", JSON.stringify(vals));
  const fmt = (v) => v.toFixed(5);

  // ---------------- B1 storyboard
  await call("lesson_storyboard", {
    title: "Limits: approaching from both sides",
    recap: false,
    beats: [{
      title: "The question",
      caption: "What does sin x / x approach as x nears 0? At x = 0 it reads 0/0: undefined.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: "\\lim_{x\\to 0}\\ \\frac{\\sin x}{x}", at: [640, 330], size: 90 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects
  await call("var_add", { name: "T", value: 3 });
  await call("layout_axes", { id: "ax", x_range: [-4, 4, 1], y_range: [-0.5, 1.5, 0.5], rect: [50, 110, 740, 420] });
  await call("graph_function", { id: "g", on: "ax", expr: "sin(x)/x", style: { color: HEX.f, width: 5 } });
  await call("text_math", { id: "gL", tex: `\\color{${HEX.f}}{y=\\frac{\\sin x}{x}}`, at: [640, 135], size: 38 });
  await call("shape_point", { id: "hole", at: [0, 1], space: "ax", radius: 8, style: { color: HEX.f, width: 3, fill_opacity: 0 } });
  await call("graph_point_on", { id: "pL", graph: "g", x: "-T", radius: 9, style: { color: HEX.L, fill: HEX.L, fill_opacity: 1 } });
  await call("graph_point_on", { id: "pR", graph: "g", x: "T", radius: 9, style: { color: HEX.R, fill: HEX.R, fill_opacity: 1 } });
  await call("text_add", { id: "hL", text: "from the left", at: [1030, 190], size: 30, style: { color: HEX.L } });
  await call("text_value", { id: "vL", template: "x = {-T:.3f}   f = {sin(-T)/(-T):.5f}", at: [1030, 235], size: 28, style: { color: HEX.L } });
  await call("text_add", { id: "hR", text: "from the right", at: [1030, 330], size: 30, style: { color: HEX.R } });
  await call("text_value", { id: "vR", template: "x = {T:.3f}   f = {sin(T)/T:.5f}", at: [1030, 375], size: 28, style: { color: HEX.R } });
  const rows = [["x", "sin x / x", "x", "sin x / x"], ...xs.slice().reverse().map((x) => [`-${x}`, fmt(vals[x][0]), `${x}`, fmt(vals[x][1])])];
  rows.splice(1, 0); // keep header + 3 rows, nearest-to-0 last
  const rowsOrdered = [rows[0], ...xs.map((x) => [`-${x}`, fmt(vals[x][0]), `${x}`, fmt(vals[x][1])])];
  await call("text_table", { id: "tab", rows: rowsOrdered, at: [1030, 300], col_width: 112, row_height: 64, size: 27 });
  await call("graph_hline", { id: "one", on: "ax", y: 1, style: { color: HEX.good, width: 2, dash: [8, 6] } });
  await call("text_math", { id: "oneL", tex: `\\color{${HEX.good}}{y=1}`, at: [95, 195], size: 30 });
  await call("text_equation", { id: "lim", tex: true, at: [1030, 215], size: 44, line_height: 110, lines: [
    `\\color{${HEX.L}}{\\lim_{x\\to 0^-}}\\frac{\\sin x}{x}=1`,
    `\\color{${HEX.R}}{\\lim_{x\\to 0^+}}\\frac{\\sin x}{x}=1`,
  ] });
  await call("text_math", { id: "fin", tex: `\\color{${HEX.good}}{\\lim_{x\\to 0}\\frac{\\sin x}{x}=1}`, at: [1030, 470], size: 56 });
  await call("text_math", { id: "undef", tex: "f(0)=\\frac{0}{0}\\ \\text{undefined, yet the limit exists}", at: [640, 585], size: 34, color: HEX.muted });

  // ---------------- beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const tw = (to, duration, at) => ({ tool: "anim_tween_var", args: { var: "T", to, duration, ease: "smooth" }, at });

  await beat("B2", "Plot the function. It has a hole at x = 0, but we can still see where it is heading.", [
    fo("q", 0), dr("ax", 0.4, 0.9), dr("g", 1.0, 1.4), fi("gL", 1.8), fi("hole", 2.4),
  ], { min_duration: 6 });
  await beat("B3", "Slide x toward 0 from the left (blue) and from the right (orange). Both heights close in.", [
    fi("pL", 0), fi("pR", 0), fi("hL", 0.2), fi("hR", 0.2), fi("vL", 0.4), fi("vR", 0.4),
    tw(0.02, 6, 0.8),
  ], { min_duration: 8 });
  await beat("B4", "Try x = ±0.5, ±0.1, ±0.01: left and right give the same values, creeping up to 1.", [
    fo("hL", 0), fo("hR", 0), fo("vL", 0), fo("vR", 0), fi("tab", 0.6, 0.8),
  ], { min_duration: 7 });
  await beat("B5", "Both one-sided limits are 1, so the two sides agree on a single value.", [
    fo("tab", 0), fi("one", 0.3), fi("oneL", 0.3), fi("lim", 0.8, 1.0),
  ], { min_duration: 6 });
  await beat("B6", "So the limit exists and equals 1 (x in radians), even though f(0) is undefined.", [
    fi("fin", 0.2, 0.8), fi("undef", 1.2, 0.8),
  ], { min_duration: 6 });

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
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""} ${JSON.stringify(f2.data?.remaining ?? []).slice(0, 600)}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ---------------- look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval_h01" });
    copyFileSync(join(root, "web/src/scenes/eval_h01.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/h01.mp4" });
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
