// h06 v3: exponential growth y' = ky and slope fields. Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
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
const T = "#58c4dd", B = "#ffd166", P = "#ba68c8", G = "#83e377", M = "#c9ced6", U = "#ff8a65";

try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Differential equations: exponential growth and slope fields", audience: "higher" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "prayog://catalog" });
  const sg = await c.request("resources/read", { uri: "prayog://style-guide" });
  log(`catalog ${cat.contents[0].text.length}, style ${sg.contents[0].text.length}`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = (a) => call("cas", a);
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  const d = String(await cas({ op: "derivative", expr: "C*exp(k*x)", var: "x" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d, other: "k*(C*exp(k*x))" })), `y' = ky: ${d}`);
  for (const [y, m] of [[4, 2], [0, 0], [-4, -2], [2, 1]]) assert.ok(near(await num("0.5*y", { y }), m), `slope at y=${y}`);
  assert.ok(near(await num("1.6*exp(0.5*x)", { x: 0 }), 1.6), "y(0)=C");
  for (const [C, t] of [[0.8, 1], [1.6, -1], [-0.8, 2], [0.3, 2.5]]) {
    const dy = await num(String(await cas({ op: "derivative", expr: `${C}*exp(0.5*x)`, var: "x" })), { x: t });
    assert.ok(near(dy, 0.5 * (await num(`${C}*exp(0.5*x)`, { x: t }))), `tangent = field, C=${C}`);
  }
  const zero = String(await cas({ op: "solve", expr: "0.5*y = 0", var: "y", lo: -4, hi: 4 }));
  log(`slope zero at y: ${zero}`);
  assert.ok(/0/.test(zero), "flat on y=0");
  assert.ok((await num("exp(1*x)", { x: 2 })) > 1 && (await num("exp(-1*x)", { x: 2 })) < 1 && near(await num("exp(0*x)", { x: 2 }), 1), "growth/decay/constant");
  assert.ok(near(await num("exp(1)", {}), Math.E, 1e-9), "constant e");
  log("CAS ok");

  // ---- audience first
  await call("scene_new", { title: "Exponential growth and slope fields" });
  await call("scene_settings", { audience: "higher" });

  const col = (hex, t) => `\\color{${hex}}{${t}}`;
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1.4) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, parts, at, color = U, duration = 1.0) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });

  await call("lesson_storyboard", {
    title: "Exponential growth and slope fields", append: true, title_card: true, recap: false,
    beats: [{
      title: "The question",
      caption: "A population grows at a rate proportional to its size. What do the solutions look like?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\text{rate of growth} \\propto \\text{size:}\\qquad ${col(B, "y' = k\\,y")}`, at: [640, 330], size: 60 } },
        wr("q", 0.3, 1.8),
      ],
    }],
  });

  // ---- objects
  await call("var_add", { name: "k", value: 0.5 });
  await call("layout_axes", { id: "ax", x_range: [-3, 3, 1], y_range: [-4, 4, 2], rect: [30, 60, 800, 540], tick_format: "int" });
  await call("text_math", { id: "axT", tex: "t", at: [842, 330], size: 28, color: M });
  await call("text_math", { id: "axY", tex: "y", at: [430, 78], size: 28, color: M });
  await call("graph_slope_field", { id: "field", axes: "ax", dy: "k*y", density: 15, style: { color: T, width: 3 } });
  const Cs = [[0.8, "c1"], [0.3, "c2"], [-0.3, "c3"], [-0.8, "c4"], [1.6, "c5"], [-1.6, "c6"]];
  for (const [C, id] of Cs) await call("graph_function", { id, on: "ax", expr: `${C}*exp(k*x)`, style: { color: B, width: 6 } });

  const RX = 1060;
  await call("text_equation", { id: "r0", tex: true, align_on: "=", at: [RX, 190], size: 46, line_height: 90, lines: [
    `${col(B, "y'")} = ${col(B, "k\\,y")}`, `k = \\tfrac12`, `\\text{slope at } (t, y) = \\tfrac{y}{2}`] });
  await call("text_equation", { id: "r1", tex: true, at: [RX, 500], size: 40, line_height: 66, lines: [
    col(T, "y = 4 \\ \\Rightarrow\\ \\text{slope } 2"), col(M, "y = 0 \\ \\Rightarrow\\ \\text{slope } 0"), col(U, "y = -4 \\ \\Rightarrow\\ \\text{slope } -2")] });
  await call("text_math", { id: "fam", tex: `y = C\\,e^{kt}`, at: [RX, 200], size: 64, color: B });
  await call("text_math", { id: "famN", tex: `\\text{one curve for each constant } C`, at: [RX, 340], size: 28, color: M });
  await call("text_equation", { id: "chk", tex: true, align_on: "=", at: [RX, 330], size: 52, line_height: 110, lines: [
    `y = C\\,e^{kt}`, `y' = k\\,\\id{ce}{C\\,e^{kt}}`, `{} = k\\,\\id{yy}{y}`] });
  await call("text_math", { id: "y0", tex: `y(0) = C`, at: [RX, 330], size: 60, color: G });
  await call("text_equation", { id: "dec", tex: true, at: [RX, 440], size: 44, line_height: 80, lines: [col(T, "k>0:\\ \\text{growth}"), col(U, "k<0:\\ \\text{decay}")] });
  await call("ui_slider", { id: "sl", var: "k", min: -1, max: 1, at: [880, 580], width: 330 });

  await call("var_add", { name: "tt", value: -2.5 });
  await call("graph_point_on", { id: "ride", graph: "c1", x: "tt", radius: 12, style: { color: U, fill: U } });
  await call("graph_tangent", { id: "rtg", graph: "c1", x: "tt", length: 150, style: { color: U, width: 5 } });
  await call("text_value", { id: "rd", template: "y = {0.8*exp(0.5*tt):.1f}, slope = {0.4*exp(0.5*tt):.1f}", at: [RX, 560], size: 30 });
  await call("timeline_beat", { id: "B2", start: "end", caption: "The equation gives a slope at every point $(t,y)$: here the slope is $\\frac{y}{2}$.",
    steps: [fo("q", 0), dr("ax", 0.4, 0.8), fi("axT", 0.9), fi("axY", 0.9), wr("r0", 1.2, 2.4)], min_duration: 6 });
  await call("timeline_beat", { id: "B3", start: "end", caption: "Draw a short tick with that slope at each grid point: this is the slope field. Steeper higher up, flat on $y=0$, falling below.",
    steps: [dr("field", 0, 2.6), fi("r1", 2.6, 1.0)], min_duration: 8 });
  await call("timeline_beat", { id: "B4", start: "end", caption: "A solution is a curve that follows these slopes everywhere. Each starting value gives its own curve.",
    steps: [fo("r0", 0), fo("r1", 0), ...Cs.map(([, id], i) => dr(id, 0.5 + i * 0.6, 1.2)), wr("fam", 3.4, 1.2), fi("famN", 4.6)], min_duration: 8 });
  await call("timeline_beat", { id: "BR", start: "end", caption: "Ride one curve: the tangent always matches the tick, and the slope is half of $y$. Higher means faster.",
    steps: [fi("ride", 0, 0.4), fi("rtg", 0.2, 0.4), fi("rd", 0.4, 0.5), { tool: "anim_tween_var", args: { var: "tt", to: 3, duration: 6 }, at: 0.8 }, { tool: "anim_pulse", args: { target: "ride", factor: 1.8 }, at: 6.9 }], min_duration: 8 });
  await call("timeline_beat", { id: "B5", start: "end", caption: "Check it: the derivative of $Ce^{kt}$ is $k$ times $y$, so every such curve solves $y'=ky$.",
    steps: [fo("famN", 0), fo("fam", 0), fo("ride", 0), fo("rtg", 0), fo("rd", 0), wr("chk", 0.6, 3.2), hl("chk.l1", ["ce"], 4.0), hl("chk.l2", ["yy"], 4.6, B)], min_duration: 8 });
  await call("timeline_beat", { id: "B6", start: "end", caption: "The constant $C$ is the starting value $y(0)$. If $k>0$ it grows exponentially; if $k<0$ it decays.",
    steps: [fo("chk", 0), wr("fam", 0.6, 1.2), wr("y0", 1.8, 1.0), fi("dec", 3.0, 0.8)], min_duration: 8 });
  await call("timeline_beat", { id: "B7", start: "end", caption: "Slide $k$ through $0$: the whole field and every curve flip from growth to decay.",
    steps: [fo("fam", 0), fo("y0", 0), fi("sl", 0.6, 0.8),
      { tool: "anim_tween_var", args: { var: "k", to: -0.5, duration: 3.5 }, at: 1.6 }], min_duration: 7 });

  // ---- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2400) : ""}`);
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
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheetImg = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheetImg.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheetImg).slice(0, 300)}`);
  if (!sheetOnly) {
    writeFileSync(join(here, "lint.json"), JSON.stringify(l2, null, 1));
    await call("scene_save", { path: "projects/maths/curriculum-v3/h06/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/h06.mp4" });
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
