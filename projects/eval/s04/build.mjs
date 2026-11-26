// Eval s04: Unit circle and sine/cosine graphs (secondary school). MCP tool calls only.
import { writeFileSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s04");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { s: "#58c4dd", c: "#ff8a65", a: "#ffd166", muted: "#c9ced6", good: "#81c784" };
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
const TAU = 2 * Math.PI;
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Unit circle and sine/cosine graphs", length: "45", audience: "secondary school" } });
  log("prompt ok", pr.messages?.length);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log("resource", u, r.contents[0].text.length); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------- CAS: every identity and number shown
  const cas = (a) => call("cas", a);
  const eqv = async (e, o) => { const r = String(await cas({ op: "equivalent", expr: e, other: o })); const ok = /equivalent/i.test(r) && !/not/i.test(r); checks.push({ e, o, ok, r }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const want = async (expr, y) => { const v = Number(await cas({ op: "evaluate", expr, vars: { x: 0 } })); checks.push({ expr, v, y }); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`); }; // workaround 1: evaluate demands vars even with none
  await eqv("cos(x)^2 + sin(x)^2", "1");           // point lies on the unit circle
  await eqv("sin(x + 2*pi)", "sin(x)");            // period 2 pi
  await eqv("cos(x + 2*pi)", "cos(x)");
  await eqv("cos(x)", "sin(x + pi/2)");            // cosine is sine shifted left by pi/2
  await eqv("sin(-x)", "-sin(x)");
  for (const [e, y] of [["sin(0)", 0], ["sin(pi/2)", 1], ["sin(pi)", 0], ["sin(3*pi/2)", -1], ["sin(2*pi)", 0],
    ["cos(0)", 1], ["cos(pi/2)", 0], ["cos(pi)", -1], ["cos(3*pi/2)", 0], ["cos(2*pi)", 1]]) await want(e, y);
  await want("pi/2", Math.PI / 2); await want("2*pi", TAU);
  // CAS on the identity derivative: d/dx sin = cos (slope of the sine graph is the cosine value)
  await eqv(String(await cas({ op: "derivative", expr: "sin(x)" })), "cos(x)");
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "The unit circle and the sine wave",
    recap: false,
    beats: [{
      title: "The question",
      caption: "Walk a point around a circle. What does its height do?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.a}}{\\text{circle}} \\;\\to\\; \\color{${HEX.s}}{\\text{wave}}`, at: [640, 330], size: 72 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects
  // circle axes: rect [50,150,400,400], range +-1.5  -> origin px (250,350), 133.33 px/unit
  // sine axes:   rect [520,150,720,400], x in [-0.5,6.5] -> 102.857 px/unit; origin px (571.4,350)
  const U = 400 / 3, SX = 720 / 7;
  const sinPx = (u) => `${520 + 0.5 * SX} + ${SX}*(${u})`;
  await call("var_add", { name: "T", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [-1.5, 1.5, 0.5], y_range: [-1.5, 1.5, 0.5], rect: [50, 150, 400, 400] });
  await call("layout_axes", { id: "ax2", x_range: [-0.5, 6.5, 10], y_range: [-1.5, 1.5, 0.5], rect: [520, 150, 720, 400] });
  await call("shape_circle", { id: "circ", space: "ax", center: [0, 0], radius: 1, style: { color: HEX.muted, width: 3 } });
  await call("graph_parametric", { id: "arc", on: "ax", x: "cos(s)", y: "sin(s)", s_range: [0, "T"], style: { color: HEX.a, width: 7 } });
  await call("shape_segment", { id: "rad", space: "ax", from: [0, 0], to: ["cos(T)", "sin(T)"], style: { color: HEX.muted, width: 3 } });
  await call("shape_segment", { id: "hgt", space: "ax", from: ["cos(T)", 0], to: ["cos(T)", "sin(T)"], style: { color: HEX.s, width: 5 } });
  await call("shape_segment", { id: "wid", space: "ax", from: [0, 0], to: ["cos(T)", 0], style: { color: HEX.c, width: 5 } });
  await call("shape_point", { id: "P", space: "ax", at: ["cos(T)", "sin(T)"], radius: 10, style: { color: HEX.a, fill: HEX.a } });
  // unwrapped arc length on the second axes: from 0 to T along the horizontal axis
  await call("shape_segment", { id: "len", space: "ax2", from: [0, 0], to: ["T", 0], style: { color: HEX.a, width: 7 } });
  await call("graph_function", { id: "sinG", on: "ax2", expr: "sin(x)", x_range: [0, "T"], style: { color: HEX.s, width: 5 } });
  // workaround 2: connector spans two axes, so it is drawn in canvas pixels
  await call("shape_segment", { id: "link", space: "canvas", from: [`250 + ${U}*cos(T)`, `${350} - ${U}*sin(T)`], to: [sinPx("T"), `${350} - ${U}*sin(T)`], style: { color: HEX.s, width: 3, dash: [8, 6] } });
  await call("shape_point", { id: "Q", space: "ax2", at: ["T", "sin(T)"], radius: 10, style: { color: HEX.s, fill: HEX.s } });
  await call("graph_function", { id: "cosG", on: "ax2", expr: "cos(x)", x_range: [0, "T"], style: { color: HEX.c, width: 5 } });
  await call("shape_point", { id: "Qc", space: "ax2", at: ["T", "cos(T)"], radius: 10, style: { color: HEX.c, fill: HEX.c } });
  // guide lines + pi labels
  const marks = [[Math.PI / 2, "\\frac{\\pi}{2}"], [Math.PI, "\\pi"], [3 * Math.PI / 2, "\\frac{3\\pi}{2}"], [TAU, "2\\pi"]];
  for (const [i, [x]] of marks.entries()) await call("graph_vline", { id: `g${i}`, on: "ax2", x, style: { color: "#5b6572", width: 1.5, dash: [4, 6] } });
  for (const [i, [x, tex]] of marks.entries()) await call("text_math", { id: `pl${i}`, tex, at: [520 + (x + 0.5) * SX, 572], size: 30, color: HEX.muted });
  await call("text_math", { id: "thx", tex: "\\theta", at: [1262, 350], size: 34, color: HEX.muted });
  await call("text_math", { id: "yy", tex: `\\color{${HEX.s}}{y=\\sin\\theta}`, at: [1050, 95], size: 44 });
  await call("text_math", { id: "yc", tex: `\\color{${HEX.c}}{y=\\cos\\theta}`, at: [1050, 95], size: 44 });
  await call("text_value", { id: "th", template: "θ = {T:.2f} rad", at: [250, 95], size: 38, style: { color: HEX.a } });
  await call("text_value", { id: "sv", template: "sin θ = {sin(T):.2f}", at: [640, 95], size: 38, style: { color: HEX.s } });
  await call("text_value", { id: "cv", template: "cos θ = {cos(T):.2f}", at: [640, 95], size: 38, style: { color: HEX.c } });
  await call("text_math", { id: "pcoord", tex: `\\color{${HEX.a}}{P=(\\color{${HEX.c}}{\\cos\\theta},\\ \\color{${HEX.s}}{\\sin\\theta})}`, at: [250, 590], size: 36 });

  await call("text_equation", { id: "sum", tex: true, align_on: "=", at: [640, 200], size: 48, line_height: 100, lines: [
    `\\color{${HEX.c}}{\\cos^2\\theta} + \\color{${HEX.s}}{\\sin^2\\theta} = 1`,
    `\\sin(\\theta + 2\\pi) = \\sin\\theta`,
    `\\color{${HEX.c}}{\\cos\\theta} = \\color{${HEX.s}}{\\sin}\\left(\\theta + \\tfrac{\\pi}{2}\\right)`,
  ] });
  await call("text_math", { id: "vals", tex: `\\sin: 0,\\ 1,\\ 0,\\ -1,\\ 0 \\qquad \\cos: 1,\\ 0,\\ -1,\\ 0,\\ 1`, at: [640, 520], size: 38, color: HEX.muted });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (to, at, duration = 1.6, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: "T", to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "A point P travels round the unit circle, radius 1. Its position is (cos θ, sin θ).", [
    fo("q", 0), dr("ax", 0.4, 0.9), dr("circ", 0.8, 1.2), fi("rad", 1.8), fi("P", 1.8, 0.4), fi("th", 2.0), fi("pcoord", 2.4),
    tw(0.9, 2.8, 1.6), fi("hgt", 3.0), fi("wid", 3.0), fi("arc", 3.0),
  ], { min_duration: 6 });
  await beat("B3", "Height is sine. Unwrap one lap: arc length in radians becomes distance along the axis.", [
    fo("wid", 0), fo("cv", 0), fo("pcoord", 0), fi("sv", 0.2), dr("ax2", 0.2, 0.8), fi("thx", 0.8), fi("yy", 1.0),
    ...[0, 1, 2, 3].map((i) => fi(`g${i}`, 1.0)), ...[0, 1, 2, 3].map((i) => fi(`pl${i}`, 1.0)),
    fi("link", 1.6, 0.4), fi("Q", 1.6, 0.4), fi("sinG", 1.6, 0.1), fi("len", 1.6, 0.4),
    tw(TAU, 2.0, 8.0, "linear"),
  ], { min_duration: 10.5 });
  await beat("B4", "Rewind. The orange leg is cosine.", [
    fo("link", 0), fo("hgt", 0), fo("yy", 0), fo("sv", 0), tw(0, 0, 1.4), fo("Q", 0), fo("sinG", 1.2, 0.3),
  ], { min_duration: 2.5 });
  await beat("B5", "Unwrap it too: the same wave, shifted left by a quarter turn.", [
    fo("len", 0), fi("wid", 0.4), fi("cv", 0.4), fi("yc", 0.6), fi("sinG", 0.8, 0.5), fi("cosG", 0.8, 0.1), fi("Qc", 0.8, 0.3), tw(TAU, 1.2, 8.0, "linear"),
  ], { min_duration: 10 });
  await beat("B6", "Both waves repeat every 2π, and always cos² plus sin² equals 1.", [
    ...["ax", "ax2", "circ", "arc", "rad", "hgt", "wid", "P", "cosG", "sinG", "Qc", "th", "cv", "yc", "thx"].map((id) => fo(id, 0)),
    ...[0, 1, 2, 3].map((i) => fo(`g${i}`, 0)), ...[0, 1, 2, 3].map((i) => fo(`pl${i}`, 0)),
    wr("sum", 0.6, 3.0), fi("vals", 4.0),
  ], { min_duration: 8 });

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
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval-s04" });
    copyFileSync(join(root, "web/src/scenes/eval-s04.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s04.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done", l2.data?.clean);
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
