// Eval s02: Function transformations (secondary school). MCP tool calls only.
import { writeFileSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s02");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { f: "#58c4dd", g: "#ffd166", good: "#81c784", bad: "#ef5350", muted: "#c9ced6", warn: "#ff8a65" };
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------- CAS: f(x) = x^2 - 2x, vertex (1,-1), roots 0 and 2
  const cas = (a) => call("cas", a);
  const eqv = async (e, o) => { const r = String(await cas({ op: "equivalent", expr: e, other: o })); const ok = /true|equivalent|yes/i.test(r) && !/not/i.test(r); checks.push({ e, o, ok, r }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const ev = async (expr, x) => Number(await cas({ op: "evaluate", expr, vars: { x } }));
  const want = async (expr, x, y) => { const v = await ev(expr, x); checks.push({ expr, x, v, y }); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} at ${x} = ${v}, want ${y}`); };
  const F = (u) => `(${u})^2-2*(${u})`;
  await eqv(F("x"), "x^2-2*x");
  await want(F("x"), 0, 0); await want(F("x"), 2, 0); await want(F("x"), 1, -1);       // roots, vertex of f
  await eqv(F("x-3"), "x^2-8*x+15");                                                      // f(x-3)
  await want(F("x-3"), 3, 0); await want(F("x-3"), 5, 0); await want(F("x-3"), 4, -1);   // roots 3,5; vertex (4,-1): moved 3 right
  await eqv(`${F("x")}+2`, "x^2-2*x+2");                                                  // f(x)+2
  await want(`${F("x")}+2`, 1, 1);                                                        // vertex (1,1): moved 2 up
  await eqv(`2*(${F("x")})`, "2*x^2-4*x");                                                // 2 f(x)
  await want(`2*(${F("x")})`, 1, -2); await want(`2*(${F("x")})`, 3, 6); await want(F("3"), 0, 3); // 2 f(3) = 6 = 2*3
  await eqv(`-(${F("x")})`, "-x^2+2*x");                                                  // -f(x)
  await want(`-(${F("x")})`, 1, 1);                                                       // vertex (1,1): flipped over x-axis
  await eqv(F("-x"), "x^2+2*x");                                                          // f(-x)
  await want(F("-x"), -1, -1); await want(F("-x"), -2, 0); await want(F("-x"), 0, 0);    // vertex (-1,-1); roots 0,-2
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Function transformations",
    recap: false,
    beats: [{
      title: "The question",
      caption: "How do you move, stretch and flip a graph without redrawing it?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.f}}{y = f(x)} \\;\\longrightarrow\\; \\color{${HEX.g}}{y = ?}`, at: [640, 330], size: 64 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects
  for (const [n, v] of [["H", 0], ["K", 0], ["S", 1], ["R", 1], ["X", 1]]) await call("var_add", { name: n, value: v });
  await call("layout_axes", { id: "ax", x_range: [-4, 6, 1], y_range: [-3, 7, 1], rect: [40, 90, 640, 470] });
  await call("graph_function", { id: "fG", on: "ax", expr: "x^2-2*x", style: { color: HEX.f, width: 5 } });
  const g = (id, expr) => call("graph_function", { id, on: "ax", expr, style: { color: HEX.g, width: 5 } });
  await g("gH", "(x-H)^2-2*(x-H)");
  await g("gK", "x^2-2*x+K");
  await g("gS", "S*(x^2-2*x)");
  await g("gR", "R*(x^2-2*x)");
  await g("gX", "(X*x)^2-2*(X*x)");
  const lab = (id, tex, y = 190) => call("text_math", { id, tex, at: [990, y], size: 52 });
  const note = (id, tex, y = 265) => call("text_math", { id, tex, at: [990, y], size: 30, color: HEX.muted });
  await lab("lf", `\\color{${HEX.f}}{f(x) = x^2 - 2x}`);
  await note("nf", `\\text{roots at } 0 \\text{ and } 2,\\ \\text{lowest point } (1,\\,-1)`);
  await lab("l1", `\\color{${HEX.g}}{g(x) = f(x \\id{m}{- 3})}`);
  await note("n1", `\\text{replace } x \\text{ by } x - 3: \\text{ graph moves 3 right}`);
  await call("text_math", { id: "e1", tex: `\\text{lowest point } (1,-1) \\to (4,-1)`, at: [990, 330], size: 30, color: HEX.good });
  await lab("l2", `\\color{${HEX.g}}{g(x) = f(x) \\id{m}{+ 2}}`);
  await note("n2", `\\text{add 2 to every output: graph moves 2 up}`);
  await call("text_math", { id: "e2", tex: `\\text{lowest point } (1,-1) \\to (1,1)`, at: [990, 330], size: 30, color: HEX.good });
  await lab("l3", `\\color{${HEX.g}}{g(x) = \\id{m}{2}\\,f(x)}`);
  await note("n3", `\\text{double every output: graph stretches away from the } x\\text{-axis}`);
  await call("text_math", { id: "e3", tex: `f(3) = 3 \\;\\to\\; g(3) = 6`, at: [990, 330], size: 30, color: HEX.good });
  await lab("l4", `\\color{${HEX.g}}{g(x) = \\id{m}{-}f(x)}`);
  await note("n4", `\\text{flip the sign of every output: reflect in the } x\\text{-axis}`);
  await call("text_math", { id: "e4", tex: `\\text{lowest point } (1,-1) \\to \\text{highest point } (1,1)`, at: [990, 330], size: 30, color: HEX.good });
  await lab("l5", `\\color{${HEX.g}}{g(x) = f(\\id{m}{-}x)}`);
  await note("n5", `\\text{flip the sign of every input: reflect in the } y\\text{-axis}`);
  await call("text_math", { id: "e5", tex: `\\text{lowest point } (1,-1) \\to (-1,-1)`, at: [990, 330], size: 30, color: HEX.good });
  await call("text_equation", { id: "rec", tex: true, at: [640, 270], size: 44, line_height: 80, lines: [
    `\\color{${HEX.g}}{f(x - h)} \\;\\text{ moves right by } h`,
    `\\color{${HEX.g}}{f(x) + k} \\;\\text{ moves up by } k`,
    `\\color{${HEX.g}}{a\\,f(x)} \\;\\text{ stretches by } a`,
    `\\color{${HEX.g}}{-f(x)} \\;\\text{ flips in the } x\\text{-axis}`,
    `\\color{${HEX.g}}{f(-x)} \\;\\text{ flips in the } y\\text{-axis}`,
  ] });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, at, duration = 1.6) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const hl = (target, parts, at) => ({ tool: "anim_highlight", args: { target, parts, color: HEX.warn, duration: 1.0 }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Start with f(x) = x² − 2x. We will move this one parabola around.", [
    fo("q", 0), dr("ax", 0.4, 0.9), dr("fG", 1.0, 1.2), wr("lf", 1.2, 1.2), fi("nf", 2.6),
  ], { min_duration: 5 });
  await beat("B3", "Shift: f(x − 3) slides the graph 3 to the right.", [
    fo("lf", 0), fo("nf", 0), fi("gH", 0.1, 0.2), wr("l1", 0.4, 1.0), fi("n1", 1.4), tw("H", 3, 1.4), fi("e1", 3.2), hl("l1", ["m"], 2.2),
  ], { min_duration: 5.5 });
  await beat("B4", "Shift: f(x) + 2 lifts the graph 2 up.", [
    fo("gH", 0), fo("l1", 0), fo("n1", 0), fo("e1", 0), fi("gK", 0.1, 0.2), wr("l2", 0.4, 1.0), fi("n2", 1.4), tw("K", 2, 1.4), fi("e2", 3.2), hl("l2", ["m"], 2.2),
  ], { min_duration: 5.5 });
  await beat("B5", "Stretch: 2f(x) doubles every height.", [
    fo("gK", 0), fo("l2", 0), fo("n2", 0), fo("e2", 0), fi("gS", 0.1, 0.2), wr("l3", 0.4, 1.0), fi("n3", 1.4), tw("S", 2, 1.4), fi("e3", 3.2), hl("l3", ["m"], 2.2),
  ], { min_duration: 5.5 });
  await beat("B6", "Reflect: −f(x) flips the graph upside down, across the x-axis.", [
    fo("gS", 0), fo("l3", 0), fo("n3", 0), fo("e3", 0), fi("gR", 0.1, 0.2), wr("l4", 0.4, 1.0), fi("n4", 1.4), tw("R", -1, 1.6, 2.0), fi("e4", 3.6), hl("l4", ["m"], 2.2),
  ], { min_duration: 5.5 });
  await beat("B7", "Reflect: f(−x) flips it left to right, across the y-axis.", [
    fo("gR", 0), fo("l4", 0), fo("n4", 0), fo("e4", 0), fi("gX", 0.1, 0.2), wr("l5", 0.4, 1.0), fi("n5", 1.4), tw("X", -1, 1.6, 2.0), fi("e5", 3.6), hl("l5", ["m"], 2.2),
  ], { min_duration: 5.5 });
  await beat("B8", "Inside the bracket changes x, outside changes y.", [
    fo("gX", 0), fo("l5", 0), fo("n5", 0), fo("e5", 0), fo("ax", 0), fo("fG", 0), wr("rec", 0.7, 3.0),
  ], { min_duration: 6 });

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
  await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval-s02" });
    copyFileSync(join(root, "web/src/scenes/eval-s02.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s02.mp4" });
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
