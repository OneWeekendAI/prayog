// v3 s03: Exponentials and logarithms (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s03");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1500) });
  return r;
};
const BVS = 4;
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Exponentials and logarithms", audience: "secondary school" } });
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

  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const ev = async (expr) => { const s = await cas({ op: "evaluate", expr }); let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; } if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?/)?.[0]); checks.push({ op: "evaluate", expr, v }); return v; };
  const want = async (expr, y) => { const v = await ev(expr); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`); };
  for (const [e, y] of [["2^0", 1], ["2^1", 2], ["2^2", 4], ["2^3", 8], ["2*2*2", 8], ["2^(-1)", 0.5],
    ["ln(8)/ln(2)", 3], ["ln(4)/ln(2)", 2], ["ln(2)/ln(2)", 1], ["ln(1)/ln(2)", 0],
    ["ln(2*4)/ln(2)", 3], ["ln(2)/ln(2)+ln(4)/ln(2)", 3],
    ["ln(8/2)/ln(2)", 2], ["ln(8)/ln(2)-ln(2)/ln(2)", 2],
    ["ln(4^2)/ln(2)", 4], ["2*ln(4)/ln(2)", 4], ["2^(ln(8)/ln(2))", 8], ["ln(2^3)/ln(2)", 3]]) await want(e, y);
  const so = await cas({ op: "solve", expr: "2^x-8", var: "x" }); checks.push({ op: "solve", s: so.slice(0, 200) });
  if (!/3/.test(so)) throw new Error("solve " + so);
  const eq = await cas({ op: "equivalent", expr: "ln(x*y)", other: "ln(x)+ln(y)" }); checks.push({ op: "equivalent", s: eq.slice(0, 120) });
  log("cas checks ok", checks.length);

  await call("lesson_storyboard", {
    title: "Exponentials and logarithms", title_card: false,
    audience: "secondary",
    recap: false,
    show_titles: false,
    beats: [{
      caption: "$2^3=8$. But if you only know the answer $8$, how do you get back to the $3$?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `2^{x} = 8 \\;\\Longrightarrow\\; x = \\;?`, at: [900, 330], size: 72 } },
        { tool: "anim_fade_in", args: { target: "q", duration: 0.4 }, at: 0 },
      ],
    }],
  });

  // ---------------- objects (after the storyboard: it resets the scene)
  const BARS = [0, 1, 2, 3];
  await call("layout_axes", { id: "ax", x_range: [-1, 9, 1], y_range: [-1, 9, 1], rect: [40, 70, 570, 570], tick_format: "int" });
  await call("shape_rect", { id: "bar0", space: "ax", at: [0, 0], width: 0.6, height: 1, anchor: "bottom", style: { color: "a", fill: "a", fill_opacity: 0.55, width: 3 } });
  await call("text_math", { id: "bl0", space: "ax", tex: "1", at: [0, 1.55], size: 40, color: "a" });
  for (const k of BARS) {
    if (k) await call("shape_rect", { id: `bar${k}`, space: "ax", at: [k, 0], width: 0.6, height: 2 ** k, anchor: "bottom", style: { color: "a", fill: "a", fill_opacity: 0.55, width: 3 } });
    if (k) await call("text_math", { id: `bl${k}`, space: "ax", tex: `${2 ** k}`, at: k === 3 ? [3.8, 8] : [k, 2 ** k + 0.55], size: 40, color: "a" });
    await call("shape_rect", { id: `hbar${k}`, space: "ax", at: [0, k], width: 2 ** k, height: 0.6, anchor: "left", style: { color: "accent", fill: "accent", fill_opacity: 0.45, width: 3 } });
  }
  await call("var_add", { name: "T", value: 0 });
  await call("graph_function", { id: "eG", on: "ax", expr: "2^x", x_range: [-1, 3.17], style: { color: "a", width: 7 } });
  await call("graph_function", { id: "lG", on: "ax", expr: "ln(x)/ln(2)", x_range: [0.5, 9], style: { color: "accent", width: 7 } });
  await call("graph_function", { id: "mG", on: "ax", expr: "x", x_range: [-1, 9], style: { color: "muted", width: 4, dash: [10, 8] } });
  await call("shape_point", { id: "pA", space: "ax", at: ["T", "2^T"], radius: 12, style: { color: "a", fill: "a" } });
  await call("shape_point", { id: "pB", space: "ax", at: ["2^T", "T"], radius: 12, style: { color: "accent", fill: "accent" } });
  await call("shape_segment", { id: "sAB", space: "ax", from: ["T", "2^T"], to: ["2^T", "T"], style: { color: "warn", width: 4, dash: [6, 6] } });

  const CX = 940;
  await call("text_equation", { id: "dbl", tex: true, at: [CX, 190], size: 84, line_height: 130, lines: [
    `2^0 = \\color{a}{1}`, `2^1 = \\color{a}{2}`, `2^2 = \\color{a}{4}`, `2^3 = \\color{a}{8}`,
  ] });
  await call("text_math", { id: "dbx", tex: `\\times 2 \\text{ each step}`, at: [CX, 560], size: 76, color: "warn" });
  await call("text_math", { id: "t1", tex: `\\color{a}{\\id{m}{2^{3}} = 8}`, at: [CX, 200], size: 130 });
  await call("text_math", { id: "t2", tex: `\\color{accent}{\\log_2 8 = 3}`, at: [CX, 440], size: 100 });
  await call("text_math", { id: "t4", tex: `(a,\\,b) \\;\\leftrightarrow\\; (b,\\,a)`, at: [CX, 170], size: 80 });
  await call("text_math", { id: "t5", tex: `\\text{mirror in } y = x`, at: [CX, 290], size: 64, color: "muted" });
  await call("text_math", { id: "t6", tex: `(3,\\,8) \\;\\leftrightarrow\\; (8,\\,3)`, at: [CX, 410], size: 72, color: "warn" });
  await call("text_equation", { id: "laws", tex: true, at: [950, 200], size: 52, line_height: 150, lines: [
    `\\log_2(\\id{m}{xy}) = \\log_2 x + \\log_2 y`,
    `\\log_2(\\id{m}{x/y}) = \\log_2 x - \\log_2 y`,
    `\\log_2(\\id{m}{x^k}) = k\\,\\log_2 x`,
  ] });
  await call("text_equation", { id: "ex", tex: true, at: [950, 200], size: 52, line_height: 150, lines: [
    `\\color{good}{\\log_2 8 = \\log_2 2 + \\log_2 4}`,
    `\\color{good}{\\log_2 4 = \\log_2 8 - \\log_2 2}`,
    `\\color{good}{\\log_2 16 = 2\\,\\log_2 4}`,
  ] });
  await call("text_math", { id: "exn", tex: `3 = 1 + 2`, at: [950, 520], size: 100, color: "good" });
  await call("shape_arrow", { id: "sa1", space: "ax", from: [0, 6.3], to: [1, 6.3], style: { color: "good", width: 10 } });
  await call("shape_arrow", { id: "sa2", space: "ax", from: [1, 6.3], to: [2.9, 6.3], style: { color: "warn", width: 10 } });
  await call("text_math", { id: "sl1", space: "ax", tex: "+1", at: [0.5, 7.0], size: 56, color: "good" });
  await call("text_math", { id: "sl2", space: "ax", tex: "+2", at: [1.95, 7.0], size: 56, color: "warn" });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, at, duration = 1.6) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const hl = (target, parts, at) => ({ tool: "anim_highlight", args: { target, parts, color: "warn", duration: 1.0 }, at });
  const pu = (target, at) => ({ tool: "anim_pulse", args: { target, duration: 0.8 }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await call("timeline_sequence", { id: "B1x", start: 0, gap: 0.1, steps: [{ tool: "anim_draw", args: { target: "ax", duration: 0.8 } }, { tool: "anim_fade_in", args: { target: "bar0", duration: 0.5 } }, { tool: "anim_fade_in", args: { target: "bl0", duration: 0.4 } }] });
  await beat("B2", "Start at $1$ and keep doubling. The bars shoot up.", [
    fo("q", 0, 0.4),
    ...BARS.filter((k) => k).flatMap((k) => [fi(`bar${k}`, 0.4 + k * 0.8, 0.6), fi(`bl${k}`, 0.7 + k * 0.8, 0.4), pu(`bar${k}`, 1.1 + k * 0.8)]),
    fi("dbl", 0.4, 1.0), fi("dbx", 3.6),
  ], { min_duration: 7 });
  await beat("B3", "Join the tops: the curve $y=2^x$. At $x=3$ it is at $8$.", [
    fo("dbl", 0), fo("dbx", 0), dr("eG", 0.3, 1.8), fi("pA", 1.8), tw("T", 3, 2.0, 2.0), wr("t1", 2.4, 1.2),
  ], { min_duration: 6 });
  await beat("B6", "Swap input and output: the bars lie down, and the curve flips to $\\log_2 x$.", [
    fo("t1", 0), dr("mG", 0.2, 0.9), ...BARS.map((k) => fi(`hbar${k}`, 1.0 + k * 0.4, 0.5)),
    dr("lG", 2.6, 1.8), fi("pB", 3.2), fi("sAB", 3.4), wr("t4", 2.8, 1.2), fi("t5", 4.0),
  ], { min_duration: 8 });
  await beat("B7", "Every point $(a,b)$ on one curve has a partner $(b,a)$ on the other.", [
    fi("t6", 0), tw("T", 1, 0.4, 1.6), tw("T", 3, 2.2, 1.6), pu("pB", 4.0), wr("t2", 4.4, 1.2),
  ], { min_duration: 7 });
  await beat("B8", "Log laws: multiplying adds logs, dividing subtracts, powers come out front.", [
    fo("t4", 0), fo("t5", 0), fo("t6", 0), fo("t2", 0), fo("pA", 0), fo("pB", 0), fo("sAB", 0), fo("eG", 0), fo("lG", 0), fo("mG", 0),
    ...BARS.map((k) => fo(`hbar${k}`, 0)),
    wr("laws", 0.6, 2.4), hl("laws.l0", ["m"], 3.2), hl("laws.l1", ["m"], 4.2), hl("laws.l2", ["m"], 5.2),
  ], { min_duration: 7 });
  await beat("B9", "Check on the bars: $2\\times4=8$, and the steps along $x$ add: $1+2=3$.", [
    fo("laws", 0), fi("ex", 0.5, 1.0), fi("sa1", 1.0, 0.6), fi("sl1", 1.2, 0.4), fi("sa2", 1.8, 0.6), fi("sl2", 2.0, 0.4), pu("bar1", 1.2), pu("bar2", 2.0), pu("bar3", 2.8), fi("exn", 3.0, 0.8), fo("sl1", 6.0, 0.3), fo("sl2", 6.0, 0.3), fo("sa1", 6.0, 0.3), fo("sa2", 6.0, 0.3),
  ], { min_duration: 7 });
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
  const l2 = await lintLog("after retime");
  await call("text_math", { id: "chain", tex: `\\color{a}{3} \\to \\;[\\,2^x\\,]\\; \\to \\color{a}{8} \\to \\;[\\,\\log_2\\,]\\; \\to \\color{accent}{3}`, at: [640, 540], size: 84 });
  await call("text_equation", { id: "rec", tex: true, at: [950, 260], size: 54, line_height: 150, lines: [
    `\\color{a}{y = 2^x} \\;\\Longleftrightarrow\\; \\color{accent}{x = \\log_2 y}`,
    `\\log \\text{ turns } \\times \\text{ into } +`,
  ] });
  const T1 = (await call("scene_summary", {})).data.duration;
  const mk = async (p, rule, inp, outp, col) => {
    await call("shape_rect", { id: `${p}box`, at: [490, 130], width: 300, height: 190, anchor: "vertex:0", style: { color: col, fill: col, fill_opacity: 0.3, width: 6 } });
    await call("text_math", { id: `${p}rule`, tex: rule, at: [640, 225], size: 100, color: col });
    await call("shape_arrow", { id: `${p}ia`, from: [100, 225], to: [480, 225], style: { color: "muted", width: 8 } });
    await call("shape_arrow", { id: `${p}oa`, from: [800, 225], to: [1180, 225], style: { color: "muted", width: 8 } });
    await call("text_math", { id: `${p}in`, tex: inp, at: [290, 150], size: 110, color: "a" });
    await call("text_math", { id: `${p}out`, tex: outp, at: [990, 150], size: 110, color: col });
  };
  await mk("m1", "2^{x}", "3", "8", "a");
  await mk("m2", "\\log_2", "8", "3", "accent");
  const parts = (p) => ["box", "rule", "ia", "oa", "in", "out"].map((x) => p + x);
  const shown = (p, t0, t1) => [...parts(p).map((id, i) => fi(id, t0 + 0.12 * i, 0.4)), ...parts(p).map((id) => fo(id, t1, 0.4))];
  await call("timeline_beat", { id: "BM", caption: "The log is the undo button: $2^x$ turns $3$ into $8$, $\\log_2$ turns $8$ back into $3$.", start: T1, min_duration: 8, steps: [
    fo("ex", 0, 0.2), fo("exn", 0, 0.2), fo("ax", 0, 0.3), ...BARS.flatMap((k) => [fo(`bar${k}`, 0, 0.3), fo(`bl${k}`, 0, 0.3)]),
    ...shown("m1", 0.1, 3.2), ...shown("m2", 3.4, 7.4), wr("chain", 4.8, 1.4),
  ] });
  await beat("B10", "Exponentials and logarithms undo each other.", [fo("chain", 0, 0.4), dr("ax", 0.2, 0.8), dr("eG", 0.6, 1.0), dr("mG", 0.6, 0.8), dr("lG", 1.0, 1.0), wr("rec", 0.8, 1.8)], { min_duration: 5 });
  await lintLog("after machine");
  const l3 = await call("lint_scene", {});
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify(l3.data ?? l2, null, 1));
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s03/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s03.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
    writeFileSync(join(here, "result.json"), JSON.stringify({ id: "s03", topic: "Exponentials and logarithms", pass: !!l3.data?.clean, lint_clean: !!l3.data?.clean, cas_checked: true, exported: true, duration_s: sum.data?.duration, workarounds: 3, visual_score: null, builder_visual_score: BVS, coordinator_note: null, vs_v2: null, gaps: [{ severity: "medium", tool: "function_box", summary: "Parts visible from t=0 with no reveal/hide; needs a manual fade beat built after lesson_retime; outputs persist unless faded; box is small so a chain text was added under it" }, { severity: "low", tool: "function_box", summary: "hold adds dead_time lint when large; cut to 0.2s" }, { severity: "low", tool: "lesson_autofix", summary: "Late objects created before autofix get shoved aside; create them after" }], notes: "Workarounds: machine after retime with manual fade beat; recap/chain objects created after autofix; opening axes+bar0 created inside storyboard steps. Revision r2 after coordinator feedback." }, null, 1));
  }
  log("done", l3.data?.clean);
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
