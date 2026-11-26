// s08: Mean, variance and the normal curve (dot plot, deviations, bell curve with sigma bands), only lemma-mcp tool calls.
//   node projects/eval/s08/build.mjs [--sheet-only]
import { copyFileSync, writeFileSync, existsSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s08");
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { dot: "#58c4dd", mean: "#ffd166", neg: "#ef5350", pos: "#81c784", sq: "#ff8a65", s1: "#58c4dd", s2: "#ba68c8", muted: "#c9ced6" };
const DATA = [2, 4, 4, 4, 5, 5, 7, 9];
const PDF = "exp(-(x-5)^2/8)/(2*sqrt(2*pi))";

try {
  // ---- orientation, as a user's assistant would
  const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Mean, variance and the normal curve", length: "45", audience: "secondary school" } });
  log(`make_lesson prompt: ${p.messages.map((m) => m.content.text).join("").length} chars`);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log(`read ${u}: ${r.contents.map((x) => x.text).join("").length} chars`); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---- CAS checks
  const cas = (args) => call("cas", args);
  const isTrue = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  assert.equal(await ev("2+4+4+4+5+5+7+9"), 40);
  assert.equal(await ev("40/8"), 5);
  const devs = DATA.map((x) => x - 5);
  for (const [i, x] of DATA.entries()) assert.equal(await ev(`${x}-5`), devs[i]);
  assert.equal(await ev("(2-5)+(4-5)+(4-5)+(4-5)+(5-5)+(5-5)+(7-5)+(9-5)"), 0);
  const sqs = devs.map((d) => d * d);
  for (const [i, d] of devs.entries()) assert.equal(await ev(`(${d})^2`), sqs[i]);
  assert.equal(await ev("9+1+1+1+0+0+4+16"), 32);
  assert.equal(await ev("32/8"), 4);
  assert.equal(await ev("sqrt(4)"), 2);
  assert.equal(await ev("5-2"), 3); assert.equal(await ev("5+2"), 7); assert.equal(await ev("5-2*2"), 1); assert.equal(await ev("5+2*2"), 9);
  // the curve: peak 1/(2 sqrt(2 pi)) ~ 0.1995 at x=5, and the closed form equals the standard form with mu=5, sigma=2
  assert.ok(near(await ev(PDF, { x: 5 }), 0.19947114, 1e-7));
  assert.ok(isTrue(await cas({ op: "equivalent", expr: PDF, other: "1/(2*sqrt(2*pi))*exp(-((x-5)/2)^2/2)" })));
  // area within mu +- k sigma by Simpson's rule on the CAS-evaluated pdf (the CAS has no erf)
  const simpson = async (a, b, n = 40) => { const h = (b - a) / n; let s = 0; for (let i = 0; i <= n; i++) s += (i === 0 || i === n ? 1 : i % 2 ? 4 : 2) * (await ev(PDF, { x: a + i * h })); return (s * h) / 3; };
  const a1 = await simpson(3, 7), a2 = await simpson(1, 9);
  log(`area mu+-sigma = ${a1.toFixed(4)}, mu+-2sigma = ${a2.toFixed(4)}`);
  assert.ok(near(a1, 0.6827, 5e-4) && near(a2, 0.9545, 5e-4));

  // ---- scene
  await call("scene_new", {});
  await call("scene_settings", { title: "Mean, variance and the normal curve" });
  await call("text_title", { id: "ttl", text: "Mean, variance and the normal curve", size: 36 });
  const tm = (id, tex, at, size = 40, color, extra = {}) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}), ...extra });
  const R = [100, 110, 1080, 320];
  await call("layout_axes", { id: "dp", x_range: [0, 10, 1], y_range: [0, 4, 1], rect: R });
  const seen = {}; const dots = [];
  DATA.forEach((x, i) => { const k = (seen[x] = (seen[x] ?? 0) + 1); dots.push({ id: `d${i}`, x, y: k - 0.5 }); });
  for (const d of dots) await call("shape_point", { id: d.id, space: "dp", at: [d.x, d.y], radius: 15, style: { color: HEX.dot, fill: HEX.dot, fill_opacity: 1 } });
  await call("graph_vline", { id: "meanL", on: "dp", x: 5, style: { color: HEX.mean, width: 3, dash: [8, 6] } });
  await tm("meanT", "\\mu = 5", [640, 108], 34, HEX.mean);
  await tm("eqMean", `\\color{${HEX.mean}}{\\mu} = \\frac{2+4+4+4+5+5+7+9}{8} = \\frac{40}{8} = \\color{${HEX.mean}}{5}`, [640, 545], 52);
  for (const d of dots) if (d.x !== 5) await call("shape_arrow", { id: `a${d.id}`, space: "dp", from: [d.x, d.y], to: [5, d.y], style: { color: d.x < 5 ? HEX.neg : HEX.pos, width: 4 } });
  await tm("eqDev", `x - \\mu:\\ \\color{${HEX.neg}}{-3,\\,-1,\\,-1,\\,-1,}\\ 0,\\,0,\\ \\color{${HEX.pos}}{2,\\,4} \\qquad \\text{sum} = 0`, [640, 545], 46);
  await tm("eqVar", `\\sigma^2 = \\frac{9+1+1+1+0+0+4+16}{8} = \\frac{32}{8} = \\color{${HEX.sq}}{4}`, [640, 540], 46);
  await tm("eqSig", `\\sigma = \\sqrt{4} = \\color{${HEX.sq}}{2}`, [640, 598], 42);

  await call("layout_axes", { id: "bell", x_range: [0, 10, 1], y_range: [0, 0.25, 0.05], rect: R });
  await call("graph_function", { id: "bellG", on: "bell", expr: PDF, style: { color: HEX.dot, width: 6 } });
  await call("graph_vline", { id: "bm", on: "bell", x: 5, y_range: [0, 0.2], style: { color: HEX.mean, width: 3, dash: [8, 6] } });
  await call("graph_area", { id: "ar2", graph: "bellG", from: 1, to: 9, samples: 120, style: { fill: HEX.s2, fill_opacity: 0.35, color: HEX.s2, width: 0 } });
  await call("graph_area", { id: "ar1", graph: "bellG", from: 3, to: 7, samples: 120, style: { fill: HEX.s1, fill_opacity: 0.45, color: HEX.s1, width: 0 } });
  for (const [x, nm] of [[3, "v3"], [7, "v7"]]) await call("graph_vline", { id: nm, on: "bell", x, y_range: [0, 0.13], style: { color: HEX.s1, width: 3 } });
  for (const [x, nm] of [[1, "v1"], [9, "v9"]]) await call("graph_vline", { id: nm, on: "bell", x, y_range: [0, 0.06], style: { color: HEX.s2, width: 3 } });
  await tm("bandL1", `\\mu-\\sigma`, [3, 0.235], 30, HEX.s1, { space: "bell" });
  await tm("bandR1", `\\mu+\\sigma`, [7, 0.235], 30, HEX.s1, { space: "bell" });
  await tm("bandL2", `\\mu-2\\sigma`, [1, 0.235], 30, HEX.s2, { space: "bell" });
  await tm("bandR2", `\\mu+2\\sigma`, [9, 0.235], 30, HEX.s2, { space: "bell" });
  await tm("bandM", `\\mu`, [5, 0.235], 30, HEX.mean, { space: "bell" });
  await tm("p68", `\\approx 68\\%`, [5, 0.07], 40, "#ffffff", { space: "bell" });
  await tm("eq68", `\\color{${HEX.s1}}{\\mu \\pm \\sigma}\\ \\text{holds about}\\ \\color{${HEX.s1}}{68\\%}\\ \\text{of the data}`, [640, 545], 46);
  await tm("eq95", `\\color{${HEX.s2}}{\\mu \\pm 2\\sigma}\\ \\text{holds about}\\ \\color{${HEX.s2}}{95\\%}\\ \\text{of the data}`, [640, 625], 46);

  // ---- beats
  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, min_duration) => call("timeline_beat", { id, caption, steps, min_duration });
  await beat("B1", "Eight test scores on a dot plot. The mean is their balance point: 40 ÷ 8 = 5.", [
    fi("ttl", 0), dr("dp", 0.2, 0.8), ...dots.map((d, i) => fi(d.id, 0.8 + i * 0.2, 0.4)),
    dr("meanL", 2.8, 0.7), fi("meanT", 3.2), dr("eqMean", 3.4, 1.6),
  ], 6);
  await beat("B2", "Deviations: how far each score sits from the mean. They add up to zero.", [
    fo("eqMean", 0),
    ...dots.filter((d) => d.x !== 5).map((d, i) => dr(`a${d.id}`, 0.4 + i * 0.25, 0.5)),
    dr("eqDev", 2.2, 1.6),
  ], 5);
  await beat("B3", "Average the squared deviations: variance. Its root is σ.", [
    fo("eqDev", 0), dr("eqVar", 0.5, 1.6), dr("eqSig", 2.4, 1.0),
  ], 6);
  const outs = [...dots.map((d) => d.id), ...dots.filter((d) => d.x !== 5).map((d) => `a${d.id}`), "dp", "meanL", "meanT", "eqVar", "eqSig"];
  await beat("B4", "Real data often forms a bell: the normal curve, centred at μ = 5 with σ = 2.", [
    ...outs.map((o) => fo(o, 0, 0.5)),
    dr("bell", 0.6, 0.8), dr("bellG", 1.2, 1.8), dr("bm", 2.4, 0.6), fi("bandM", 2.6),
  ], 5);
  await beat("B5", "About 68% of the data lies within one σ of the mean.", [
    fi("ar1", 0, 0.8), fi("v3", 0.2), fi("v7", 0.2), fi("bandL1", 0.4), fi("bandR1", 0.4), fi("p68", 0.8), dr("eq68", 0.8, 1.6),
  ], 4);
  await beat("B6", "And about 95% lies within two σ.", [
    fi("ar2", 0, 0.8), fi("v1", 0.2), fi("v9", 0.2), fi("bandL2", 0.4), fi("bandR2", 0.4), dr("eq95", 0.8, 1.6),
  ], 4);

  // ---- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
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
  log(`duration: ${sum.data?.duration}s clean=${l2.data?.clean}`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval_s08" });
    const src = join(root, "web/src/scenes/eval_s08.json");
    copyFileSync(src, join(here, "scene.json"));
    if (existsSync(src)) unlinkSync(src);
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s08.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/s08-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
