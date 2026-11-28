// v2 s03: Exponentials and logarithms (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s03");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1000) });
  return r;
};
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  // what a user's assistant does first
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Exponentials and logarithms" } });
  writeFileSync(join(here, "_prompt.txt"), JSON.stringify(pr, null, 1));
  for (const [uri, f] of [["prayog://catalog", "_catalog.txt"], ["prayog://style-guide", "_style-guide.txt"]]) {
    const r = await c.request("resources/read", { uri });
    writeFileSync(join(here, f), r.contents.map((x) => x.text).join("\n"));
  }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "linear"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  // ---------------- CAS
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const ev = async (expr, vars) => { const s = await cas({ op: "evaluate", expr, ...(vars ? { vars } : {}) }); let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; } if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?/)?.[0]); checks.push({ op: "evaluate", expr, vars, v }); return v; };
  const want = async (expr, y) => { const v = await ev(expr); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`); };
  await want("2^3", 8); await want("2^0", 1); await want("2^(-1)", 0.5);
  await want("ln(8)/ln(2)", 3); await want("ln(4)/ln(2)", 2); await want("ln(2)/ln(2)", 1); await want("ln(1)/ln(2)", 0);
  await want("ln(2*4)/ln(2)", 3); await want("ln(2)/ln(2)+ln(4)/ln(2)", 3);     // product law
  await want("ln(8/2)/ln(2)", 2); await want("ln(8)/ln(2)-ln(2)/ln(2)", 2);     // quotient law
  await want("ln(4^2)/ln(2)", 4); await want("2*ln(4)/ln(2)", 4);               // power law
  await want("ln(2^5)/ln(2)", 5);
  const so = await cas({ op: "solve", expr: "2^x-8", var: "x" }); checks.push({ op: "solve", s: so.slice(0, 200) });
  if (!/3/.test(so)) throw new Error("solve " + so);
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Exponentials and logarithms",
    audience: "secondary",
    recap: false,
    beats: [{
      title: "The question",
      caption: "$2^3=8$. But if you only know the answer $8$, how do you get back to the $3$?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `2^{x} = 8 \\;\\Longrightarrow\\; x = \\;?`, at: [640, 330], size: 96 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects
  await call("var_add", { name: "T", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [-1, 9, 1], y_range: [-1, 9, 1], rect: [40, 70, 570, 570], tick_format: "int" });
  await call("graph_function", { id: "eG", on: "ax", expr: "2^x", x_range: [-1, 3.17], style: { color: "a", width: 7 } });
  await call("graph_function", { id: "lG", on: "ax", expr: "ln(x)/ln(2)", x_range: [0.5, 9], style: { color: "accent", width: 7 } });
  await call("graph_function", { id: "mG", on: "ax", expr: "x", x_range: [-1, 9], style: { color: "muted", width: 4, dash: [10, 8] } });
  await call("shape_point", { id: "pA", space: "ax", at: ["T", "2^T"], radius: 11, style: { color: "a", fill: "a" } });
  await call("shape_point", { id: "pB", space: "ax", at: ["2^T", "T"], radius: 11, style: { color: "accent", fill: "accent" } });
  await call("shape_segment", { id: "sAB", space: "ax", from: ["T", "2^T"], to: ["2^T", "T"], style: { color: "warn", width: 4, dash: [6, 6] } });
  await call("ui_slider", { id: "sT", var: "T", min: 0, max: 3, at: [760, 610], width: 440, name: "x", style: { color: "a" } });

  const CX = 940;
  await call("text_math", { id: "t1", tex: `\\color{a}{\\id{m}{2^{3}} = 8}`, at: [CX, 170], size: 84 });
  await call("text_math", { id: "t2", tex: `\\color{accent}{\\log_2 8 = 3}`, at: [CX, 310], size: 84 });
  await call("text_math", { id: "t3", tex: `\\text{undo: } 2^x \\leftrightarrow \\log_2 x`, at: [CX, 440], size: 48, color: "muted" });
  await call("text_math", { id: "t4", tex: `(a,\\,b) \\;\\leftrightarrow\\; (b,\\,a)`, at: [CX, 170], size: 72 });
  await call("text_math", { id: "t5", tex: `\\text{mirror in } y = x`, at: [CX, 290], size: 56, color: "muted" });
  await call("text_math", { id: "t6", tex: `(3,\\,8) \\;\\leftrightarrow\\; (8,\\,3)`, at: [CX, 410], size: 64, color: "warn" });
  await call("text_equation", { id: "laws", tex: true, at: [CX + 40, 230], size: 48, line_height: 100, lines: [
    `\\log_2(\\id{m}{xy}) = \\log_2 x + \\log_2 y`,
    `\\log_2(\\id{m}{x/y}) = \\log_2 x - \\log_2 y`,
    `\\log_2(\\id{m}{x^k}) = k\\,\\log_2 x`,
  ] });
  await call("text_equation", { id: "ex", tex: true, at: [CX, 480], size: 44, line_height: 84, lines: [
    `\\color{good}{\\log_2 8 = \\log_2 2 + \\log_2 4 \\;\\;(\\id{m}{3 = 1 + 2})}`,
    `\\color{good}{\\log_2 4 = \\log_2 8 - \\log_2 2 \\;\\;(2 = 3 - 1)}`,
    `\\color{good}{\\log_2 16 = 2\\,\\log_2 4 \\;\\;(4 = 2 \\cdot 2)}`,
  ] });
  await call("text_equation", { id: "rec", tex: true, at: [CX, 300], size: 64, line_height: 130, lines: [
    `\\color{a}{y = 2^x} \\;\\Longleftrightarrow\\; \\color{accent}{x = \\log_2 y}`,
    `\\log \\text{ turns } \\times \\text{ into } +`,
  ] });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, at, duration = 1.6) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const hl = (target, parts, at) => ({ tool: "anim_highlight", args: { target, parts, color: "warn", duration: 1.0 }, at });
  const slid = (at = 0.3) => [fi("sT_track", at), fi("sT_knob", at), fi("sT_label", at)];
  const sliF = [fo("sT_track", 0), fo("sT_knob", 0), fo("sT_label", 0)];
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "$y=2^x$ climbs fast: $2^3=8$.", [
    fo("q", 0), dr("ax", 0.4, 1.0), dr("eG", 1.2, 1.4), fi("pA", 2.4), wr("t1", 2.6, 1.2), ...slid(2.6), tw("T", 3, 3.0, 2.0),
  ], { min_duration: 6 });
  await beat("B3", "The log is the undo button: $\\log_2 8=3$ asks \"2 to what power gives 8?\"", [
    fi("pB", 0.1), dr("lG", 0.2, 1.6), wr("t2", 1.2, 1.2), fi("t3", 2.8), hl("t1", ["m"], 3.2),
  ], { min_duration: 6 });
  await beat("B4", "The two curves are mirror images in the line $y=x$: swap input and output.", [
    fo("t1", 0), fo("t2", 0), fo("t3", 0), dr("mG", 0.2, 1.0), fi("sAB", 1.0), wr("t4", 1.2, 1.2), fi("t5", 2.4),
    fi("t6", 3.4), tw("T", 1, 3.6, 1.6), tw("T", 3, 5.4, 1.6),
  ], { min_duration: 8 });
  await beat("B5", "Log laws: multiplying adds logs, dividing subtracts, powers come out front.", [
    fo("t4", 0), fo("t5", 0), fo("t6", 0), fo("pA", 0), fo("pB", 0), fo("sAB", 0), ...sliF, wr("laws", 0.4, 2.4), hl("laws.l0", ["m"], 3.0), hl("laws.l1", ["m"], 4.0), hl("laws.l2", ["m"], 5.0),
  ], { min_duration: 7 });
  await beat("B6", "Check with numbers: $\\log_2 8=3$ is $1+2$.", [
    fi("ex", 0.2, 1.0), hl("ex.l0", ["m"], 1.6),
  ], { min_duration: 6 });
  await beat("B7", "Exponentials and logarithms undo each other.", [
    fo("laws", 0), fo("ex", 0), wr("rec", 0.6, 2.4),
  ], { min_duration: 6 });

  // ---------------- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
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
    await call("scene_save", { path: "projects/maths/curriculum-v2/s03/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s03.mp4" });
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
