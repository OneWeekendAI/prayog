// Fourier transform explainer, built only through lemma-mcp tool calls.
// Usage (from the repo root, after `cargo build --release -p lemma-mcp`):
//   node projects/fourier/build.mjs              build, check maths, lint/autofix, save, contact sheet, export 1080p30 MP4
//   node projects/fourier/build.mjs --no-video   same without the MP4
//   node projects/fourier/build.mjs --frames 12,30.5 --no-video   also render single frames to projects/fourier/frames/
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/fourier");
const argv = process.argv.slice(2);
const wantVideo = !argv.includes("--no-video");
const framesArg = argv.includes("--frames") ? argv[argv.indexOf("--frames") + 1].split(",").map(Number) : [];

const c = await connect();
const call = c.call;
const log = (...a) => console.log(...a);

// ---------------------------------------------------------------- palette and constants
const COL = {
  square: "#ff6b6b", k1: "#58c4dd", k3: "#83c167", k5: "#f0ac5f", k7: "#c792ea",
  sum: "#ffd166", muted: "#6b7280", text: "#e8eaed", accent: "#ffd166", com: "#ff6b6b",
};
const PI4 = "1.2732395"; // 4/pi, checked with the CAS below
const ODD = [1, 3, 5, 7, 9, 11, 13, 15];
const MORE = [17, 19, 21, 23, 25, 27, 29, 31, 33, 35, 37, 39];

// a fade-out step for a list of ids, inside a beat
const fadeOut = (ids, at = 0, duration = 0.6) => ids.map((target) => ({ tool: "anim_fade_out", args: { target, duration }, at }));
const fadeIn = (ids, at = 0, duration = 0.6) => ids.map((target) => ({ tool: "anim_fade_in", args: { target, duration }, at }));
// timeline_beat only accepts tier-1 steps, so tier-2 steps (highlight, pulse) are run after the beat,
// at an absolute time computed from the beat's start (see GAPS.md)
const TIER2 = new Set(["anim_highlight", "anim_pulse"]);
const beat = async (id, caption, steps, min_duration) => {
  const t1 = steps.filter((s) => !TIER2.has(s.tool)), t2 = steps.filter((s) => TIER2.has(s.tool));
  const r = await call("timeline_beat", { id, caption, steps: t1, ...(min_duration ? { min_duration } : {}) });
  for (const s of t2) await call(s.tool, { ...s.args, start: r.data.start + (s.at || 0) });
  return r;
};

