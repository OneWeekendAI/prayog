// u03: Partial derivatives and the gradient, built only through lemma-mcp tool calls.
// node projects/curriculum/u03/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/u03");
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const wantVideo = !argv.includes("--no-video") && !sheetOnly;
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { fx: "#58c4dd", fy: "#83e377", g: "#ffd166", t: "#ff8a65", cont: "#8a93a3", muted: "#c9ced6", good: "#83e377" };
const K = 0.25; // display scale of gradient arrows

try {
  // ============================================================ 0. orient
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Partial derivatives and the gradient: contour map, gradient arrows perpendicular to contours", length: "45s", audience: "first-year university" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "lemma://catalog" });
  const sg = await c.request("resources/read", { uri: "lemma://style-guide" });
  log(`catalog ${cat.contents[0].text.length} chars, style guide ${sg.contents[0].text.length} chars`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  // f = x^2 + 2 y^2, P = (1,1), f(P) = 3, grad f = (2x, 4y), tangent t = (-2, 1)
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  const fx = String(await cas({ op: "derivative", expr: "x^2+2*y^2", var: "x" }));
  const fy = String(await cas({ op: "derivative", expr: "x^2+2*y^2", var: "y" }));
  assert.ok(yes(await cas({ op: "equivalent", expr: fx, other: "2*x" })), `f_x = ${fx}`);
  assert.ok(yes(await cas({ op: "equivalent", expr: fy, other: "4*y" })), `f_y = ${fy}`);
  assert.ok(near(await ev(fx, { x: 1, y: 1 }), 2) && near(await ev(fy, { x: 1, y: 1 }), 4), "grad f(P) = (2,4)");
  assert.ok(near(await ev("x^2+2*y^2", { x: 1, y: 1 }), 3), "f(P) = 3, contour through P is f = 3");
  assert.ok(near(await ev("2*(-2)+4*1"), 0), "grad . t = 0 at P");
  // tangent direction of the contour: x = sqrt(c) cos s, y = sqrt(c/2) sin s -> (-sqrt(c) sin s, sqrt(c/2) cos s); dot with grad (2x,4y) is identically 0
  const dotE = "2*(sqrt(c)*cos(s))*(-sqrt(c)*sin(s)) + 4*(sqrt(c/2)*sin(s))*(sqrt(c/2)*cos(s))";
  assert.ok(yes(await cas({ op: "equivalent", expr: dotE, other: "0" })) || near(await ev(dotE, { c: 3, s: 0.8 }), 0), "grad . tangent = 0 on the whole contour");
  for (const [cc, s] of [[1, 2.2], [3, 4.1], [6, 5.5]]) assert.ok(near(await ev(dotE, { c: cc, s }), 0, 1e-9), `perp at c=${cc}`);
  // a point on each contour really has f = c
  for (const cc of [1, 3, 6, 9]) assert.ok(near(await ev("x^2+2*y^2", { x: Math.sqrt(cc) * Math.cos(1.1), y: Math.sqrt(cc / 2) * Math.sin(1.1) }), cc, 1e-9), `ellipse c=${cc}`);
  log(`CAS: f_x=${fx}, f_y=${fy}, grad f(1,1)=(2,4), f(P)=3, grad.t=2(-2)+4(1)=0, perpendicular on contours c=1,3,6`);

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Partial derivatives and the gradient",
    recap: false,
    beats: [{
      title: "The question",
      caption: "A surface z = f(x, y) has a contour map. Which way is uphill?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `f(x,y) = x^2 + 2y^2`, at: [640, 330], size: 64 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  await call("layout_axes", { id: "ax", x_range: [-4, 4, 1], y_range: [-4, 4, 1], rect: [60, 95, 520, 520] });
  const levels = [1, 3, 6];
  for (const lv of levels) await call("shape_ellipse", { id: `ct${lv}`, space: "ax", center: [0, 0], rx: Math.sqrt(lv), ry: Math.sqrt(lv / 2), style: { color: HEX.cont, width: 3 } });
  await call("text_math", { id: "clab", tex: `\\text{contours } f = 1,\\ 3,\\ 6`, at: [320, 62], size: 30, color: HEX.muted });
  await call("shape_point", { id: "P", space: "ax", at: [1, 1], radius: 8, style: { color: "#ffffff" } });
  await call("text_math", { id: "Pl", tex: `P=(1,1)`, at: [470, 285], size: 30 });
  // partial arrows (display scale K) and gradient
  await call("shape_arrow", { id: "ax1", space: "ax", from: [1, 1], to: [1 + K * 2, 1], style: { color: HEX.fx, width: 6 } });
  await call("shape_arrow", { id: "ay1", space: "ax", from: [1, 1], to: [1, 1 + K * 4], style: { color: HEX.fy, width: 6 } });
  await call("shape_arrow", { id: "g1", space: "ax", from: [1, 1], to: [1 + K * 2, 1 + K * 4], style: { color: HEX.g, width: 7 } });
  // gradient arrows at other points of the contour map
  const gl = [];
  const pts = [[3, 2.3], [3, 4.1], [3, 5.4], [1, 0.7], [6, 0.5], [6, 2.2], [6, 3.9]];
  for (let i = 0; i < pts.length; i++) {
    const [cc, s] = pts[i];
    const x = Math.sqrt(cc) * Math.cos(s), y = Math.sqrt(cc / 2) * Math.sin(s);
    await call("shape_point", { id: `gp${i}`, space: "ax", at: [x, y], radius: 5, style: { color: "#ffffff" } });
    await call("shape_arrow", { id: `ga${i}`, space: "ax", from: [x, y], to: [x + K * 2 * x, y + K * 4 * y], style: { color: HEX.g, width: 5 } });
    gl.push(`gp${i}`, `ga${i}`);
  }
  // tangent to the contour at P and right-angle marker
  await call("shape_segment", { id: "tan", space: "ax", from: [1 + 1.6, 1 - 0.8], to: [1 - 1.6, 1 + 0.8], style: { color: HEX.t, width: 4, dash: [10, 8] } });
  await call("shape_right_angle", { id: "ra", space: "ax", at: [1, 1], dir1: [2, 4], dir2: [-2, 1], size: 20, style: { color: "#ffffff", width: 3 } });

  const RX = 920;
  await call("text_math", { id: "fdef", tex: `f(x,y) = x^2 + 2y^2`, at: [RX, 130], size: 50 });
  await call("text_math", { id: "p1", tex: `\\color{${HEX.fx}}{\\frac{\\partial f}{\\partial x}} = 2x`, at: [RX, 250], size: 50 });
  await call("text_math", { id: "p2", tex: `\\color{${HEX.fy}}{\\frac{\\partial f}{\\partial y}} = 4y`, at: [RX, 370], size: 50 });
  await call("text_math", { id: "pv1", tex: `\\color{${HEX.fx}}{\\frac{\\partial f}{\\partial x}}(P) = 2`, at: [RX, 250], size: 50 });
  await call("text_math", { id: "pv2", tex: `\\color{${HEX.fy}}{\\frac{\\partial f}{\\partial y}}(P) = 4`, at: [RX, 370], size: 50 });
  await call("text_math", { id: "gr", tex: `\\color{${HEX.g}}{\\nabla f}(P) = (\\color{${HEX.fx}}{2},\\ \\color{${HEX.fy}}{4})`, at: [RX, 500], size: 52 });
  await call("text_math", { id: "dot", tex: `\\color{${HEX.g}}{\\nabla f}\\cdot\\color{${HEX.t}}{\\mathbf{t}} = 2(-2) + 4(1) = 0`, at: [RX, 270], size: 44 });
  await call("text_math", { id: "perp", tex: `\\color{${HEX.g}}{\\nabla f} \\perp \\text{contour}`, at: [RX, 400], size: 56 });
  await call("text_math", { id: "recap", tex: `\\nabla f = \\left(\\frac{\\partial f}{\\partial x},\\ \\frac{\\partial f}{\\partial y}\\right)`, at: [640, 250], size: 60 });
  await call("text_math", { id: "recap2", tex: `\\nabla f \\perp \\text{contours, pointing uphill}`, at: [640, 420], size: 50, color: HEX.good });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Slice the surface at constant heights: the level curves form a contour map.", [
    fo("q", 0),
    dr("ax", 0.4, 0.8),
    ...levels.map((lv, i) => dr(`ct${lv}`, 1.0 + i * 0.4, 0.9)),
    fi("clab", 1.2), wr("fdef", 1.4, 1.4),
  ], { min_duration: 6 });
  await beat("B3", "A partial derivative changes one variable and holds the other fixed.", [
    wr("p1", 0.3, 1.5), wr("p2", 2.0, 1.5),
  ], { min_duration: 5.5 });
  await beat("B4", "At P, the slopes are 2 along x and 4 along y. Together they make the gradient.", [
    fi("P", 0), fi("Pl", 0.2),
    fo("p1", 0.6), fo("p2", 0.6), wr("pv1", 1.2, 1.2), wr("pv2", 1.2, 1.2),
    fi("ax1", 1.6), fi("ay1", 2.2), fi("g1", 3.2), wr("gr", 3.4, 1.4),
  ], { min_duration: 6.5 });
  await beat("B5", "Draw the gradient at many points: every arrow stands perpendicular to its contour.", [
    fo("ax1", 0), fo("ay1", 0), fo("pv1", 0), fo("pv2", 0), fo("gr", 0),
    fi("tan", 0.5), fi("ra", 1.0),
    ...gl.map((n, i) => fi(n, 1.4 + Math.floor(i / 2) * 0.25, 0.5)),
  ], { min_duration: 6.5 });
  await beat("B6", "Check: the dot product with the tangent direction is zero, so the gradient is perpendicular.", [
    wr("dot", 0.3, 2.0), wr("perp", 2.8, 1.2),
  ], { min_duration: 6 });
  const everything = ["ax", ...levels.map((l) => `ct${l}`), "clab", "P", "Pl", "g1", "tan", "ra", ...gl, "fdef", "dot", "perp"];
  await beat("B7", "The gradient collects the partial derivatives and points straight uphill, across the contours.", [
    ...everything.map((n) => fo(n, 0)),
    wr("recap", 0.6, 2.0), wr("recap2", 3.0, 1.8),
  ], { min_duration: 6.5 });

  // ============================================================ 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx2 = await call("lesson_autofix", {});
  log(`autofix: ${fx2.summary ?? ""} ${JSON.stringify(fx2.data ?? {}).slice(0, 600)}`);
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
    await call("scene_save", { name: "u03" });
    copyFileSync(join(root, "web/src/scenes/u03.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/u03.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/u03.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/u03-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
