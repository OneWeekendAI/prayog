// m07 (v2): Slope and y = mx + b. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m07/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m07");
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v2"), { recursive: true });
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const out = { cas: 0 };
const HEX = { line: "#58c4dd", m: "#ffd166", b: "#81c784", tri: "#ff8a65", muted: "#c9ced6" };
const RUN = 1, X0 = 0.5;

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Slope and y = mx + b", audience: "middle school" } });
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "graph", "math", "geometry", "recipes", "lesson", "output"] });

  const ev = async (expr, vars) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr, vars })); };
  const same = async (p, q) => { out.cas++; const r = String(await call("cas", { op: "equivalent", expr: p, other: q })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${p} vs ${q}: ${r}`); };
  await same("((m*1.5+b)-(m*0.5+b))/1", "m");
  await same("m*0+b", "b");
  await same("2*x+1 - (2*(x-1)+1)", "2");
  for (const [m, b] of [[1, 0], [2, 0], [-1, 0], [-1, 2], [-1, -1], [1.5, 0.5]]) {
    const rise = (await ev("m*1.5+b", { m, b })) - (await ev("m*0.5+b", { m, b }));
    assert.equal(rise, m * RUN);
    assert.equal(await ev("m*0+b", { m, b }), b);
  }
  assert.equal(await ev("2*3+1"), 7);
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "2*x+1=0", var: "x" }));
  assert.ok(/-1\/2|-0\.5/.test(sol), sol);
  log(`cas checks: ${out.cas}`);

  await call("scene_new", { title: "Slope and y = mx + b", audience: "middle" });
  await call("scene_settings", { audience: "middle" });
  await call("var_add", { name: "m", value: 1 });
  await call("var_add", { name: "b", value: 0 });

  // equal scale: 90 px per unit
  await call("layout_axes", { id: "ax", x_range: [-1, 5, 1], y_range: [-3, 3, 1], rect: [50, 70, 520, 520] });
  await call("graph_function", { id: "ln", on: "ax", expr: "m*x+b", style: { color: HEX.line, width: 6 } });
  await call("graph_slope_triangle", { id: "tri", graph: "ln", x: X0, dx: RUN, style: { color: HEX.tri, fill: HEX.tri, fill_opacity: 0.25, width: 4 } });
  await call("graph_point_on", { id: "ic", graph: "ln", x: 0, radius: 10, style: { color: HEX.b } });
  await call("text_math", { id: "eqP", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [930, 150], size: 64 });
  await call("text_add", { id: "runT", text: `run = ${RUN}  (steps right)`, at: [930, 240], size: 32, style: { color: HEX.tri } });
  await call("text_value", { id: "riseT", template: `rise = {${RUN}*m:.1f}  (steps up)`, at: [930, 290], size: 32, style: { color: HEX.tri } });
  await call("text_math", { id: "mdef", tex: `\\color{${HEX.m}}{m} = \\frac{\\text{rise}}{\\text{run}}`, at: [930, 400], size: 56 });
  await call("text_math", { id: "bdef", tex: `\\color{${HEX.b}}{b} = \\text{height at } x = 0`, at: [930, 400], size: 40 });
  await call("ui_slider", { id: "sm", var: "m", min: -2, max: 3, at: [760, 470], width: 360, style: { color: HEX.m } });
  await call("ui_slider", { id: "sb", var: "b", min: -2, max: 2, at: [760, 570], width: 360, style: { color: HEX.b } });
  await call("text_math", { id: "recap", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [640, 250], size: 100 });
  await call("text_math", { id: "recap2", tex: `\\color{${HEX.m}}{m} = \\frac{\\text{rise}}{\\text{run}} \\qquad \\color{${HEX.b}}{b} = \\text{start height}`, at: [640, 440], size: 54 });

  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, duration, at) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const sl = (id) => [`${id}_track`, `${id}_knob`, `${id}_label`];

  await call("lesson_storyboard", {
    title: "Slope and y = mx + b",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "A line, two numbers", caption: "Every straight line is $y = mx + b$. Two numbers, $m$ and $b$, decide where it goes.",
        steps: [fi("eqP", 0.2, 0.8), dr("ax", 0.8, 0.8), dr("ln", 1.4, 1.0)] },
      { title: "Slope: rise over run", caption: "The slope $m$ is rise over run: go right by the run, then see how far the line climbs.",
        steps: [fi("tri", 0.2, 0.8), fi("runT", 0.6), fi("riseT", 1.0), wr("mdef", 1.4, 1.2)] },
      { title: "Slide m", caption: "Slide $m$: a bigger $m$ climbs faster. A negative $m$ goes downhill.",
        steps: [fo("mdef", 0), ...sl("sm").map((i) => fi(i, 0.2)), tw("m", 2, 1.2, 0.8), tw("m", 0.5, 1.2, 2.4), tw("m", -1, 1.4, 4.0)] },
      { title: "Slide b", caption: "$b$ is where the line crosses the $y$ axis. Slide $b$ and the whole line moves up or down.",
        steps: [fo("runT", 0), fo("riseT", 0), fo("tri", 0), fi("ic", 0.2), wr("bdef", 0.4, 1.2), ...sl("sb").map((i) => fi(i, 0.4)), tw("b", 2, 1.2, 1.4), tw("b", -1, 1.4, 3.0), tw("b", 1, 1.2, 4.6)] },
      { title: "So", caption: "So $y = mx + b$: $m$ is the slope, rise over run, and $b$ is the starting height.",
        steps: [...["ax", "ln", "ic", "eqP", "bdef", ...sl("sm"), ...sl("sb")].map((i) => fo(i, 0)), wr("recap", 0.6, 1.4), wr("recap2", 2.2, 1.6)] },
    ],
  });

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
  const rt = await call("lesson_retime", { chars_per_sec: 12 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const fx2 = await call("lesson_autofix", {});
  log(`autofix2: ${fx2.summary ?? ""}`);
  const l2 = await lintLog("after autofix2");
  out.clean = !!l2.data?.clean;
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/m07/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m07.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    out.exported = true;
  }
  writeFileSync(join(here, "out.json"), JSON.stringify(out));
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m07v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
