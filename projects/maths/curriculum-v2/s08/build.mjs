// v2 s08: Mean, variance and the normal curve (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s08");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1500) });
  return r;
};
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
    beats: [{
      caption: "How do we describe a whole set of numbers? With a centre, $\\mu$, and a spread, $\\sigma$.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\mu,\\ \\sigma^2,\\ \\text{bell curve}`, at: [640, 320], size: 90 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- scene objects
  const tm = (id, tex, at, size = 40, color, extra = {}) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}), ...extra });
  const R = [90, 70, 1100, 340];
  await call("layout_axes", { id: "dp", x_range: [0, 10, 1], y_range: [0, 3.5, 1], rect: R });
  const seen = {}; const dots = [];
  DATA.forEach((x, i) => { const k2 = (seen[x] = (seen[x] ?? 0) + 1); dots.push({ id: `d${i}`, x, y: k2 - 0.5 }); });
  for (const d of dots) await call("shape_point", { id: d.id, space: "dp", at: [d.x, d.y], radius: 22, style: { color: HEX.dot, fill: HEX.dot, fill_opacity: 1 } });
  await call("graph_vline", { id: "meanL", on: "dp", x: 5, style: { color: HEX.mean, width: 4, dash: [8, 6] } });
  await tm("meanT", "\\mu = 5", [640, 62], 38, HEX.mean);
  await tm("eqMean", `\\color{${HEX.mean}}{\\mu} = \\frac{2+4+4+4+5+5+7+9}{8} = \\frac{40}{8} = \\color{${HEX.mean}}{5}`, [640, 560], 56);
  for (const d of dots) if (d.x !== 5) await call("shape_arrow", { id: `a${d.id}`, space: "dp", from: [d.x, d.y], to: [5, d.y], style: { color: d.x < 5 ? HEX.neg : HEX.pos, width: 5 } });
  await tm("eqDev", `x - \\mu:\\ \\color{${HEX.neg}}{-3,\\,-1,\\,-1,\\,-1,}\\ 0,\\,0,\\ \\color{${HEX.pos}}{2,\\,4} \\qquad \\text{sum} = 0`, [640, 560], 52);
  await tm("eqVar", `\\sigma^2 = \\frac{9+1+1+1+0+0+4+16}{8} = \\frac{32}{8} = \\color{${HEX.sq}}{4}`, [640, 520], 50);
  await tm("eqSig", `\\sigma = \\sqrt{4} = \\color{${HEX.sq}}{2}`, [640, 600], 50);

  await call("layout_axes", { id: "bell", x_range: [0, 10, 1], y_range: [0, 0.25, 0.05], rect: R });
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
  await tm("p68", `\\approx 68\\%`, [5, 0.07], 48, "#ffffff", { space: "bell" });
  await tm("eq68", `\\color{${HEX.s1}}{\\mu \\pm \\sigma}\\ \\text{holds about}\\ \\color{${HEX.s1}}{68\\%}`, [640, 535], 50);
  await tm("eq95", `\\color{${HEX.s2}}{\\mu \\pm 2\\sigma}\\ \\text{holds about}\\ \\color{${HEX.s2}}{95\\%}`, [640, 605], 50);

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "Eight test scores on a dot plot. The mean is the balance point: $40 \\div 8 = 5$.", [
    fo("q", 0, 0.4), dr("dp", 0.2, 0.8), ...dots.map((d, i) => fi(d.id, 0.8 + i * 0.2, 0.4)),
    dr("meanL", 2.8, 0.7), fi("meanT", 3.2), wr("eqMean", 3.4, 1.6),
  ], { min_duration: 6 });
  await beat("B2", "Deviations: how far each score sits from the mean, $x-\\mu$. They add up to zero.", [
    fo("eqMean", 0), ...dots.filter((d) => d.x !== 5).map((d, i) => dr(`a${d.id}`, 0.4 + i * 0.25, 0.5)), wr("eqDev", 2.2, 1.6),
  ], { min_duration: 5 });
  await beat("B3", "Average the squared deviations to get the variance $\\sigma^2=4$. Its root is $\\sigma=2$.", [
    fo("eqDev", 0), wr("eqVar", 0.5, 1.6), wr("eqSig", 2.4, 1.0),
  ], { min_duration: 6 });
  const outs = [...dots.map((d) => d.id), ...dots.filter((d) => d.x !== 5).map((d) => `a${d.id}`), "dp", "meanL", "meanT", "eqVar", "eqSig"];
  await beat("B4", "Real data often forms a bell, the normal curve, centred at $\\mu=5$ with $\\sigma=2$.", [
    ...outs.map((o) => fo(o, 0, 0.5)), dr("bell", 0.6, 0.8), dr("bellG", 1.2, 1.8), dr("bm", 2.4, 0.6), fi("bandM", 2.6),
  ], { min_duration: 5 });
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

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/s08/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s08.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done", l2.data?.clean);
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
