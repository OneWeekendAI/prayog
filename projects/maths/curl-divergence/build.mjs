// Curl and divergence: an intuition-first ~70 s lesson built only through prayog-mcp tool calls.
// Usage (repo root, after cargo build -p prayog-mcp --release):
//   node projects/maths/curl-divergence/build.mjs              CAS checks, build, lint loop, contact sheet, save, VTT, MP4
//   node projects/maths/curl-divergence/build.mjs --no-video   skip the MP4
//   node projects/maths/curl-divergence/build.mjs --sheet-only build + contact sheet, no save/export
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/maths/curl-divergence");
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const wantVideo = !argv.includes("--no-video") && !sheetOnly;
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args: JSON.stringify(args).slice(0, 600), r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};

// ---------------------------------------------------------------- the fields (all linear: F = (a x + b y + e, c x + d y + f))
const FIELDS = {
  spiral:  { a: 1, b: -1, c: 1, d: 1, e: 0, f: 0, P: "x - y", Q: "x + y", div: 2, curl: 2 },
  source:  { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0, P: "x", Q: "y", div: 2, curl: 0 },
  sink:    { a: -1, b: 0, c: 0, d: -1, e: 0, f: 0, P: "-x", Q: "-y", div: -2, curl: 0 },
  uniform: { a: 0, b: 0, c: 0, d: 0, e: 1.4, f: 0, P: "1.4", Q: "0", div: 0, curl: 0 },
  whirl:   { a: 0, b: -1, c: 1, d: 0, e: 0, f: 0, P: "-y", Q: "x", div: 0, curl: 2 },
  shear:   { a: 0, b: 1, c: 0, d: 0, e: 0, f: 0, P: "y", Q: "0", div: 0, curl: -1 },
};
const HEX = { field: "#58c4dd", dye: "#ffd166", out: "#83e377", in: "#ff6b6b", spin: "#c792ea", muted: "#c9ced6", white: "#ffffff" };
const RATE = 0.85;       // flow-time units per second of video
const CPS = 15;          // caption pace used to size beats (retimed to 17 later)
const golden = 2.399963;
const frac = (v) => v - Math.floor(v);
const f3 = (v) => (Math.abs(v) < 1e-9 ? "0" : String(+v.toFixed(4)));

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks (the numbers the lesson relies on)
  const cas = (args) => call("cas", args);
  const ok = (r) => /true|equivalent/i.test(JSON.stringify(r)) && !/false|not equivalent/i.test(JSON.stringify(r));
  const num = async (expr) => Number(await cas({ op: "evaluate", expr, vars: { x: 0.37, y: -1.21 } }));
  for (const [name, F] of Object.entries(FIELDS)) {
    const Px = String(await cas({ op: "derivative", expr: `${F.P} + 0*x*y`, var: "x" }));
    const Qy = String(await cas({ op: "derivative", expr: `${F.Q} + 0*x*y`, var: "y" }));
    const Qx = String(await cas({ op: "derivative", expr: `${F.Q} + 0*x*y`, var: "x" }));
    const Py = String(await cas({ op: "derivative", expr: `${F.P} + 0*x*y`, var: "y" }));
    const div = await num(`(${Px}) + (${Qy})`), curl = await num(`(${Qx}) - (${Py})`);
    log(`cas ${name}: div = ${div}, curl = ${curl}`);
    assert.equal(Math.round(div * 1e9) / 1e9, F.div, `${name} div`);
    assert.equal(Math.round(curl * 1e9) / 1e9, F.curl, `${name} curl`);
  }
  // the particle paths really follow the flow: d/ds of the path equals F at the path point
  const flowChecks = [
    ["spiral x", "0.3*exp(s)*cos(0.7+s)", "0.3*exp(s)*cos(0.7+s) - 0.3*exp(s)*sin(0.7+s)"],
    ["spiral y", "0.3*exp(s)*sin(0.7+s)", "0.3*exp(s)*cos(0.7+s) + 0.3*exp(s)*sin(0.7+s)"],
    ["whirl x", "2*cos(0.7+s)", "-2*sin(0.7+s)"],
    ["whirl y", "2*sin(0.7+s)", "2*cos(0.7+s)"],
    ["source x", "0.3*exp(s)*cos(0.7)", "0.3*exp(s)*cos(0.7)"],
    ["sink x", "3*exp(-s)*cos(0.7)", "-3*exp(-s)*cos(0.7)"],
    ["shear x", "1.5 + 0.8*s", "0.8"],
  ];
  for (const [label, path, F] of flowChecks) {
    const d = String(await cas({ op: "derivative", expr: path, var: "s" }));
    const eq = await cas({ op: "equivalent", expr: d, other: F });
    assert.ok(ok(eq), `flow ${label}: ${d} vs ${F}: ${JSON.stringify(eq)}`);
  }
  log(`cas flow paths: ${flowChecks.length} ok; paddle wheel turns at curl/2 rad per unit time`);

  // ============================================================ 2. scene + coordinate frame
  await call("scene_new", { title: "Curl and divergence", aspect: "16:9", audience: "university" });
  await call("scene_settings", { audience: "university" });
  // 110 px per unit both ways; the field fills the frame above the caption band
  await call("layout_axes", { id: "ax", x_range: [-5.5, 5.5, 1], y_range: [-2.75, 2.75, 1], rect: [35, 28, 1210, 605], show: false });
  for (const [k, v] of Object.entries({ fa: 1, fb: -1, fc: 1, fd: 1, fe: 0, ff: 0, tc: 0, wa: 0, wx: 2.6, wy: 0.9, wr: 0.42 })) await call("var_add", { name: k, value: v });

  // ---- the vector field: one arrow per grid point, endpoints are expressions of the field variables (GAPS: no vector-field tool)
  const arrowIds = [];
  const XS = [-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5], YS = [-2.25, -1.35, -0.45, 0.45, 1.35, 2.25];
  for (const X of XS) for (const Y of YS) {
    const P = `(fa*${X} + fb*${Y} + fe)`, Q = `(fc*${X} + fd*${Y} + ff)`;
    const k = `0.32/(sqrt(${P}^2 + ${Q}^2) + 1)`;
    const id = `fa_${arrowIds.length}`;
    await call("shape_arrow", { id, space: "ax", from: [`${X} - ${P}*${k}`, `${Y} - ${Q}*${k}`], to: [`${X} + ${P}*${k}`, `${Y} + ${Q}*${k}`], style: { color: HEX.field, width: 3, opacity: 0.75 } });
    arrowIds.push(id);
  }
  await call("group_create", { id: "field", ids: arrowIds });

  // ---- dye particles: exact flow lines with a wrap-around (mod) so the flow never runs dry
  const XB = 5.75, YB = 2.85; // particles live inside |x| <= XB, |y| <= YB
  const exitR = (th) => Math.min(XB / Math.max(Math.abs(Math.cos(th)), 1e-6), YB / Math.max(Math.abs(Math.sin(th)), 1e-6));
  const dots = async (gid, n, fn, color = HEX.dye) => {
    const ids = [];
    for (let i = 0; i < n; i++) {
      const [px, py] = fn(i);
      const id = `${gid}_${i}`;
      await call("shape_point", { id, space: "ax", at: [px, py], radius: 5, style: { color } });
      ids.push(id);
    }
    await call("group_create", { id: gid, ids });
  };
  const R0 = 0.4;
  // source: r = r0 e^s along fixed rays
  await dots("dSrc", 44, (i) => { const th = i * golden, T = Math.log(exitR(th) / R0), ph = frac(i * 0.4142 + 0.13) * T; return [`${f3(R0 * Math.cos(th))}*exp(mod(tc + ${f3(ph)}, ${f3(T)}))`, `${f3(R0 * Math.sin(th))}*exp(mod(tc + ${f3(ph)}, ${f3(T)}))`]; });
  // sink: r = R e^-s, entering at the frame edge and piling in at the centre
  await dots("dSnk", 44, (i) => { const th = i * golden + 0.3, R = exitR(th), T = Math.log(R / R0), ph = frac(i * 0.4142 + 0.13) * T; return [`${f3(R * Math.cos(th))}*exp(-mod(tc + ${f3(ph)}, ${f3(T)}))`, `${f3(R * Math.sin(th))}*exp(-mod(tc + ${f3(ph)}, ${f3(T)}))`]; });
  // uniform breeze: x = x0 + 1.4 s (wrapped)
  await dots("dUni", 36, (i) => { const y0 = -2.6 + (i % 9) * 0.65, x0 = frac(i * 0.618 + Math.floor(i / 9) * 0.25) * 2 * XB; return [`-${XB} + mod(${f3(x0)} + 1.4*tc, ${2 * XB})`, `${f3(y0)}`]; });
  // whirlpool: rigid rotation
  await dots("dWhl", 40, (i) => { const r = 0.45 + (i % 8) * 0.33, th = i * golden; return [`${f3(r)}*cos(tc + ${f3(th)})`, `${f3(r)}*sin(tc + ${f3(th)})`]; });
  // shear: x = x0 + y0 s (wrapped), straight horizontal streaks
  await dots("dShr", 40, (i) => { const y0 = -2.55 + (i % 10) * 0.566, x0 = frac(i * 0.618) * 2 * XB; return [`-${XB} + mod(${f3(x0)} + ${f3(y0)}*tc, ${2 * XB})`, `${f3(y0)}`]; });
  // spiral: z = z0 e^{(1+i)s}, wrapped along each spiral arm
  await dots("dSpi", 44, (i) => { const th = i * golden, T = Math.log(2.75 / R0), ph = frac(i * 0.4142 + 0.13) * T, m = `mod(tc + ${f3(ph)}, ${f3(T)})`; return [`${R0}*exp(${m})*cos(${f3(th)} + ${m})`, `${R0}*exp(${m})*sin(${f3(th)} + ${m})`]; });

  // ---- the probe circle (watch what goes in and out) and the paddle wheel (does it turn?)
  await call("shape_circle", { id: "probe", space: "ax", center: [0, 0], radius: 1.0, style: { color: HEX.white, width: 3, dash: [10, 8] } });
  const wheel = [];
  await call("shape_circle", { id: "wRing", space: "ax", center: ["wx", "wy"], radius: 0.42, style: { color: HEX.white, width: 2, opacity: 0.6 } }); wheel.push("wRing");
  for (let j = 0; j < 2; j++) {
    const a = `wa + ${f3(j * Math.PI / 2)}`;
    await call("shape_segment", { id: `wSp${j}`, space: "ax", from: [`wx - wr*cos(${a})`, `wy - wr*sin(${a})`], to: [`wx + wr*cos(${a})`, `wy + wr*sin(${a})`], style: { color: HEX.white, width: 5 } });
    wheel.push(`wSp${j}`);
  }
  for (let j = 0; j < 4; j++) {
    const a = `wa + ${f3(j * Math.PI / 2)}`;
    await call("shape_point", { id: `wTip${j}`, space: "ax", at: [`wx + wr*cos(${a})`, `wy + wr*sin(${a})`], radius: 9, style: { color: j === 0 ? HEX.in : HEX.white } });
    wheel.push(`wTip${j}`);
  }
  await call("shape_point", { id: "wHub", space: "ax", at: ["wx", "wy"], radius: 6, style: { color: HEX.spin } }); wheel.push("wHub");
  await call("group_create", { id: "wheel", ids: wheel });

  // ---- tags: name of the flow (top left) and the verdict (top right), plain words
  const TAGS = {
    tSpi: "A flowing fluid", tSrc: "Source", tSnk: "Sink", tUni: "Steady breeze", tWhl: "Whirlpool", tSrc2: "Source again", tShr: "Shear flow", tSpi2: "Spiral",
  };
  for (const [id, text] of Object.entries(TAGS)) await call("text_add", { id, text, at: [60, 62], size: 40, align: "left", style: { color: HEX.white } });
  const VERD = {
    vSrc: ["more out than in: divergence > 0", HEX.out], vSnk: ["more in than out: divergence < 0", HEX.in], vUni: ["in = out: divergence = 0", HEX.muted],
    vWhl: ["it turns: curl > 0", HEX.spin], vSrc2: ["no turn: curl = 0", HEX.muted], vShr: ["it turns clockwise: curl < 0", HEX.spin],
    vSpi: ["spreads and spins: both > 0", HEX.out],
  };
  for (const [id, [text, color]] of Object.entries(VERD)) await call("text_add", { id, text, at: [1220, 62], size: 30, align: "right", style: { color } });

  // ---- the one "how you'd compute it" moment (late, brief)
  await call("text_math", { id: "mDiv", tex: `\\color{${HEX.out}}{\\nabla\\cdot\\mathbf F} = \\frac{\\partial P}{\\partial x} + \\frac{\\partial Q}{\\partial y} = 1 + 1 = 2`, at: [640, 250], size: 46 });
  await call("text_math", { id: "mCurl", tex: `\\color{${HEX.spin}}{\\operatorname{curl}\\mathbf F} = \\frac{\\partial Q}{\\partial x} - \\frac{\\partial P}{\\partial y} = 1 + 1 = 2`, at: [640, 400], size: 46 });
  await call("text_math", { id: "mF", tex: "\\mathbf F = (P, Q) = (x - y,\\ x + y)", at: [640, 120], size: 34, color: HEX.muted });

  // ---- recap: two pictures side by side
  await call("layout_axes", { id: "axL", x_range: [-2.5, 2.5, 1], y_range: [-1.6, 1.6, 1], rect: [80, 150, 520, 333], show: false });
  await call("layout_axes", { id: "axR", x_range: [-2.5, 2.5, 1], y_range: [-1.6, 1.6, 1], rect: [680, 150, 520, 333], show: false });
  const mini = async (gid, ax, P, Q) => {
    const ids = [];
    for (const X of [-2, -1, 0, 1, 2]) for (const Y of [-1.2, 0, 1.2]) {
      const p = P(X, Y), q = Q(X, Y), m = Math.hypot(p, q);
      if (m < 1e-9) continue;
      const k = 0.36 / (m + 1), id = `${gid}_${ids.length}`;
      await call("shape_arrow", { id, space: ax, from: [X - p * k, Y - q * k], to: [X + p * k, Y + q * k], style: { color: HEX.field, width: 3, opacity: 0.75 } });
      ids.push(id);
    }
    await call("group_create", { id: gid, ids });
  };
  await mini("mfL", "axL", (x) => x, (x, y) => y);
  await mini("mfR", "axR", (x, y) => -y, (x) => x);
  const exitM = (th) => Math.min(2.5 / Math.max(Math.abs(Math.cos(th)), 1e-6), 1.6 / Math.max(Math.abs(Math.sin(th)), 1e-6));
  const miniDots = async (gid, ax, n, fn) => {
    const ids = [];
    for (let i = 0; i < n; i++) { const id = `${gid}_${i}`; await call("shape_point", { id, space: ax, at: fn(i), radius: 4.5, style: { color: HEX.dye } }); ids.push(id); }
    await call("group_create", { id: gid, ids });
  };
  await miniDots("mdL", "axL", 24, (i) => { const th = i * golden, T = Math.log(exitM(th) / 0.25), ph = frac(i * 0.4142 + 0.13) * T; return [`${f3(0.25 * Math.cos(th))}*exp(mod(tc + ${f3(ph)}, ${f3(T)}))`, `${f3(0.25 * Math.sin(th))}*exp(mod(tc + ${f3(ph)}, ${f3(T)}))`]; });
  await miniDots("mdR", "axR", 20, (i) => { const r = 0.35 + (i % 5) * 0.27, th = i * golden; return [`${f3(r)}*cos(tc + ${f3(th)})`, `${f3(r)}*sin(tc + ${f3(th)})`]; });
  await call("shape_circle", { id: "mProbe", space: "axL", center: [0, 0], radius: 0.7, style: { color: HEX.white, width: 3, dash: [8, 7] } });
  const mw = [];
  await call("shape_circle", { id: "mwRing", space: "axR", center: [1.55, 0.75], radius: 0.32, style: { color: HEX.white, width: 2, opacity: 0.6 } }); mw.push("mwRing");
  for (let j = 0; j < 2; j++) {
    const a = `wa + ${f3(j * Math.PI / 2)}`;
    await call("shape_segment", { id: `mwSp${j}`, space: "axR", from: [`1.55 - 0.32*cos(${a})`, `0.75 - 0.32*sin(${a})`], to: [`1.55 + 0.32*cos(${a})`, `0.75 + 0.32*sin(${a})`], style: { color: HEX.white, width: 4 } });
    mw.push(`mwSp${j}`);
  }
  await call("shape_point", { id: "mwTip", space: "axR", at: ["1.55 + 0.32*cos(wa)", "0.75 + 0.32*sin(wa)"], radius: 8, style: { color: HEX.in } }); mw.push("mwTip");
  await call("group_create", { id: "mWheel", ids: mw });
  await call("text_add", { id: "rL", text: "Divergence: does it spread?", at: [340, 128], size: 38, style: { color: HEX.out } });
  await call("text_add", { id: "rR", text: "Curl: does it spin?", at: [940, 128], size: 38, style: { color: HEX.spin } });
  await call("text_add", { id: "rL2", text: "sources (+) and sinks (−)", at: [340, 540], size: 30, style: { color: HEX.muted } });
  await call("text_add", { id: "rR2", text: "counter-clockwise (+), clockwise (−)", at: [940, 540], size: 30, style: { color: HEX.muted } });
  await call("shape_segment", { id: "rSep", from: [640, 150], to: [640, 500], style: { color: HEX.muted, width: 2, opacity: 0.4 } });

  // ============================================================ 3. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const tw = (v, to, duration, at = 0, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease }, at });
  const pulse = (target, at) => ({ tool: "anim_pulse", args: { target }, at });
  let cur = { ...FIELDS.spiral }, tc = 0, wa = 0;
  const morph = (name, at = 0, dur = 1.4) => {
    const F = FIELDS[name], steps = [];
    for (const k of ["a", "b", "c", "d", "e", "f"]) if (F[k] !== cur[k]) steps.push(tw(`f${k}`, F[k], dur, at));
    cur = { ...F };
    return steps;
  };
  // every beat keeps the dye flowing (and the wheel turning at curl/2) for its whole length
  const beatLen = (caption, min = 0) => Math.max(min, caption.replace(/\$[^$]*\$/g, "xx").length / CPS + 0.6);
  const beat = async (id, caption, steps, { omega = null, min = 0 } = {}) => {
    const D = beatLen(caption, min), dTc = RATE * D;
    const flow = [tw("tc", +(tc + dTc).toFixed(4), D, 0, "linear")];
    tc += dTc;
    if (omega !== null && omega !== 0) { flow.push(tw("wa", +(wa + omega * dTc).toFixed(4), D, 0, "linear")); wa += omega * dTc; }
    log(`beat ${id}: ${D.toFixed(1)} s`);
    return call("timeline_beat", { id, caption, steps: [...flow, ...steps], min_duration: +D.toFixed(2) });
  };

  // title card + hook
  const hook = "A vector field puts an arrow at every point, like a flowing fluid. Drop in dye: does it spread out? Does it swirl?";
  await call("lesson_storyboard", {
    title: "Curl and divergence", append: true, title_card: true, recap: false, show_titles: false,
    beats: [{ caption: hook, title: false, steps: [
      { tool: "anim_draw", args: { target: "field", duration: 1.6 }, at: 0.1 },
      fi("tSpi", 0.4), fi("dSpi", 1.8, 1.0),
      { tool: "anim_tween_var", args: { var: "tc", to: +(RATE * beatLen(hook)).toFixed(4), duration: beatLen(hook), ease: "linear" }, at: 0 },
    ] }],
  });
  tc = +(RATE * beatLen(hook)).toFixed(4);

  await beat("B_src", "Here every speck streams away. More fluid leaves the dashed circle than enters it.", [
    fo("dSpi", 0, 0.6), fo("tSpi", 0), ...morph("source", 0.2), fi("tSrc", 0.6), fi("dSrc", 0.8, 0.8),
    { tool: "anim_draw", args: { target: "probe", duration: 1.0 }, at: 2.4 },
  ]);
  await beat("B_src2", "That net outflow is divergence. Positive divergence: a source.", [
    fi("vSrc", 0.2), pulse("probe", 0.8),
  ]);
  await beat("B_snk", "Flip the arrows: more enters than leaves. Negative divergence, a sink, like a drain.", [
    fo("dSrc", 0, 0.5), fo("tSrc", 0), fo("vSrc", 0), ...morph("sink", 0.2), fi("tSnk", 0.6), fi("dSnk", 1.0, 0.8),
    fi("vSnk", 2.6), pulse("probe", 3.4),
  ]);
  await beat("B_uni", "A steady breeze: what flows in one side flows out the other. Divergence zero.", [
    fo("dSnk", 0, 0.5), fo("tSnk", 0), fo("vSnk", 0), ...morph("uniform", 0.2), fi("tUni", 0.6), fi("dUni", 1.0, 0.8),
    fi("vUni", 3.0),
  ]);
  await beat("B_whl", "A whirlpool. Pin a tiny paddle wheel in it. Does it turn? Yes! That spin is curl.", [
    fo("dUni", 0, 0.5), fo("tUni", 0), fo("vUni", 0), fo("probe", 0), ...morph("whirl", 0.2), fi("tWhl", 0.6), fi("dWhl", 0.7, 0.8),
    fi("wheel", 2.2, 0.6), pulse("wheel", 4.6), fi("vWhl", 4.6),
  ], { omega: 1 });
  await beat("B_src3", "In the source the wheel is pushed but never turns. Spreading is not spinning: curl zero.", [
    fo("dWhl", 0, 0.5), fo("tWhl", 0), fo("vWhl", 0), ...morph("source", 0.2), fi("tSrc2", 0.6), fi("dSrc", 1.0, 0.8),
    fi("vSrc2", 3.4), pulse("wheel", 4.2),
  ]);
  await beat("B_shr", "The surprise: every speck moves in a straight line, yet the wheel turns! The top pushes right, the bottom pushes left.", [
    fo("dSrc", 0, 0.5), fo("tSrc2", 0), fo("vSrc2", 0), fo("wheel", 0, 0.4), ...morph("shear", 0.2), fi("tShr", 0.6), fi("dShr", 1.0, 0.8),
    tw("wx", 0, 0.2, 0.5), tw("wy", 0, 0.2, 0.5), tw("wr", 0.6, 0.2, 0.5), fi("wheel", 2.6, 0.6),
    fi("vShr", 4.4), pulse("wheel", 5.6),
  ], { omega: -0.5 });
  await beat("B_spi", "Real flows mix both. This spiral spreads out and spins: divergence and curl both positive.", [
    fo("dShr", 0, 0.5), fo("tShr", 0), fo("vShr", 0), fo("wheel", 0, 0.4), ...morph("spiral", 0.2), fi("tSpi2", 0.6), fi("dSpi", 1.0, 0.8),
    tw("wx", 2.6, 0.2, 0.5), tw("wy", 0.9, 0.2, 0.5), tw("wr", 0.42, 0.2, 0.5), fi("wheel", 2.0, 0.6), fi("probe", 2.0, 0.6),
    fi("vSpi", 3.6),
  ], { omega: 1 });
  await beat("B_calc", "To compute them, compare how the components change. For this spiral, both equal 2.", [
    { tool: "anim_opacity", args: { target: "field", to: 0.15, duration: 0.6 }, at: 0 },
    { tool: "anim_opacity", args: { target: "dSpi", to: 0.2, duration: 0.6 }, at: 0 },
    fo("wheel", 0), fo("probe", 0), fo("vSpi", 0), fo("tSpi2", 0),
    fi("mF", 0.4), { tool: "anim_write", args: { target: "mDiv", duration: 1.4 }, at: 0.8 }, { tool: "anim_write", args: { target: "mCurl", duration: 1.4 }, at: 2.4 },
  ], { omega: 1 });
  await beat("B_recap", "Divergence measures spreading out. Curl measures spinning: does a paddle wheel turn?", [
    fo("field", 0, 0.4), fo("dSpi", 0, 0.4), fo("mDiv", 0, 0.4), fo("mCurl", 0, 0.4), fo("mF", 0, 0.4),
    fi("mfL", 0.2), fi("mdL", 0.3), fi("mProbe", 0.4), fi("rL", 0.2),
    fi("mfR", 0.9), fi("mdR", 1.0), fi("mWheel", 1.1), fi("rR", 0.9), fi("rSep", 0.2),
    fi("rL2", 2.2), fi("rR2", 2.6), pulse("mProbe", 3.4), pulse("mWheel", 4.4),
  ], { omega: 1, min: 7 });

  // ============================================================ 4. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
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

  // ============================================================ 5. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  for (const t of argv.filter((a) => /^t=/.test(a)).map((a) => Number(a.slice(2)))) {
    const fr = await c.raw("render_frame", { t, width: 1280 });
    const im = fr.content.find((x) => x.type === "image");
    if (im) writeFileSync(`/tmp/curl-frame-${t}.png`, Buffer.from(im.data, "base64"));
  }
  if (!sheetOnly) {
    log(`save: ${JSON.stringify(await call("scene_save", { path: "projects/maths/curl-divergence/scene.json" })).slice(0, 200)}`);
    await call("export_vtt", { path: "exports/curl-divergence.vtt" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "1080p", fps: 30, path: "exports/curl-divergence.mp4" });
      log(`video: ${vid.path ?? JSON.stringify(vid).slice(0, 300)} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message.slice(0, 2000));
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/curl-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
