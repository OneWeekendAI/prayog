// h01 v2: Limits. Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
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

  await call("lesson_storyboard", {
    title: "Limits: approaching from both sides",
    append: true, title_card: false, recap: false, show_titles: false,
    beats: [
      {
        caption: "What does $\\frac{\\sin x}{x}$ approach as $x$ nears $0$? At $x=0$ it reads $\\frac{0}{0}$.",
        steps: [
          { tool: "text_math", args: { id: "q", tex: "\\lim_{x\\to 0}\\ \\frac{\\sin x}{x}", at: [640, 300], size: 96 } },
          { tool: "anim_fade_in", args: { target: "q", duration: 0.3 }, at: 0 },
        ],
      },
      { recipe: { name: "limit_approach", args: { f: "sin(x)/x", a: 0, x_range: [-PI2, PI2], title: "" } }, caption: "Close in from the left and from the right: both sides head for the same height." },
    ],
  });

  // closing objects
  await call("text_equation", { id: "lim", tex: true, at: [640, 190], size: 52, line_height: 150, lines: [
    `\\color{${A}}{\\lim_{x\\to 0^-}}\\frac{\\sin x}{x}=1`,
    `\\color{${B}}{\\lim_{x\\to 0^+}}\\frac{\\sin x}{x}=1`,
  ] });
  await call("text_math", { id: "fin", tex: `\\color{${G}}{\\lim_{x\\to 0}\\frac{\\sin x}{x}=1}`, at: [640, 500], size: 72 });
  await call("text_math", { id: "deg", tex: `\\text{in degrees: }\\ \\lim_{x\\to 0}\\frac{\\sin(x^\\circ)}{x}=\\frac{\\pi}{180}\\approx 0.01745`, at: [640, 300], size: 52, color: M });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  await call("timeline_beat", { id: "E1", start: "end", caption: "Left limit and right limit agree, so $\\lim_{x\\to 0}\\frac{\\sin x}{x}=1$ even though $f(0)$ is undefined.", steps: [fo("q", 0), fi("lim", 0.6, 0.9), fi("fin", 1.8, 0.9)], min_duration: 6 });
  await call("timeline_beat", { id: "E2", start: "end", caption: "This needs radians. In degrees the limit is $\\frac{\\pi}{180}$, so the radian is the natural unit.", steps: [fo("lim", 0), fo("fin", 0), fi("deg", 0.7, 0.9)], min_duration: 6 });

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
    await call("scene_save", { path: "projects/maths/curriculum-v2/h01/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/h01.mp4" });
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
