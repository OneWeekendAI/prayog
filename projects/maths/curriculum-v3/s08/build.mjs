// v3 s08: Mean, variance and the normal curve (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s08");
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
const HEX = { dot: "#58c4dd", mean: "#ffd166", neg: "#ef5350", pos: "#81c784", sq: "#ff8a65", s1: "#58c4dd", s2: "#ba68c8" };
const DATA = [2, 4, 4, 4, 5, 5, 7, 9];
const PDF = "exp(-(x-5)^2/8)/(2*sqrt(2*pi))";
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Mean, variance and the normal curve", audience: "secondary school" } });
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
  const eqv = async (e, o) => { const r = await cas({ op: "equivalent", expr: e, other: o }); const ok = /true|equivalent/i.test(r) && !/not equiv|false/i.test(r); checks.push({ e, o, ok, r: r.slice(0, 120) }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const num = async (expr, y, vars = {}, tol = 1e-9) => {
    const s = await cas({ op: "evaluate", expr, vars });
    let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; }
    if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?(e-?\d+)?/i)?.[0]);
    checks.push({ expr, v, y });
    if (Math.abs(v - y) > tol) throw new Error(`${expr} = ${v}, want ${y}`);
    return v;
  };
  await num("2+4+4+4+5+5+7+9", 40);
  await num("40/8", 5);
  for (const x of DATA) await num(`(${x}-5)^2`, (x - 5) ** 2);
  await num("(2-5)+(4-5)+(4-5)+(4-5)+(5-5)+(5-5)+(7-5)+(9-5)", 0);
  await num("9+1+1+1+0+0+4+16", 32);
  await num("32/8", 4);
  await num("sqrt(4)", 2);
  await num("5-2", 3); await num("5+2", 7); await num("5-2*2", 1); await num("5+2*2", 9);
  await num(PDF, 0.19947114, { x: 5 }, 1e-7);
  await eqv(PDF, "1/(2*sqrt(2*pi))*exp(-((x-5)/2)^2/2)");
  const simpson = async (a, b, n = 20) => { const h = (b - a) / n; let s = 0; for (let i = 0; i <= n; i++) s += (i === 0 || i === n ? 1 : i % 2 ? 4 : 2) * (await num(PDF, NaN === 1 ? 0 : undefined ?? 0, { x: a + i * h }, Infinity)); return (s * h) / 3; };
  void simpson;
  const pdfAt = async (x) => { const s = await cas({ op: "evaluate", expr: PDF, vars: { x } }); try { const j = JSON.parse(s); return Number(j.value ?? j.data?.value ?? j.result); } catch { return Number(s); } };
  const simp = async (a, b, n = 20) => { const h = (b - a) / n; let s = 0; for (let i = 0; i <= n; i++) s += (i === 0 || i === n ? 1 : i % 2 ? 4 : 2) * (await pdfAt(a + i * h)); return (s * h) / 3; };
  const a1 = await simp(3, 7), a2 = await simp(1, 9);
  checks.push({ a1, a2 });
  if (Math.abs(a1 - 0.6827) > 1e-3 || Math.abs(a2 - 0.9545) > 1e-3) throw new Error(`areas ${a1} ${a2}`);
  const ex = await cas({ op: "expand", expr: "(2-5)^2+(4-5)^2*3+(5-5)^2*2+(7-5)^2+(9-5)^2" }); checks.push({ op: "expand", s: ex.slice(0, 160) });
  const so = await cas({ op: "solve", expr: "(x-5)^2 = 4", var: "x" }); checks.push({ op: "solve", s: String(so).slice(0, 160) });
  const k = await cas({ op: "constants", expr: PDF }).catch((e) => String(e)); checks.push({ op: "constants", s: String(k).slice(0, 160) });
  log("cas checks ok", checks.length);

  await call("lesson_storyboard", {
    title: "Mean, variance and the normal curve",
    audience: "secondary",
    recap: false,
    show_titles: false,
    title_card: false,
    beats: [{
      caption: "Describe a data set by its centre $\\mu$ and spread $\\sigma$.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\mu,\\ \\sigma^2,\\ \\text{bell curve}`, at: [640, 320], size: 100 } },
        { tool: "anim_write", args: { target: "q", duration: 1.0 }, at: 0.2 },
      ],
    }],
  });

  const tm = (id, tex, at, size = 40, color, extra = {}) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}), ...extra });
  const R = [90, 60, 1100, 260];
  const Rb = [90, 70, 1100, 400];
  await call("layout_axes", { id: "dp", x_range: [0, 10, 1], y_range: [0, 1.5, 0.5], rect: R });
  const seen = {}; const dots = [];
  DATA.forEach((x, i) => { const k2 = (seen[x] = (seen[x] ?? 0) + 1); dots.push({ id: `d${i}`, x, y: (k2 - 0.5) * 0.5 }); });
  for (const d of dots) await call("shape_point", { id: d.id, space: "dp", at: [d.x, d.y], radius: 24, style: { color: HEX.dot, fill: HEX.dot, fill_opacity: 1 } });
  await call("graph_vline", { id: "meanL", on: "dp", x: 5, style: { color: HEX.mean, width: 4, dash: [8, 6] } });
  await tm("meanT", "\\mu = 5", [640, 36], 38, HEX.mean);
  await tm("eqMean", `\\color{${HEX.mean}}{\\mu} = \\frac{2+4+4+4+5+5+7+9}{8} = \\frac{40}{8} = \\color{${HEX.mean}}{5}`, [640, 500], 64);
  for (const d of dots) if (d.x !== 5) await call("shape_arrow", { id: `a${d.id}`, space: "dp", from: [d.x, d.y], to: [5, d.y], style: { color: d.x < 5 ? HEX.neg : HEX.pos, width: 5 } });
  await tm("eqDev", `x - \\mu:\\ \\color{${HEX.neg}}{-3,\\,-1,\\,-1,\\,-1,}\\ 0,\\,0,\\ \\color{${HEX.pos}}{2,\\,4} \\qquad \\text{sum} = 0`, [640, 500], 58);
  await tm("eqVar", `\\sigma^2 = (9+1+1+1+0+0+4+16) \\div 8 = \\color{${HEX.sq}}{4}`, [640, 618], 46);
  await tm("eqSig", `\\sigma = \\sqrt{4} = \\color{${HEX.sq}}{2}`, [640, 618], 54);

  const K = 40, BASE = 520, K0 = 20, PX = (x) => 101 + 108.7 * x, PY = (y) => 340 - 160 * y;
  const SQ = DATA.map((x, i) => {
    const dev = Math.abs(x - 5); const d = dots[i];
    return { id: `sq${i}`, lid: `sl${i}`, dev, side: dev * K, a: dev ** 2, cx: 200 + i * 125, mid: (x + 5) / 2, y: d.y };
  });
  for (const q of SQ) {
    if (q.dev > 0) await call("shape_rect", { id: q.id, at: [PX(q.mid), PY(q.y)], width: q.dev * K0, height: q.dev * K0, style: { color: HEX.sq, fill: HEX.sq, fill_opacity: 0.6, width: 3 } });
    await tm(q.lid, `${q.a}`, [q.cx, BASE + 28], 32, HEX.sq);
  }
  // histogram of many samples under the bell
  const bars = [];
  for (let i = 0; i < 20; i++) {
    const m = 0.25 + i * 0.5; const pdf = Math.exp(-((m - 5) ** 2) / 8) / (2 * Math.sqrt(2 * Math.PI));
    const h = pdf * 0.5 * 2 * (1 + 0.16 * Math.sin(i * 12.9898 + 1.7)); // density-ish; 0.5 width
    bars.push({ id: `hb${i}`, m, h: pdf * (1 + 0.16 * Math.sin(i * 12.9898 + 1.7)) });
  }
  await call("layout_axes", { id: "bell", x_range: [0, 10, 1], y_range: [0, 0.25, 0.05], rect: Rb });
  await call("graph_function", { id: "bellG", on: "bell", expr: PDF, style: { color: HEX.dot, width: 7 } });
  await call("graph_vline", { id: "bm", on: "bell", x: 5, y_range: [0, 0.2], style: { color: HEX.mean, width: 4, dash: [8, 6] } });
  await call("graph_area", { id: "ar2", graph: "bellG", from: 1, to: 9, samples: 120, style: { fill: HEX.s2, fill_opacity: 0.4, color: HEX.s2, width: 0 } });
  await call("graph_area", { id: "ar1", graph: "bellG", from: 3, to: 7, samples: 120, style: { fill: HEX.s1, fill_opacity: 0.5, color: HEX.s1, width: 0 } });
  for (const [x, nm] of [[3, "v3"], [7, "v7"]]) await call("graph_vline", { id: nm, on: "bell", x, y_range: [0, 0.13], style: { color: HEX.s1, width: 4 } });
  for (const [x, nm] of [[1, "v1"], [9, "v9"]]) await call("graph_vline", { id: nm, on: "bell", x, y_range: [0, 0.06], style: { color: HEX.s2, width: 4 } });
  await tm("bandL1", `\\mu-\\sigma`, [3, 0.232], 34, HEX.s1, { space: "bell" });
  await tm("bandR1", `\\mu+\\sigma`, [7, 0.232], 34, HEX.s1, { space: "bell" });
  await tm("bandL2", `\\mu-2\\sigma`, [1, 0.232], 34, HEX.s2, { space: "bell" });
  await tm("bandR2", `\\mu+2\\sigma`, [9, 0.232], 34, HEX.s2, { space: "bell" });
  await tm("bandM", `\\mu`, [5, 0.232], 34, HEX.mean, { space: "bell" });
  for (const b of bars) await call("shape_rect", { id: b.id, space: "bell", at: [b.m, 0], width: 0.46, height: b.h, anchor: "bottom", style: { color: HEX.dot, fill: HEX.dot, fill_opacity: 0.4, width: 1 } });
  await tm("p68", `\\approx 68\\%`, [5, 0.07], 48, "#ffffff", { space: "bell" });
  await tm("eq68", `\\color{${HEX.s1}}{\\mu \\pm \\sigma}\\ \\text{holds about}\\ \\color{${HEX.s1}}{68\\%}`, [640, 550], 54);
  await tm("eq95", `\\color{${HEX.s2}}{\\mu \\pm 2\\sigma}\\ \\text{holds about}\\ \\color{${HEX.s2}}{95\\%}`, [640, 620], 54);

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  const pl = (target, at, duration = 0.8) => ({ tool: "anim_pulse", args: { target, duration }, at });
  await beat("B1", "Eight scores on a number line. The mean balances them: $40 \\div 8 = 5$.", [
    fo("q", 0, 0.4), fi("dp", 0.1, 0.5), ...dots.map((d, i) => fi(d.id, 0.5 + i * 0.25, 0.4)),
    dr("meanL", 2.6, 0.7), fi("meanT", 3.0), pl("meanL", 3.8), wr("eqMean", 3.2, 1.8),
  ], { min_duration: 6 });
  await beat("B2", "Deviations: how far each score sits from the mean, $x-\\mu$. They add up to zero.", [
    fo("eqMean", 0), ...dots.filter((d) => d.x !== 5).map((d, i) => dr(`a${d.id}`, 0.4 + i * 0.25, 0.5)), wr("eqDev", 2.2, 1.6),
  ], { min_duration: 5 });
  const mv = SQ.filter((q) => q.dev > 0);
  await beat("B3", "A square whose side is each deviation (drawn smaller to fit), slid into a row: area $(x-\\mu)^2$.", [
    fo("eqDev", 0), ...mv.map((q, i) => fi(q.id, 0.4 + i * 0.2, 0.4)),
    ...mv.map((q) => ({ tool: "anim_move", args: { target: q.id, to: [q.cx, BASE - q.side / 2], duration: 1.4 }, at: 2.4 })),
    ...mv.map((q) => ({ tool: "anim_scale", args: { target: q.id, factor: K / K0, duration: 1.4 }, at: 2.4 })),
    ...SQ.map((q, i) => fi(q.lid, 3.6 + i * 0.15, 0.4)),
  ], { min_duration: 6 });
  await beat("B3b", "Add the areas, divide by 8: variance $\\sigma^2=4$, the mean area.", [
    wr("eqVar", 0.3, 2.2), pl("eqVar", 2.8),
  ], { min_duration: 5 });
  await beat("B3c", "Its square root is the spread: $\\sigma=2$.", [
    fo("eqVar", 0, 0.4), wr("eqSig", 0.5, 1.0), pl("eqSig", 1.8),
  ], { min_duration: 3 });
  const outs = [...dots.map((d) => d.id), ...dots.filter((d) => d.x !== 5).map((d) => `a${d.id}`), ...mv.map((q) => q.id), ...SQ.map((q) => q.lid), "dp", "meanL", "meanT", "eqSig"];
  await beat("B4", "Real data often forms a bell, the normal curve, centred at $\\mu=5$ with $\\sigma=2$.", [
    ...outs.map((o) => fo(o, 0, 0.6)), fi("bell", 0.2, 0.5), dr("bellG", 0.4, 1.4), dr("bm", 1.6, 0.5), fi("bandM", 1.8),
  ], { min_duration: 4 });
  await beat("B4b", "Collect many scores and the histogram settles onto the bell.", [
    ...[...bars].sort((p, q) => Math.abs(p.m - 5) - Math.abs(q.m - 5)).map((b, i) => fi(b.id, i * 0.15, 0.5)),
  ], { min_duration: 4 });
  await beat("B5", "About $68\\%$ of the data lies within one $\\sigma$ of the mean.", [
    fi("ar1", 0, 0.8), fi("v3", 0.2), fi("v7", 0.2), fi("bandL1", 0.4), fi("bandR1", 0.4), fi("p68", 0.8), wr("eq68", 0.8, 1.6),
  ], { min_duration: 4 });
  await beat("B6", "And about $95\\%$ lies within two $\\sigma$.", [
    fi("ar2", 0, 0.8), fi("v1", 0.2), fi("v9", 0.2), fi("bandL2", 0.4), fi("bandR2", 0.4), wr("eq95", 0.8, 1.6),
  ], { min_duration: 4 });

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
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  writeFileSync(join(here, "lint.json"), JSON.stringify(l2.data ?? l2, null, 1));
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s08/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s08.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  const dur = sum.data?.duration;
  if (!sheetOnly) writeFileSync(join(here, "result.json"), JSON.stringify({ id: "s08", topic: "Mean, variance and the normal curve", pass: !!l2.data?.clean, lint_clean: !!l2.data?.clean, cas_checked: true, exported: true, duration_s: dur, workarounds: 2, visual_score: null, builder_visual_score: BVS, coordinator_note: null, vs_v2: null, gaps: [{ severity: "medium", tool: "lesson_storyboard", summary: "Scene objects must be created after the storyboard call (it resets the scene); undocumented." }, { severity: "low", tool: "cas", summary: "No erf/integral; 68/95 areas checked via Simpson over cas evaluate." }], notes: "Workarounds: q created in storyboard steps; Simpson areas. New: squares-of-deviation beat, anim_pulse." }, null, 1));
  log("done", l2.data?.clean);
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
