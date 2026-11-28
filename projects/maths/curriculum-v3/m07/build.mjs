// m07 (v3): Slope and y = mx + b. Only MCP tool calls.
//   node projects/maths/curriculum-v3/m07/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v3"), { recursive: true });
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
  const same = async (p, q) => { out.cas++; const r = String(await call("cas", { op: "equivalent", expr: p, other: q })); assert.ok(/^equivalent/i.test(r), `${p} vs ${q}: ${r}`); };
  await same("((m*(x+1)+b)-(m*x+b))/1", "m");
  await same("m*0+b", "b");
  await same("(m*x+b)-(m*x+b-m)", "m");
  await same("(m+1)*x+b - (m*x+b)", "x");
  await same("m*x+(b+1) - (m*x+b)", "1");
  for (const [m, b] of [[1, 0], [2, 0], [-1, 0], [-1, 2], [-1, -1], [1.5, 0.5], [0, 1]]) {
    const rise = (await ev("m*1.5+b", { m, b })) - (await ev("m*0.5+b", { m, b }));
    assert.equal(rise, m * RUN);
    assert.equal(await ev("m*0+b", { m, b }), b);
  }
  assert.equal(await ev("1*2+1"), 3);       // target point (2,3): m=1,b=1
  assert.equal(await ev("2*0+1"), 1);
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "2*x+1=0", var: "x" }));
  assert.ok(/-1\/2|-0\.5/.test(sol), sol);
  log(`cas checks: ${out.cas}`);

  await call("scene_new", { title: "Slope and y = mx + b", audience: "middle" });
  await call("scene_settings", { audience: "middle" });
  await call("var_add", { name: "m", value: 1 });
  await call("var_add", { name: "b", value: 0 });

  // equal scale 64 px per unit
  await call("layout_axes", { id: "ax", x_range: [-3, 8, 1], y_range: [-4, 4, 1], rect: [40, 95, 704, 512] });
  await call("graph_function", { id: "ln", on: "ax", expr: "m*x+b", style: { color: HEX.line, width: 7 } });
  await call("graph_slope_triangle", { id: "tri", graph: "ln", x: X0, dx: RUN, style: { color: HEX.tri, fill: HEX.tri, fill_opacity: 0.3, width: 5 } });
  await call("graph_point_on", { id: "ic", graph: "ln", x: 0, radius: 12, style: { color: HEX.b } });
  await call("shape_circle", { id: "tp", center: [360, 159], radius: 13, style: { color: HEX.tri, fill: HEX.tri, fill_opacity: 0.9, width: 3 } });
  const px = 1010;
  await call("text_math", { id: "eqP", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [px, 150], size: 76 });
  await call("text_add", { id: "runT", text: `run = ${RUN}  (steps right)`, at: [px, 250], size: 36, style: { color: HEX.tri } });
  await call("text_value", { id: "riseT", template: `rise = {${RUN}*m:.1f}  (steps up)`, at: [px, 305], size: 36, style: { color: HEX.tri } });
  await call("text_math", { id: "mdef", tex: `\\color{${HEX.m}}{m} = \\frac{\\text{rise}}{\\text{run}}`, at: [px, 420], size: 72 });
  await call("text_math", { id: "bdef", tex: `\\color{${HEX.b}}{b} = \\text{height at } x = 0`, at: [px, 250], size: 44 });
  await call("text_value", { id: "live", template: "y = {m:.1f}x + {b:.1f}", at: [px, 360], size: 44, style: { color: HEX.muted } });
  await call("text_math", { id: "goal", tex: `\\text{hit the dot } (2,\\,3)`, at: [px, 250], size: 48, style: { color: HEX.tri } });
  await call("ui_slider", { id: "sm", var: "m", min: -2, max: 2, at: [830, 480], width: 360, style: { color: HEX.m } });
  await call("ui_slider", { id: "sb", var: "b", min: -2, max: 2, at: [830, 580], width: 360, style: { color: HEX.b } });
  await call("text_math", { id: "recap", tex: `y = \\color{${HEX.m}}{m}x + \\color{${HEX.b}}{b}`, at: [640, 250], size: 110 });
  await call("text_math", { id: "recap2", tex: `\\color{${HEX.m}}{m} = \\frac{\\text{rise}}{\\text{run}} \\qquad \\color{${HEX.b}}{b} = \\text{start height}`, at: [640, 440], size: 60 });
  await call("text_math", { id: "recap3", tex: `y = 1\\cdot x + 1 \\ \\text{passes through } (2,\\,3)`, at: [640, 560], size: 44, style: { color: HEX.muted } });

  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, at = 0, duration = 0.8) => ({ tool: "anim_highlight", args: { target, duration }, at });
  const tw = (v, to, duration, at) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const sl = (id) => [`${id}_track`, `${id}_knob`, `${id}_label`];

  await call("lesson_storyboard", {
    title: "Slope and y = mx + b",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "A line, two numbers", caption: "Every straight line is $y = mx + b$. Two numbers, $m$ and $b$, decide where it goes.",
        steps: [fi("eqP", 0.2, 0.8), dr("ax", 0.8, 0.8), dr("ln", 1.4, 1.0), fi("live", 2.4), tw("m", 1.5, 1.0, 3.0), tw("m", 1, 1.0, 4.2)] },
      { title: "Slope: rise over run", caption: "The slope $m$ is rise over run: go right by the run, then see how far the line climbs.",
        steps: [fo("live", 0), fi("tri", 0.2, 0.8), fi("runT", 0.6), fi("riseT", 1.0), wr("mdef", 1.4, 1.2), hl("tri", 2.8)] },
      { title: "Slide m", caption: "Slide $m$: a bigger $m$ climbs faster. A negative $m$ goes downhill.",
        steps: [fo("mdef", 0), fi("live", 0.3), ...sl("sm").map((i) => fi(i, 0.2)), tw("m", 2, 1.2, 0.8), tw("m", 0.5, 1.2, 2.4), tw("m", 0, 0.8, 3.8), tw("m", -1, 1.2, 4.8)] },
      { title: "Slide b", caption: "$b$ is where the line crosses the $y$ axis. Slide $b$ and the whole line moves up or down.",
        steps: [fo("runT", 0), fo("riseT", 0), fo("tri", 0), fi("ic", 0.2), wr("bdef", 0.4, 1.2), hl("ic", 1.6), ...sl("sb").map((i) => fi(i, 0.4)), tw("b", 2, 1.2, 1.4), tw("b", -1, 1.4, 3.0), tw("b", 1, 1.2, 4.6)] },
      { title: "Hit the dot", caption: "Now use both: tune $m$ and $b$ until the line passes through the dot at $(2, 3)$.",
        steps: [fo("bdef", 0), wr("goal", 0.3, 1.0), fi("tp", 0.3), tw("m", 2, 1.0, 1.4), tw("b", 0, 1.0, 1.4), tw("m", 0.5, 1.0, 2.8), tw("b", 2, 1.0, 2.8), tw("m", 1, 1.2, 4.2), tw("b", 1, 1.2, 4.2)] },
      { title: "So", caption: "So $y = mx + b$: $m$ is the slope, rise over run, and $b$ is the starting height.",
        steps: [...["ax", "ln", "ic", "tp", "eqP", "goal", "live", ...sl("sm"), ...sl("sb")].map((i) => fo(i, 0)), wr("recap", 0.6, 1.4), wr("recap2", 2.2, 1.6), wr("recap3", 4.0, 1.4)] },
    ],
  });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {}); log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 12 }); log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const fx2 = await call("lesson_autofix", {}); log(`autofix2: ${fx2.summary ?? ""}`);
  const l2 = await lintLog("final");
  out.clean = !!l2.data?.clean;
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2.data ?? l2, null, 1));
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/m07/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/m07.mp4" });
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
  writeFileSync("/tmp/m07v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
