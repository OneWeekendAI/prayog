// m07: Slope and y = mx + b (rise/run triangle, m and b sliders), middle school, built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/m07");
const sheetOnly = process.argv.slice(2).includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { line: "#58c4dd", m: "#ffd166", b: "#81c784", tri: "#ff8a65", muted: "#c9ced6" };
const RUN = 2, X0 = 0.5; // triangle starts at x = 0.5 with run 2

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---- 1. CAS checks
  const ev = async (e, vars) => Number(await call("cas", { op: "evaluate", expr: e, vars }));
  const same = async (p, q) => { const r = String(await call("cas", { op: "equivalent", expr: p, other: q })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${p} vs ${q}: ${r}`); };
  await same("((m*2.5+b)-(m*0.5+b))/2", "m");          // rise over run between x=0.5 and x=2.5 is m, whatever b is
  await same("m*0+b", "b");                              // y-intercept is b
  for (const [m, b] of [[1, 0], [2, 0], [-1, 0], [-1, 2], [-1, -1]]) {
    const rise = (await ev("m*2.5+b", { m, b })) - (await ev("m*0.5+b", { m, b }));
    assert.equal(rise, m * RUN, `rise for m=${m}`);
    assert.equal(await ev("m*0+b", { m, b }), b);
  }
  assert.equal(await ev("2*x+1", { x: 3 }), 7);
  log("cas ok: rise/run = m for any b; y(0) = b; checked (m,b) = (1,0),(2,0),(-1,0),(-1,2),(-1,-1); 2x+1 at 3 is 7");

  // ---- 2. beat 1: question
  await call("lesson_storyboard", {
    title: "Slope and y = mx + b",
    recap: false,
    beats: [{
      title: "A line, two numbers",
      caption: "Every straight line can be written y = mx + b. Two numbers, m and b, decide where it goes.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [640, 330], size: 104 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ---- 3. objects
  await call("var_add", { name: "m", value: 1 });
  await call("var_add", { name: "b", value: 0 });
  // equal scale: 90 px per unit on both axes
  await call("layout_axes", { id: "ax", x_range: [-1, 5, 1], y_range: [-3, 4, 1], rect: [60, 100, 480, 560] });
  await call("graph_function", { id: "ln", on: "ax", expr: "m*x+b", style: { color: HEX.line, width: 6 } });
  await call("graph_slope_triangle", { id: "tri", graph: "ln", x: X0, dx: RUN, style: { color: HEX.tri, fill: HEX.tri, fill_opacity: 0.25, width: 4 } });
  await call("graph_point_on", { id: "ic", graph: "ln", x: 0, radius: 9, style: { color: HEX.b } });
  await call("text_math", { id: "eqP", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [920, 90], size: 64 });
  await call("text_add", { id: "runT", text: `run = ${RUN}  (steps right)`, at: [920, 190], size: 32, style: { color: HEX.tri } });
  await call("text_value", { id: "riseT", template: `rise = {${RUN}*m:.1f}  (steps up)`, at: [920, 240], size: 32, style: { color: HEX.tri } });
  await call("text_math", { id: "mdef", tex: `\\color{${HEX.m}}{m} = \\frac{\\text{rise}}{\\text{run}}`, at: [920, 335], size: 44 });
  await call("text_value", { id: "mv", template: "m = {m:.1f}", at: [920, 420], size: 36, style: { color: HEX.m } });
  await call("layout_axes", { id: "sm", x_range: [-2, 3, 1], y_range: [-1, 1, 1], rect: [740, 440, 360, 40], show: false });
  await call("graph_function", { id: "smT", on: "sm", expr: "0*x", style: { color: HEX.muted, width: 6 } });
  await call("graph_point_on", { id: "smD", graph: "smT", x: "m", radius: 13, style: { color: HEX.m } });
  await call("text_value", { id: "bv", template: "b = {b:.1f}", at: [920, 540], size: 36, style: { color: HEX.b } });
  await call("layout_axes", { id: "sb", x_range: [-2, 3, 1], y_range: [-1, 1, 1], rect: [740, 560, 360, 40], show: false });
  await call("graph_function", { id: "sbT", on: "sb", expr: "0*x", style: { color: HEX.muted, width: 6 } });
  await call("graph_point_on", { id: "sbD", graph: "sbT", x: "b", radius: 13, style: { color: HEX.b } });
  await call("text_math", { id: "bdef", tex: `\\color{${HEX.b}}{b} = \\text{where the line crosses the } y\\text{-axis}`, at: [920, 335], size: 30 });
  await call("text_math", { id: "recap", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [640, 250], size: 100 });
  await call("text_math", { id: "recap2", tex: `\\color{${HEX.m}}{m} = \\frac{\\text{rise}}{\\text{run}} \\qquad \\color{${HEX.b}}{b} = \\text{start height}`, at: [640, 440], size: 54 });

  // ---- 4. beats
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, duration, at) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const sliderM = [fi("sm", 0), fi("smT", 0), fi("smD", 0), fi("mv", 0)];
  const sliderB = [fi("sb", 0), fi("sbT", 0), fi("sbD", 0), fi("bv", 0)];

  await beat("B2", "The slope m is rise over run: go right by the run, then see how far the line climbs.", [
    fo("q", 0), fi("eqP", 0.4), dr("ax", 0.4, 0.8), dr("ln", 1.0, 1.0), fi("tri", 2.2, 0.8),
    fi("runT", 2.6), fi("riseT", 3.0), wr("mdef", 3.4, 1.2),
  ], { min_duration: 6 });
  await beat("B3", "Slide m: a bigger m climbs faster. A negative m goes downhill.", [
    fo("mdef", 0), ...sliderM,
    tw("m", 1.5, 1.2, 0.8), tw("m", 0.5, 1.2, 2.6), tw("m", -1, 1.4, 4.4),
  ], { min_duration: 6.5 });
  await beat("B4", "b is where the line crosses the y axis. Slide b and the whole line moves up or down.", [
    ...sliderB, fi("ic", 0.2), fi("bdef", 0.4), fo("runT", 0), fo("riseT", 0), fo("tri", 0),
    tw("b", 2, 1.2, 0.8), tw("b", -1, 1.4, 2.6), tw("b", 1, 1.2, 4.4),
  ], { min_duration: 6.5 });
  await beat("B5", "So y = mx + b: m is the slope, rise over run, and b is the starting height.", [
    ...["ax", "ln", "ic", "eqP", "bdef", "sm", "smT", "smD", "mv", "sb", "sbT", "sbD", "bv"].map((i) => fo(i, 0)),
    wr("recap", 0.6, 1.4), wr("recap2", 2.2, 1.6),
  ], { min_duration: 6 });

  // ---- 5. quality loop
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
  await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ---- 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "m07" });
    copyFileSync(join(root, "web/src/scenes/m07.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/m07.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/m07.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m07-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
