// h02 v2: Derivative as slope of the tangent. Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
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
  const d = String(await cas({ op: "derivative", expr: "sin(x)" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d, other: "cos(x)" })), "d sin = cos");
  // secant slope at x=1 for shrinking h approaches cos(1)
  const c1 = await num("cos(x)", { x: 1 });
  let prev = Infinity;
  for (const h of [1, 0.1, 0.01, 0.001]) {
    const q = await num("(sin(x+h)-sin(x))/h", { x: 1, h });
    const err = Math.abs(q - c1);
    assert.ok(err < prev && err < h, `secant ${h}`);
    prev = err;
  }
  // identity behind the limit: sin(x+h)-sin(x) = sin x (cos h - 1) + cos x sin h
  assert.ok(ok(await cas({ op: "equivalent", expr: "sin(x+h)-sin(x)", other: "sin(x)*(cos(h)-1)+cos(x)*sin(h)" })), "angle addition");
  // limits sin h/h -> 1 and (cos h -1)/h -> 0 via numeric evaluation at small h
  assert.ok(Math.abs(await num("sin(h)/h", { h: 1e-4 }) - 1) < 1e-8, "sin h/h");
  assert.ok(Math.abs(await num("(cos(h)-1)/h", { h: 1e-4 })) < 1e-3, "(cos h-1)/h");
  // flat tangents: f'(x)=0 at x = pi/2 and -pi/2, with f = +-1 there
  const sol = String(await cas({ op: "solve", expr: "cos(x)", var: "x" }));
  log(`solve cos x = 0: ${sol}`);
  assert.ok(Math.abs(await num("cos(x)", { x: Math.PI / 2 })) < 1e-12 && Math.abs((await num("sin(x)", { x: Math.PI / 2 })) - 1) < 1e-12, "pi/2");
  assert.ok(Math.abs(await num("pi/2") - Math.PI / 2) < 1e-12, "const pi/2");
  log(`CAS ok; d=${d}; cos(1)=${c1.toFixed(6)}`);

  // ---- audience first, then the lesson
  await call("scene_new", { title: "Derivative as the slope of the tangent" });
  await call("scene_settings", { audience: "higher" });

  await call("lesson_storyboard", {
    title: "Derivative as the slope of the tangent",
    append: true, title_card: false, recap: false, show_titles: false,
    beats: [
      {
        caption: "The secant through $x$ and $x+h$ has slope $\\frac{f(x+h)-f(x)}{h}$.",
        steps: [
          { tool: "text_math", args: { id: "dq", tex: `\\color{${B}}{\\frac{f(x+h)-f(x)}{h}}`, at: [640, 300], size: 110 } },
          { tool: "anim_fade_in", args: { target: "dq", duration: 0.4 }, at: 0 },
        ],
      },
      { recipe: { name: "derivative_slope", args: { f: "sin(x)", x_range: [-PI2, PI2], x0: 1, title: "" } }, caption: "Where the graph rises $f'>0$, where it falls $f'<0$." },
    ],
  });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  await call("text_equation", { id: "lim", tex: true, at: [640, 250], size: 60, line_height: 150, lines: [
    `\\color{${B}}{f'(x)}=\\lim_{h\\to 0}\\frac{\\sin(x+h)-\\sin x}{h}`,
    `=\\color{${G}}{\\cos x}`,
  ], align_on: "=" });
  await call("text_math", { id: "flat", tex: `\\color{${G}}{f'(x)=\\cos x=0}\\ \\Rightarrow\\ x=\\pm\\frac{\\pi}{2},\\ \\pm\\frac{3\\pi}{2},\\ \\dots`, at: [640, 470], size: 56 });
  await call("timeline_beat", { id: "E1", start: "end", caption: "In the limit, $f'(x)=\\lim_{h\\to 0}\\frac{f(x+h)-f(x)}{h}$, which for $\\sin x$ is $\\cos x$.", steps: [fi("lim", 0, 0.6)], min_duration: 6 });
  await call("timeline_beat", { id: "E2", start: "end", caption: "The tangent is flat exactly where $f'(x)=0$: at the peaks and troughs of $\\sin x$.", steps: [fi("flat", 0.6, 1.0)], min_duration: 5 });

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
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/h02/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/h02.mp4" });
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
