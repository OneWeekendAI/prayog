// Taylor series of sin x: a ~60 s lesson built only through prayog-mcp tool calls.
// Usage (repo root, after cargo build -p prayog-mcp --release):
//   node projects/maths/taylor/build.mjs             CAS checks, build, lint loop, contact sheet, save, VTT, MP4
//   node projects/maths/taylor/build.mjs --no-video  skip the MP4
//   node projects/maths/taylor/build.mjs --sheet-only build + contact sheet, no save/export
import { copyFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/maths/taylor");
const argv = process.argv.slice(2);
const wantVideo = !argv.includes("--no-video") && !argv.includes("--sheet-only");
const sheetOnly = argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1500) : JSON.stringify(r).slice(0, 1500) });
  return r;
};

// ---------------------------------------------------------------- maths
const fact = (k) => (k <= 1 ? 1 : k * fact(k - 1));
const ODD = [1, 3, 5, 7, 9, 11, 13, 15];
const TWO_PI = 2 * Math.PI;
// P_n as a CAS/graph expression for a fixed n
const Pn = (n) => ODD.filter((k) => k <= n).map((k, j) => `${j % 2 ? "-" : "+"}x^${k}/${fact(k)}`).join(" ").replace(/^\+/, "");
// P_N with N a live variable: term k fades in as N goes from k-2 to k, so P_N is exactly P_n at odd integers n
const PN = ODD.map((k, j) => {
  const t = `${j % 2 ? "-" : "+"}x^${k}/${fact(k)}`;
  return k === 1 ? t : `${t}*clamp((N-${k})/2+1, 0, 1)`;
}).join(" ").replace(/^\+/, "");
// the same with decimal coefficients, for differentiating in the CAS
const Pc = (n) => ODD.filter((k) => k <= n).map((k, j) => `${j % 2 ? "-" : "+"}${1 / fact(k)}*x^${k}`).join(" ").replace(/^\+/, "");
const Pnum = (n, x) => ODD.filter((k) => k <= n).reduce((s, k, j) => s + (j % 2 ? -1 : 1) * x ** k / fact(k), 0);
// where P_n first leaves sin by more than TOL (search outward from 0)
const TOL = 0.1;
const breakAt = (n) => { for (let x = 0; x <= TWO_PI; x += 0.001) if (Math.abs(Math.sin(x) - Pnum(n, x)) > TOL) return x; return TWO_PI; };
const R = ODD.map(breakAt);
// piecewise-linear R(N) through (n_i, R_i), capped inside the axes
const RN = `min(${R[0].toFixed(4)}${ODD.slice(1).map((k, i) => ` + ${(R[i + 1] - R[i]).toFixed(4)}*clamp((N-${ODD[i]})/2, 0, 1)`).join("")}, 6.2)`;
const HEX = { sin: "#58c4dd", P: "#ffd166", bad: "#ff6b6b", good: "#83e377", muted: "#c9ced6", d: "#ff8a65" };

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  const cas = (args) => call("cas", args);
  const num = async (expr, x) => Number(await cas({ op: "evaluate", expr, vars: { x } }));
  const derivs = ["sin(x)"];
  for (let i = 0; i < 4; i++) derivs.push(String(await cas({ op: "derivative", expr: derivs[i] })));
  log(`derivatives: ${derivs.join(" -> ")}`);
  const expectD = ["sin(x)", "cos(x)", "-sin(x)", "-cos(x)", "sin(x)"];
  for (let i = 0; i < 5; i++) {
    const eq = String(await cas({ op: "equivalent", expr: derivs[i], other: expectD[i] }));
    assert.ok(/true|equivalent|yes/i.test(eq) && !/not/i.test(eq), `d^${i} sin = ${derivs[i]} vs ${expectD[i]}: ${eq}`);
  }
  const at0 = [];
  for (const d of derivs) at0.push(await num(d, 0));
  log(`f^(k)(0): ${at0.join(", ")}`);
  assert.deepEqual(at0.map((v) => Math.round(v) + 0), [0, 1, 0, -1, 0]);
  // the polynomial: derivatives of P_7 at 0 reproduce 0,1,0,-1,0,1,0,-1 (Taylor coefficients are right)
  let p = Pc(7); const pd0 = []; // coefficient form c*x^k (GAPS #1)
  for (let k = 0; k <= 7; k++) { pd0.push(Math.round(await num(p, 0)) + 0); p = String(await cas({ op: "simplify", expr: String(await cas({ op: "derivative", expr: p })) })); } // GAPS #1: simplify each step or the quotient-rule constants overflow
  log(`P_7^(k)(0): ${pd0.join(", ")}`);
  assert.deepEqual(pd0, [0, 1, 0, -1, 0, 1, 0, -1]);
  // the live expression equals P_n at odd n, and P_15 hugs sin on [-2pi, 2pi]
  for (const n of [1, 7, 15]) {
    const eq = String(await cas({ op: "equivalent", expr: PN.replaceAll("N", String(n)), other: Pn(n) }));
    assert.ok(/true|equivalent|yes/i.test(eq) && !/not/i.test(eq), `PN(${n}) != P_${n}: ${eq}`);
  }
  const e1 = Math.abs((await num(Pn(15), 1)) - Math.sin(1)), e2 = Math.abs((await num(Pn(15), TWO_PI)) - Math.sin(TWO_PI));
  log(`|sin - P_15|: ${e1.toExponential(2)} at x=1, ${e2.toFixed(3)} at x=2pi; break-away radius (tol ${TOL}) by n: ${ODD.map((n, i) => `${n}:${R[i].toFixed(2)}`).join(" ")}`);
  assert.ok(e1 < 1e-12 && e2 < 0.2);

  // ============================================================ 2. title + question (storyboard, recap off)
  await call("lesson_storyboard", {
    title: "Taylor series: building sin x from derivatives",
    recap: false,
    beats: [{
      title: "The question",
      caption: "Near 0, can a polynomial imitate sin x? We only get to use its derivatives at 0.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.P}}{P(x)} \\approx \\color{${HEX.sin}}{\\sin x} \\quad\\text{near } x = 0\\,?`, at: [640, 330], size: 60 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  const dl = (k, rhs, v, vid) => `${k}(x) = ${rhs} \\qquad ${k}(0) = \\id{${vid}}{${v}}`;
  await call("text_equation", { id: "der", tex: true, align_on: "=", at: [640, 175], size: 42, line_height: 70, lines: [
    dl("f", "\\sin x", "0", "v0"),
    dl("f'", "\\cos x", "1", "v1"),
    dl("f''", "-\\sin x", "0", "v2"),
    dl("f'''", "-\\cos x", "-1", "v3"),
    dl("f^{(4)}", "\\sin x", "0", "v4"),
  ] });
  await call("text_math", { id: "cyc", tex: "0,\\ 1,\\ 0,\\ -1,\\ 0,\\ 1,\\ 0,\\ -1,\\ \\ldots", at: [640, 560], size: 40, color: HEX.d });

  await call("text_equation", { id: "form", tex: true, align_on: "=", at: [640, 230], size: 52, line_height: 120, lines: [
    `\\color{${HEX.P}}{P_n(x)} = \\sum_{k=0}^{n} \\frac{\\id{coef}{f^{(k)}(0)}}{k!}\\,x^k`,
    `= \\id{t1}{x} - \\id{t3}{\\frac{x^3}{3!}} + \\id{t5}{\\frac{x^5}{5!}} - \\id{t7}{\\frac{x^7}{7!}} + \\cdots`,
  ] });
  await call("text_add", { id: "even", text: "even powers drop out: their coefficients are 0", at: [640, 520], size: 28, style: { color: HEX.muted } });

  await call("var_add", { name: "N", value: 1 });
  // GAPS #2: axes tick labels are decimals (-6.2832 ...), so the axes are in units of pi: u = x/pi, tick 1 = pi
  const inPi = (e) => e.replace(/\bx\b/g, "(pi*x)");
  await call("layout_axes", { id: "ax", x_range: [-2, 2, 0.5], y_range: [-2, 2, 1], rect: [70, 100, 1140, 470] });
  await call("text_math", { id: "axU", tex: "x/\\pi", at: [1235, 345], size: 28, color: HEX.muted });
  await call("graph_function", { id: "sinG", on: "ax", expr: inPi("sin(x)"), style: { color: HEX.sin, width: 5 } });
  await call("graph_function", { id: "PG", on: "ax", expr: inPi(PN), style: { color: HEX.P, width: 4 } });
  // GAPS #3: graph_area between curves is not clipped to the axes, so it shades against a clamped copy of P_n
  await call("graph_function", { id: "PGc", on: "ax", expr: `clamp(${inPi(PN)}, -2, 2)`, helper: true });
  await call("text_math", { id: "sinL", tex: `\\color{${HEX.sin}}{\\sin x}`, at: [1120, 80], size: 36 });
  await call("text_math", { id: "PL", tex: `\\color{${HEX.P}}{P_n(x)}`, at: [980, 80], size: 36 });
  await call("text_value", { id: "nL", template: "n = {2*floor(N/2)+1:.0f}", at: [180, 80], size: 34, style: { color: HEX.P } });
  await call("graph_area", { id: "err", graph: "sinG", other: "PGc", from: -2, to: 2, samples: 200, style: { fill: HEX.bad, fill_opacity: 0.35, color: HEX.bad, width: 0 } });
  await call("graph_vline", { id: "rR", on: "ax", x: `(${RN})/pi`, style: { color: HEX.bad, width: 2, dash: [8, 6] } });
  await call("graph_vline", { id: "rL", on: "ax", x: `-(${RN})/pi`, style: { color: HEX.bad, width: 2, dash: [8, 6] } });
  await call("text_math", { id: "rM", tex: `|\\sin x - P_n(x)| < ${TOL}`, at: [515, 80], size: 30, color: HEX.bad });
  await call("text_value", { id: "rT", template: `for |x| < {${RN}:.2f}`, at: [790, 80], size: 26, style: { color: HEX.bad } });

  await call("text_math", { id: "recap", tex: `\\color{${HEX.sin}}{\\sin x} = \\sum_{k=0}^{\\infty} \\frac{(-1)^k\\,x^{2k+1}}{(2k+1)!} = x - \\frac{x^3}{3!} + \\frac{x^5}{5!} - \\frac{x^7}{7!} + \\cdots`, at: [640, 300], size: 46 });
  await call("text_math", { id: "recap2", tex: "\\text{valid for every real } x \\quad (R = \\infty)", at: [640, 440], size: 34, color: HEX.good });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const hl = (target, parts, at, color = HEX.d, duration = 1.2) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });
  const tw = (to, duration, at, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: "N", to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Differentiate sin again and again, then set x = 0.", [
    fo("q", 0),
    ...[0, 1, 2, 3, 4].map((i) => wr(`der.l${i}`, 0.5 + i * 0.9, 0.9)),
  ], { min_duration: 5.5 });
  await beat("B3", "The values at 0 repeat in a cycle of four: 0, 1, 0, −1.", [
    hl("der.l0", ["v0"], 0), hl("der.l1", ["v1"], 0.4), hl("der.l2", ["v2"], 0.8), hl("der.l3", ["v3"], 1.2), hl("der.l4", ["v4"], 1.6),
    wr("cyc", 1.8, 1.4),
  ], { min_duration: 4.5 });
  await beat("B4", "Match every derivative at 0: divide each value by k! and sum the powers.", [
    ...[0, 1, 2, 3, 4].map((i) => fo(`der.l${i}`, 0)), fo("cyc", 0),
    wr("form.l0", 0.6, 1.8), hl("form.l0", ["coef"], 2.6),
  ], { min_duration: 5 });
  await beat("B5", "Only odd powers survive, with alternating signs.", [
    wr("form.l1", 0, 1.8),
    { tool: "anim_recolor", args: { target: "form.l1", parts: ["t1", "t5"], to: HEX.good, duration: 0.6 }, at: 2.0 },
    { tool: "anim_recolor", args: { target: "form.l1", parts: ["t3", "t7"], to: HEX.bad, duration: 0.6 }, at: 2.4 },
    fi("even", 2.8),
  ], { min_duration: 5 });
  await beat("B6", "Now compare on a graph. P₁ = x is just the tangent line at 0.", [
    fo("form.l0", 0), fo("form.l1", 0), fo("even", 0),
    { tool: "anim_draw", args: { target: "ax", duration: 0.9 }, at: 0.4 }, fi("axU", 1.0),
    { tool: "anim_draw", args: { target: "sinG", duration: 1.2 }, at: 1.0 }, fi("sinL", 1.4),
    { tool: "anim_draw", args: { target: "PG", duration: 1.0 }, at: 2.3 }, fi("PL", 2.6), fi("nL", 2.6),
  ], { min_duration: 5 });
  // grow n through the odd numbers, pausing on each
  const grow = []; let t = 0;
  for (const n of ODD.slice(1, 5)) { grow.push(tw(n, 1.0, t)); t += 1.6; }
  await beat("B7", "Add terms one by one: P₃, P₅, P₇, P₉. Each hugs sin x a little further out.", grow, { min_duration: 6.5 });
  await beat("B8", "Shade the gap between sin x and Pₙ. It stays tiny near 0 and blows up past a break-away point.", [
    fi("err", 0, 0.8), fi("rL", 0.4), fi("rR", 0.4), fi("rM", 0.6), fi("rT", 0.6),
  ], { min_duration: 5.5 });
  const grow2 = []; t = 0;
  for (const n of ODD.slice(5)) { grow2.push(tw(n, 1.2, t)); t += 1.9; }
  await beat("B9", "More terms push the break-away point outward: by P₁₅ it covers all of −2π ≤ x ≤ 2π.", grow2, { min_duration: 6.5 });
  await beat("B10", "The radius of convergence of the sine series is infinite: any x works, if you take enough terms.", [], { min_duration: 5.5 });
  const graphIds = ["ax", "axU", "sinG", "PG", "sinL", "PL", "nL", "err", "rL", "rR", "rM", "rT"];
  await beat("B11", "Recap: sin x is the sum of its Taylor series, built only from derivatives at 0.", [
    ...graphIds.map((id) => fo(id, 0)),
    wr("recap", 0.6, 2.2), fi("recap2", 2.8),
  ], { min_duration: 6 });

  // ============================================================ 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 800)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""} ${JSON.stringify(f2.data?.remaining ?? []).slice(0, 600)}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ============================================================ 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "taylor", as_sample: true });
    copyFileSync(join(root, "web/src/scenes/taylor.json"), join(here, "scene.json"));
    await call("export_vtt", { path: "exports/taylor.vtt" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "1080p", fps: 30, path: "exports/taylor.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/taylor-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