try {
  // ============================================================ 0. maths checks (CAS)
  // Fourier sine coefficient of the +-1 square wave: b_k = (2/pi) * integral_0^pi sin(kx) dx = (2/pi)(1 - cos(k pi))/k.
  const anti = await call("math_check_steps", { chain: "d/dx (-cos(3*x)/3) = sin(3*x)" });
  log("check antiderivative:", anti.summary);
  const bk = async (k) => Number(await call("cas", { op: "evaluate", expr: "(2/pi)*(1 - cos(k*pi))/k", vars: { k } }));
  for (const k of [1, 2, 3, 4, 5, 7]) {
    const want = k % 2 ? 4 / (Math.PI * k) : 0;
    const got = await bk(k);
    assert.ok(Math.abs(got - want) < 1e-9, `b_${k} = ${got}, expected ${want}`);
  }
  log("check coefficients: b_k = 4/(pi k) for odd k, 0 for even k (k = 1..5, 7)");
  const pi4 = Number(await call("cas", { op: "evaluate", expr: "4/pi", vars: {} }));
  assert.ok(Math.abs(pi4 - Number(PI4)) < 1e-6);
  // partial sum at x = pi/2 tends to 1
  const sum20 = [...ODD, ...MORE].map((k) => `sin(${k}*x)/${k}`).join(" + ");
  const s20 = Number(await call("cas", { op: "evaluate", expr: `(4/pi)*(${sum20})`, vars: { x: Math.PI / 2 } }));
  assert.ok(Math.abs(s20 - 1) < 0.04, `20-term sum at pi/2 = ${s20}`);
  log(`check partial sum: 20 terms at x = pi/2 gives ${s20.toFixed(4)} (target 1)`);
  // winding centre of mass of g(t) = 1 + cos(3t) over t in [0, 4 pi], wound at frequency f:
  //   X(f) = (1/T) integral g(t) cos(f t) dt, closed form below (u = f - 3 shifted by 1e-4 to avoid 0/0 at the match)
  const T = "12.566371";
  const X = (f) => `(1/${T})*(sin(${f}*${T})/${f} + 0.5*(sin((${f}-2.9999)*${T})/(${f}-2.9999) + sin((${f}+3)*${T})/(${f}+3)))`;
  const Y = (f) => `-(1/${T})*((1-cos(${f}*${T}))/${f} + 0.5*((1-cos((${f}-2.9999)*${T}))/(${f}-2.9999) + (1-cos((${f}+3)*${T}))/(${f}+3)))`;
  const x3 = Number(await call("cas", { op: "evaluate", expr: X("f"), vars: { f: 3 } }));
  const x2 = Number(await call("cas", { op: "evaluate", expr: X("f"), vars: { f: 2 } }));
  const y3 = Number(await call("cas", { op: "evaluate", expr: Y("f"), vars: { f: 3 } }));
  assert.ok(Math.abs(x3 - 0.5) < 0.01 && Math.abs(y3) < 0.01 && Math.abs(x2) < 0.1, `X(3)=${x3} Y(3)=${y3} X(2)=${x2}`);
  // independent numeric check of the closed form (midpoint rule)
  for (const f of [1.3, 2, 2.7, 3, 3.6]) {
    let acc = 0; const n = 20000, TT = 4 * Math.PI;
    for (let i = 0; i < n; i++) { const t = (i + 0.5) * TT / n; acc += (1 + Math.cos(3 * t)) * Math.cos(f * t); }
    const got = Number(await call("cas", { op: "evaluate", expr: X("f"), vars: { f } }));
    assert.ok(Math.abs(got - acc / n) < 2e-3, `X(${f}) closed form ${got} vs numeric ${acc / n}`);
  }
  log(`check winding: centre of mass X(3) = ${x3.toFixed(3)}, X(2) = ${x2.toFixed(3)}; closed form matches numeric integral`);

  // ============================================================ scene
  await call("scene_new", { title: "Fourier transform", aspect: "16:9", background: "#0f1117" });

  // ---- shared frames
  // cv: invisible frame over the whole canvas, 100 px per unit, origin at the centre, y up
  await call("layout_axes", { id: "cv", x_range: [-6.4, 6.4, 1], y_range: [-3.6, 3.6, 1], rect: [0, 0, 1280, 720], show: false });

  // ---- title card
  await call("text_title", { id: "title", text: "Fourier transform", size: 64, at: [640, 300] });
  await call("text_add", { id: "subtitle", text: "building any wave from circles and sines", at: [640, 370], size: 32 });
  await call("style_set", { ids: ["subtitle"], style: { color: COL.k1 } });

  // ---- wave axes (beats 1-3)
  await call("layout_axes", { id: "ax", x_range: [0, 12.6, 1], y_range: [-1.5, 1.5, 0.5], rect: [90, 150, 1100, 400] });
  const P = Math.PI;
  const sqPts = [[0, 0], [0, 1], [P, 1], [P, -1], [2 * P, -1], [2 * P, 1], [3 * P, 1], [3 * P, -1], [4 * P, -1], [4 * P, 0]];
  await call("shape_polyline", { id: "square", points: sqPts, space: "ax", style: { color: COL.square, width: 4 } });
  await call("shape_polyline", { id: "sqref", points: sqPts, space: "ax", style: { color: COL.square, width: 2, opacity: 0.45, dash: "dashed" } });
  await call("text_add", { id: "sq_lbl", text: "square wave", at: [1.57, 1.18], space: "ax", size: 26 });
  await call("style_set", { ids: ["sq_lbl"], style: { color: COL.square } });

  // ---- beat 2: single sines (scaled by 4/pi so they sit on the +-1 square wave)
  const single = [[1, COL.k1, "sin x"], [3, COL.k3, "sin 3x / 3"], [5, COL.k5, "sin 5x / 5"]];
  for (const [k, color, name] of single) {
    await call("graph_function", { id: `s${k}`, on: "ax", expr: `${PI4}*sin(${k}*x)/${k}`, style: { color, width: 3 } });
  }
  await call("text_add", { id: "s1_lbl", text: "sin x", at: [1060, 118], size: 26, align: "left" });
  await call("text_add", { id: "s3_lbl", text: "sin 3x / 3", at: [1060, 118], size: 26, align: "left" });
  await call("text_add", { id: "s5_lbl", text: "sin 5x / 5", at: [1060, 118], size: 26, align: "left" });
  await call("layout_column", { ids: ["s1_lbl", "s3_lbl", "s5_lbl"], at: [1110, 105], gap: 6 });
  for (const [k, color] of single) await call("style_set", { ids: [`s${k}_lbl`], style: { color } });
  await call("text_add", { id: "scale_note", text: "(each scaled by 4/π)", at: [90, 118], size: 22, align: "left" });
  await call("style_set", { ids: ["scale_note"], style: { color: COL.muted } });

  // ---- beat 3: weighted partial sum; weights tween 0 -> 1 one after another
  for (const k of ODD) await call("var_add", { name: `w${k}`, value: 0 });
  await call("var_add", { name: "wm", value: 0 });
  await call("var_add", { name: "nterms", value: 0 });
  const sumY = `${PI4}*(` + ODD.map((k) => `w${k}*sin(${k}*s)/${k}`).join(" + ") + " + wm*(" + MORE.map((k) => `sin(${k}*s)/${k}`).join(" + ") + "))";
  await call("graph_parametric", { id: "psum", on: "ax", x: "s", y: sumY, s_range: [0, 12.566] });
  await call("style_set", { ids: ["psum"], style: { color: COL.sum, width: 4 } });
  await call("text_add", { id: "sum_eq", text: "4/π · ( sin x + sin 3x/3 + sin 5x/5 + sin 7x/7 + … )", at: [640, 100], size: 30 });
  await call("text_value", { id: "terms", template: "terms = {nterms:.0f}", at: [1180, 590], size: 30, align: "right" });
  await call("style_set", { ids: ["terms"], style: { color: COL.sum } });
  await call("text_add", { id: "gibbs", text: "overshoot ≈ 9% stays (Gibbs)", at: [3.3, 1.35], space: "ax", size: 22, align: "left" });
  await call("style_set", { ids: ["gibbs"], style: { color: COL.muted } });

  // ---- beat 4: rotating circles (epicycles) in cv, wave on the right
  await call("var_add", { name: "tt", value: 0 });
  const R = { 1: 4 / P, 3: 4 / (3 * P), 5: 4 / (5 * P), 7: 4 / (7 * P) };
  const r = (k) => R[k].toFixed(5);
  const CX = -3.6, CY = 0.1;
  // centre of circle i (0-based) = base + sum of earlier rotating radii
  const ks = [1, 3, 5, 7];
  const cen = (i) => {
    let x = `${CX}`, y = `${CY}`;
    for (let j = 0; j < i; j++) { x += ` + ${r(ks[j])}*cos(${ks[j]}*tt)`; y += ` + ${r(ks[j])}*sin(${ks[j]}*tt)`; }
    return [x, y];
  };
  const epiIds = [];
  const kcol = { 1: COL.k1, 3: COL.k3, 5: COL.k5, 7: COL.k7 };
  for (let i = 0; i < 4; i++) {
    const k = ks[i];
    await call("shape_circle", { id: `c${k}`, center: cen(i), radius: Number(r(k)), space: "cv", style: { color: kcol[k], width: 2, opacity: 0.75 } });
    await call("shape_segment", { id: `rad${k}`, from: cen(i), to: cen(i + 1), space: "cv", style: { color: kcol[k], width: 3 } });
    epiIds.push(`c${k}`, `rad${k}`);
  }
  const tip = cen(4);
  await call("shape_point", { id: "tip", at: tip, space: "cv", radius: 7 });
  await call("style_set", { ids: ["tip"], style: { color: COL.sum } });
  // wave: x = X0 + 0.5 * s * m, y = height of the tip at time (tt - s*m), s in [0, 1]; m = min(tt, LT) so it grows then scrolls
  const X0 = -0.6, LT = 13;
  const m = `((tt + ${LT} - abs(tt - ${LT}))/2)`;
  const waveY = `${CY} + ` + ks.map((k) => `${r(k)}*sin(${k}*(tt - s*${m}))`).join(" + ");
  await call("graph_parametric", { id: "wave", on: "cv", x: `${X0} + 0.5*s*${m}`, y: waveY, s_range: [0, 1] });
  await call("style_set", { ids: ["wave"], style: { color: COL.sum, width: 4 } });
  await call("shape_segment", { id: "link", from: tip, to: [`${X0}`, tip[1]], space: "cv", style: { color: COL.text, width: 2, opacity: 0.6, dash: "dashed" } });
  await call("shape_point", { id: "wave_head", at: [`${X0}`, tip[1]], space: "cv", radius: 6 });
  await call("style_set", { ids: ["wave_head"], style: { color: COL.sum } });
  await call("shape_segment", { id: "wave_axis", from: [X0, CY], to: [5.9, CY], space: "cv", style: { color: COL.muted, width: 1.5 } });
  await call("text_add", { id: "epi_lbl", text: "4 circles: frequencies 1, 3, 5, 7", at: [-3.6, 2.75], space: "cv", size: 26 });
  await call("text_add", { id: "wave_lbl", text: "the tip's height over time", at: [2.65, 2.75], space: "cv", size: 26 });
  await call("style_set", { ids: ["wave_lbl"], style: { color: COL.sum } });
  const epiAll = [...epiIds, "tip", "wave", "link", "wave_head", "wave_axis", "epi_lbl", "wave_lbl"];

  // ---- beat 5: spectrum. Left: the time signal; right: bars at k with height 4/(pi k)
  await call("layout_axes", { id: "tax", x_range: [0, 6.3, 1], y_range: [-1.5, 1.5, 0.5], rect: [70, 200, 440, 300] });
  await call("shape_polyline", { id: "tsq", points: [[0, 0], [0, 1], [P, 1], [P, -1], [2 * P, -1], [2 * P, 0]], space: "tax", style: { color: COL.square, width: 3 } });
  await call("text_add", { id: "tax_lbl", text: "signal  f(t)", at: [290, 170], size: 26 });
  await call("text_add", { id: "fax_lbl", text: "spectrum  F(ω)", at: [920, 170], size: 26 });
  await call("style_set", { ids: ["fax_lbl"], style: { color: COL.sum } });
  await call("layout_axes", { id: "fax", x_range: [0, 16, 1], y_range: [0, 1.5, 0.5], rect: [640, 200, 560, 300] });
  await call("shape_arrow", { id: "ft_arrow", from: [530, 350], to: [620, 350], style: { color: COL.text, width: 3 } });
  await call("text_add", { id: "ft_word", text: "Fourier", at: [575, 330], size: 20 });
  const barIds = [];
  for (const k of ODD) {
    const h = (4 / (P * k)).toFixed(4);
    await call("shape_polygon", { id: `bar${k}`, points: [[k - 0.35, 0], [k + 0.35, 0], [k + 0.35, Number(h)], [k - 0.35, Number(h)]], space: "fax", style: { color: COL.sum, fill: COL.sum, fill_opacity: 0.55, width: 2 } });
    barIds.push(`bar${k}`);
  }
  const fracs = { 1: "1", 3: "1/3", 5: "1/5", 7: "1/7" };
  const barLbl = [];
  for (const k of [1, 3, 5, 7]) {
    await call("text_add", { id: `bl${k}`, text: fracs[k], at: [k, 4 / (P * k) + 0.1], space: "fax", size: 22 });
    barLbl.push(`bl${k}`);
  }
  await call("text_add", { id: "freq_lbl", text: "frequency k", at: [1200, 560], size: 22, align: "right" });
  await call("text_add", { id: "even_lbl", text: "even k: 0", at: [1200, 230], size: 22, align: "right" });
  await call("style_set", { ids: ["freq_lbl", "even_lbl"], style: { color: COL.muted } });
  const specAll = ["tax", "tsq", "tax_lbl", "fax_lbl", "fax", "ft_arrow", "ft_word", ...barIds, ...barLbl, "freq_lbl", "even_lbl"];

  // ---- beat 6: winding. g(t) = 1 + cos(3t), t in [0, 4 pi], wound at frequency f; 0.9 units per signal unit
  await call("var_add", { name: "f", value: 0.8 });
  const WX = -3.3, WY = 0.15, SC = 0.9;
  await call("shape_circle", { id: "wring", center: [WX, WY], radius: 2 * SC, space: "cv", style: { color: COL.muted, width: 1.5, opacity: 0.6, dash: "dashed" } });
  await call("graph_parametric", { id: "wind", on: "cv", x: `${WX} + ${SC}*(1+cos(3*s))*cos(f*s)`, y: `${WY} - ${SC}*(1+cos(3*s))*sin(f*s)`, s_range: [0, 12.566] });
  await call("style_set", { ids: ["wind"], style: { color: COL.k1, width: 2.5 } });
  await call("shape_point", { id: "wcen", at: [WX, WY], space: "cv", radius: 4 });
  await call("style_set", { ids: ["wcen"], style: { color: COL.muted } });
  await call("shape_arrow", { id: "com_arrow", from: [`${WX}`, `${WY}`], to: [`${WX} + ${SC * 2}*(${X("f")})`, `${WY} + ${SC * 2}*(${Y("f")})`], space: "cv", style: { color: COL.com, width: 3 } });
  await call("shape_point", { id: "com", at: [`${WX} + ${SC}*(${X("f")})`, `${WY} + ${SC}*(${Y("f")})`], space: "cv", radius: 9 });
  await call("style_set", { ids: ["com"], style: { color: COL.com } });
  await call("text_add", { id: "sig_lbl", text: "signal  g(t) = 1 + cos 3t", at: [-3.3, 2.75], space: "cv", size: 26 });
  await call("text_value", { id: "f_lbl", template: "winding frequency f = {f:.2f}", at: [-3.3, -2.45], space: "cv", size: 26 });
  await call("style_set", { ids: ["f_lbl"], style: { color: COL.k1 } });
  await call("text_add", { id: "com_key", text: "● centre of mass of the wound curve", at: [930, 580], size: 22 });
  await call("style_set", { ids: ["com_key"], style: { color: COL.com } });
  // right: X(f) against f (the transform), traced as f grows
  await call("layout_axes", { id: "wax", x_range: [0, 4.5, 1], y_range: [-0.3, 0.6, 0.3], rect: [660, 190, 540, 320] });
  await call("graph_function", { id: "Xf", on: "wax", expr: X("x"), x_range: [0.8, 4.5] });
  await call("graph_trace", { id: "Xtrace", graph: "Xf", x_from: 0.8, x_to: "f" });
  await call("style_set", { ids: ["Xtrace"], style: { color: COL.com, width: 3 } });
  await call("graph_point_on", { id: "Xdot", graph: "Xf", x: "f" });
  await call("style_set", { ids: ["Xdot"], style: { color: COL.com } });
  await call("text_add", { id: "wax_lbl", text: "centre of mass (x) vs f", at: [930, 160], size: 26 });
  await call("text_add", { id: "wax_f", text: "f", at: [1215, 420], size: 24 });
  await call("text_add", { id: "match_lbl", text: "match at f = 3", at: [3, 0.55], space: "wax", size: 24 });
  await call("style_set", { ids: ["wax_lbl", "match_lbl"], style: { color: COL.com } });
  const windAll = ["Xf", "wring", "wind", "wcen", "com_arrow", "com", "sig_lbl", "f_lbl", "com_key", "wax", "Xtrace", "Xdot", "wax_lbl", "wax_f", "match_lbl"];

  // ---- beat 7: recap
  await call("text_add", { id: "formula", text: "F(ω) = ∫ f(t) · e^(−iωt) dt", at: [640, 210], size: 52 });
  await call("style_set", { ids: ["formula"], style: { color: COL.sum } });
  await call("text_list", {
    id: "recap",
    items: ["e^(−iωt): wind the signal around a circle at frequency ω", "∫ … dt: add it all up (its centre of mass)", "|F(ω)| big means ω is in the signal, and by how much"],
    at: [250, 330], size: 28, spacing: 58,
  });

  // ============================================================ timeline (one beat per idea)
  await beat("b0", "Today: how spinning circles and sine waves can build any wave.", [
    { tool: "anim_write", args: { target: "title", duration: 1.2 } },
    { tool: "anim_fade_in", args: { target: "subtitle", duration: 0.8 }, at: 1.2 },
    ...fadeOut(["title", "subtitle"], 4.2),
  ], 5);
  await beat("b1", "A square wave: flat tops, sudden jumps, sharp corners.", [
    { tool: "anim_draw", args: { target: "ax", duration: 1 } },
    { tool: "anim_draw", args: { target: "square", duration: 2, ease: "linear" }, at: 0.8 },
    { tool: "anim_fade_in", args: { target: "sq_lbl" }, at: 2.5 },
  ], 4.5);
  await beat("b1b", "Can smooth, round sine waves add up to something this sharp?", [
    { tool: "anim_highlight", args: { target: "square", duration: 1.4 }, at: 0.5 },
  ], 4.5);
  await beat("b2", "Ingredients: sines at odd frequencies 1, 3, 5, each shrunk by its frequency.", [
    ...fadeOut(["square", "sq_lbl"], 0),
    { tool: "anim_fade_in", args: { target: "sqref" }, at: 0.2 },
    { tool: "anim_fade_in", args: { target: "scale_note" }, at: 0.2 },
    { tool: "anim_draw", args: { target: "s1", duration: 1.4 }, at: 0.6 },
    { tool: "anim_fade_in", args: { target: "s1_lbl" }, at: 0.9 },
    { tool: "anim_draw", args: { target: "s3", duration: 1.4 }, at: 2.4 },
    { tool: "anim_fade_in", args: { target: "s3_lbl" }, at: 2.7 },
    { tool: "anim_draw", args: { target: "s5", duration: 1.4 }, at: 4.2 },
    { tool: "anim_fade_in", args: { target: "s5_lbl" }, at: 4.5 },
  ], 7);
  // beat 3: weights one after another
  const wSteps = [];
  let at = 1.4;
  for (const k of ODD) {
    const dur = k <= 5 ? 1.5 : 0.9;
    wSteps.push({ tool: "anim_tween_var", args: { var: `w${k}`, from: 0, to: 1, duration: dur }, at });
    wSteps.push({ tool: "anim_tween_var", args: { var: "nterms", from: (k - 1) / 2, to: (k + 1) / 2, duration: dur, ease: "linear" }, at });
    at += dur + (k <= 5 ? 0.5 : 0.2);
  }
  await beat("b3", "Now add them, one term at a time. Watch the corners sharpen.", [
    ...fadeOut(["s1", "s3", "s5", "s1_lbl", "s3_lbl", "s5_lbl", "scale_note"], 0),
    { tool: "anim_write", args: { target: "sum_eq", duration: 1.2 }, at: 0.2 },
    { tool: "anim_fade_in", args: { target: "psum", duration: 0.4 }, at: 0.8 },
    { tool: "anim_fade_in", args: { target: "terms", duration: 0.4 }, at: 0.8 },
    ...wSteps,
  ]);
  await beat("b3b", "With 20 terms the wave is almost square. Only a small overshoot at each jump remains.", [
    { tool: "anim_tween_var", args: { var: "wm", from: 0, to: 1, duration: 2.5 }, at: 0.3 },
    { tool: "anim_tween_var", args: { var: "nterms", from: 8, to: 20, duration: 2.5, ease: "linear" }, at: 0.3 },
    { tool: "anim_fade_in", args: { target: "gibbs" }, at: 3.2 },
  ], 6);
  await beat("b4", "Each sine is a spinning circle: frequency k means k turns per cycle.", [
    ...fadeOut(["ax", "sqref", "psum", "sum_eq", "terms", "gibbs"], 0),
    { tool: "anim_draw", args: { target: "c1", duration: 0.8 }, at: 0.6 },
    { tool: "anim_draw", args: { target: "rad1", duration: 0.5 }, at: 0.9 },
    { tool: "anim_draw", args: { target: "c3", duration: 0.6 }, at: 1.4 },
    { tool: "anim_draw", args: { target: "rad3", duration: 0.4 }, at: 1.6 },
    { tool: "anim_draw", args: { target: "c5", duration: 0.6 }, at: 2.0 },
    { tool: "anim_draw", args: { target: "rad5", duration: 0.4 }, at: 2.2 },
    { tool: "anim_draw", args: { target: "c7", duration: 0.6 }, at: 2.6 },
    { tool: "anim_draw", args: { target: "rad7", duration: 0.4 }, at: 2.8 },
    { tool: "anim_fade_in", args: { target: "tip" }, at: 3.2 },
    { tool: "anim_fade_in", args: { target: "epi_lbl" }, at: 1.0 },
  ], 6.5);
  await beat("b4b", "Stack them tip to tail and spin: the tip's height over time is our wave.", [
    { tool: "anim_draw", args: { target: "wave_axis", duration: 0.6 } },
    { tool: "anim_fade_in", args: { target: "link", duration: 0.4 } },
    { tool: "anim_fade_in", args: { target: "wave_head", duration: 0.4 } },
    { tool: "anim_fade_in", args: { target: "wave", duration: 0.4 } },
    { tool: "anim_fade_in", args: { target: "wave_lbl" }, at: 0.3 },
    { tool: "anim_tween_var", args: { var: "tt", from: 0, to: 25.13, duration: 13, ease: "linear" }, at: 0.6 },
  ]);
  await beat("b5", "Our recipe was a list: which frequencies, and how much of each.", [
    ...fadeOut(epiAll, 0),
    { tool: "anim_draw", args: { target: "tax", duration: 0.8 }, at: 0.6 },
    { tool: "anim_draw", args: { target: "tsq", duration: 1.2 }, at: 1.0 },
    { tool: "anim_fade_in", args: { target: "tax_lbl" }, at: 1.0 },
    { tool: "anim_draw", args: { target: "ft_arrow", duration: 0.6 }, at: 2.2 },
    { tool: "anim_fade_in", args: { target: "ft_word" }, at: 2.4 },
    { tool: "anim_draw", args: { target: "fax", duration: 0.8 }, at: 2.6 },
    { tool: "anim_fade_in", args: { target: "fax_lbl" }, at: 2.8 },
    { tool: "anim_fade_in", args: { target: "freq_lbl" }, at: 2.8 },
    ...barIds.map((id, i) => ({ tool: "anim_draw", args: { target: id, duration: 0.5 }, at: 3.4 + i * 0.3 })),
  ], 6.5);
  await beat("b5b", "That list is the Fourier transform: odd frequencies only, heights 4/(πk).", [
    ...barLbl.map((id, i) => ({ tool: "anim_fade_in", args: { target: id }, at: 0.3 + i * 0.3 })),
    { tool: "anim_fade_in", args: { target: "even_lbl" }, at: 1.8 },
    { tool: "anim_highlight", args: { target: "bar1", duration: 1.2 }, at: 2.4 },
  ], 6);
  await beat("b6", "For any signal: wind it around a circle at a test frequency f.", [
    ...fadeOut(specAll, 0),
    { tool: "anim_fade_in", args: { target: "sig_lbl" }, at: 0.6 },
    { tool: "anim_draw", args: { target: "wring", duration: 0.8 }, at: 0.6 },
    { tool: "anim_draw", args: { target: "wind", duration: 2.5 }, at: 1.0 },
    { tool: "anim_fade_in", args: { target: "wcen" }, at: 1.0 },
    { tool: "anim_fade_in", args: { target: "f_lbl" }, at: 1.4 },
    { tool: "anim_fade_in", args: { target: "com" }, at: 3.6 },
    { tool: "anim_fade_in", args: { target: "com_arrow" }, at: 3.6 },
    { tool: "anim_fade_in", args: { target: "com_key" }, at: 3.6 },
  ], 6.5);
  await beat("b6b", "Off the beat, the loops spread out evenly: the centre of mass stays central.", [
    { tool: "anim_draw", args: { target: "wax", duration: 0.8 } },
    { tool: "anim_fade_in", args: { target: "wax_lbl" } },
    { tool: "anim_fade_in", args: { target: "wax_f" } },
    { tool: "anim_fade_in", args: { target: "Xtrace", duration: 0.3 }, at: 0.5 },
    { tool: "anim_fade_in", args: { target: "Xdot", duration: 0.3 }, at: 0.5 },
    { tool: "anim_tween_var", args: { var: "f", from: 0.8, to: 2.6, duration: 5.5, ease: "linear" }, at: 0.6 },
  ]);
  await beat("b6c", "At f = 3, the signal's own frequency, the bulges line up: the centre jumps.", [
    { tool: "anim_tween_var", args: { var: "f", from: 2.6, to: 3, duration: 2.5 } },
    { tool: "anim_fade_in", args: { target: "match_lbl" }, at: 2.5 },
    { tool: "anim_pulse", args: { target: "com", duration: 0.8 }, at: 2.7 },
  ], 6.5);
  await beat("b6d", "Past 3 it falls back. That spike is what the Fourier transform reports.", [
    { tool: "anim_tween_var", args: { var: "f", from: 3, to: 4.4, duration: 4, ease: "linear" } },
    // the hidden source graph of the trace; it coincides with the finished trace, so showing it is harmless (lint wants it shown)
    { tool: "anim_fade_in", args: { target: "Xf", duration: 0.3 }, at: 4.1 },
  ]);
  await beat("b7", "Recap: any wave is a sum of sines, or of spinning circles.", [
    ...fadeOut(windAll, 0),
    { tool: "anim_write", args: { target: "formula", duration: 1.5 }, at: 0.6 },
    { tool: "anim_fade_in", args: { target: "recap_i0" }, at: 2.4 },
    { tool: "anim_fade_in", args: { target: "recap_i1" }, at: 3.4 },
    { tool: "anim_fade_in", args: { target: "recap_i2" }, at: 4.4 },
  ], 6);
  await beat("b7b", "The Fourier transform measures how much of each frequency is in it.", [
    { tool: "anim_highlight", args: { target: "formula", duration: 1.4 }, at: 0.5 },
  ], 5);

  // ============================================================ quality: lint + autofix until clean
  for (let i = 0; i < 4; i++) {
    const lint = await call("lint_scene", {});
    if (lint.data.clean) { log(`lint: clean${i ? ` after ${i} autofix pass(es)` : ""}`); break; }
    log(`lint: ${lint.data.issues.length} issue(s): ${lint.data.issues.map((x) => x.message || JSON.stringify(x)).join(" | ").slice(0, 800)}`);
    const fix = await call("lesson_autofix", {});
    log(`autofix: ${fix.summary}`);
    if (i === 3) throw new Error("lint is not clean after 3 autofix passes");
  }
  const v = await c.raw("validate_scene", {});
  log(`validate: ${c.text(v)}`);
  const summary = await call("scene_summary", {});
  const duration = summary.data.duration;
  log(`duration: ${duration}s`);

  // ============================================================ save + outputs
  await call("scene_save", { name: "fourier" });
  copyFileSync(join(root, "web/src/scenes/fourier.json"), join(here, "scene.json"));
  await call("export_contact_sheet", { frames: 24, width: 2400, path: "projects/fourier/contact-sheet.png" });
  if (framesArg.length) {
    mkdirSync(join(here, "frames"), { recursive: true });
    for (const t of framesArg) await call("export_png", { t, width: 1280, path: `projects/fourier/frames/t${t}.png` });
  }
  await call("export_vtt", { path: "exports/fourier.vtt" });
  if (wantVideo) {
    const vid = await call("export_video", { format: "mp4", preset: "1080p", fps: 30, path: "exports/fourier.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${(vid.size_bytes / 1048576).toFixed(1)} MB in ${vid.elapsed_s}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  process.exitCode = 1;
} finally {
  c.close();
}
