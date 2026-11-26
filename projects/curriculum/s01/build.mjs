// Eval s01: Quadratics, completing the square and roots (secondary school). MCP tool calls only.
import { writeFileSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s01");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { P: "#ffd166", sin: "#58c4dd", good: "#81c784", bad: "#ef5350", muted: "#c9ced6", warn: "#ff8a65" };
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------- CAS
  const cas = (a) => call("cas", a);
  const eqv = async (e, o) => { const r = String(await cas({ op: "equivalent", expr: e, other: o })); const ok = /true|equivalent|yes/i.test(r) && !/not/i.test(r); checks.push({ e, o, ok, r }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const ev = async (expr, x) => Number(await cas({ op: "evaluate", expr, vars: { x } }));
  await eqv("x^2-6*x+5", "x^2-6*x+9-9+5");
  await eqv("x^2-6*x+9-9+5", "(x-3)^2-4");
  await eqv("x^2-6*x+5", "(x-3)^2-4");
  for (const r of [1, 5]) { const v = await ev("x^2-6*x+5", r); checks.push({ root: r, v }); if (Math.abs(v) > 1e-9) throw new Error(`root ${r} -> ${v}`); }
  const vtx = await ev("(x-3)^2-4", 3); checks.push({ vertex_y: vtx }); if (vtx !== -4) throw new Error("vertex");
  // formula with a=1,b=-6,c=5: discriminant and roots
  const disc = await ev("(-6)^2-4*1*5", 0); checks.push({ disc }); if (disc !== 16) throw new Error("disc");
  for (const [s, want] of [[1, 5], [-1, 1]]) { const v = await ev(`(6+(${s})*sqrt(16))/2`, 0); checks.push({ formula: s, v }); if (v !== want) throw new Error("formula root"); }
  // (x-3)^2 = 4 => x = 3 +- 2
  for (const [s, want] of [[1, 5], [-1, 1]]) { const v = await ev(`3+(${s})*2`, 0); if (v !== want) throw new Error("3+-2"); }
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Quadratics: completing the square",
    recap: false,
    beats: [{
      title: "The question",
      caption: "Where does the parabola y = x² − 6x + 5 cross the x-axis?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `x^2 - 6x + 5 = 0 \\quad ?`, at: [640, 330], size: 64 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects
  await call("text_equation", { id: "cs", tex: true, align_on: "=", at: [640, 300], size: 50, line_height: 100, lines: [
    `x^2 - 6x + 5 = x^2 - 6x + \\id{nine}{9} \\id{minus}{{}- 9} + 5`,
    `= \\id{sq}{(x-3)^2} {}- 4`,
  ] });
  // axes on the left, formulas on the right
  await call("layout_axes", { id: "ax", x_range: [-1, 7, 1], y_range: [-5, 6, 1], rect: [50, 90, 640, 470] });
  await call("graph_function", { id: "par", on: "ax", expr: "x^2-6*x+5", style: { color: HEX.sin, width: 5 } });
  await call("shape_point", { id: "vtx", at: [3, -4], space: "ax", style: { color: HEX.P } });
  await call("text_math", { id: "vl", tex: "(3,\\,-4)", at: [490, 540], size: 32, color: HEX.P });
  await call("shape_point", { id: "r1", at: [1, 0], space: "ax", style: { color: HEX.good } });
  await call("shape_point", { id: "r5", at: [5, 0], space: "ax", style: { color: HEX.good } });
  await call("text_math", { id: "vf", tex: `y = \\id{sq}{(x-3)^2} \\id{k}{{}- 4}`, at: [980, 170], size: 48, color: HEX.P });
  await call("text_math", { id: "vfn", tex: "\\text{vertex form: vertex at } (3,-4)", at: [980, 235], size: 28, color: HEX.muted });
  await call("text_math", { id: "rt", tex: `(x-3)^2 - 4 = 0 \\;\\Rightarrow\\; x = 3 \\pm 2`, at: [980, 335], size: 36 });
  await call("text_math", { id: "rt2", tex: `x = 1 \\quad\\text{or}\\quad x = 5`, at: [980, 400], size: 40, color: HEX.good });
  await call("text_math", { id: "qf", tex: `x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}`, at: [980, 330], size: 48, color: HEX.P });
  await call("text_math", { id: "qf2", tex: `= \\frac{6 \\pm \\sqrt{16}}{2} = \\frac{6 \\pm 4}{2} = 1 \\text{ or } 5`, at: [980, 460], size: 38, color: HEX.good });
  await call("text_math", { id: "abc", tex: `a=1,\\; b=-6,\\; c=5`, at: [980, 540], size: 30, color: HEX.muted });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Completing the square: add 9 and take it away, so the first three terms make (x − 3)².", [
    fo("q", 0), wr("cs.l0", 0.5, 1.8),
    { tool: "anim_highlight", args: { target: "cs.l0", parts: ["nine", "minus"], color: HEX.warn, duration: 1.0 }, at: 2.4 },
    wr("cs.l1", 3.4, 1.2),
    { tool: "anim_highlight", args: { target: "cs.l1", parts: ["sq"], color: HEX.P, duration: 1.0 }, at: 4.6 },
  ], { min_duration: 6 });
  await beat("B3", "Vertex form y = (x − 3)² − 4 shows the lowest point of the parabola: (3, −4).", [
    fo("cs.l0", 0), fo("cs.l1", 0),
    { tool: "anim_draw", args: { target: "ax", duration: 0.9 }, at: 0.4 },
    { tool: "anim_draw", args: { target: "par", duration: 1.4 }, at: 1.2 },
    wr("vf", 1.2, 1.2), fi("vtx", 2.6), fi("vl", 2.8), fi("vfn", 3.0),
  ], { min_duration: 6 });
  await beat("B4", "Set it to zero: (x − 3)² = 4, so x − 3 = ±2 and the roots are 1 and 5.", [
    fo("vfn", 0), wr("rt", 0.4, 1.5), fi("r1", 2.0), fi("r5", 2.3), wr("rt2", 2.4, 1.0),
  ], { min_duration: 6 });
  await beat("B5", "Doing this for any a x² + b x + c gives the quadratic formula.", [
    fo("rt", 0), fo("rt2", 0), fo("vf", 0),
    wr("qf", 0.6, 1.8), fi("abc", 2.4), wr("qf2", 2.6, 1.8),
  ], { min_duration: 6 });
  await beat("B6", "Same answer both ways: the parabola crosses the x-axis at 1 and 5.", [
    { tool: "anim_pulse", args: { target: "r1" }, at: 0.2 }, { tool: "anim_pulse", args: { target: "r5" }, at: 0.6 },
  ], { min_duration: 4 });

  // ---------------- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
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
    await call("scene_save", { name: "eval-s01" });
    copyFileSync(join(root, "web/src/scenes/eval-s01.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s01.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
