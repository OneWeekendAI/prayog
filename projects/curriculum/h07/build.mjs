// h07: Complex numbers and Euler's formula (Argand plane, multiplication = rotation, e^{i theta}), built only through lemma-mcp tool calls.
// node projects/curriculum/h07/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/h07");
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
const HEX = { z: "#ffd166", rot: "#ff8a65", re: "#58c4dd", im: "#ff8a65", good: "#83e377", muted: "#c9ced6", circ: "#ba68c8" };

try {
  // ============================================================ 0. orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Complex numbers and Euler's formula", length: "45s", audience: "senior high school" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "lemma://catalog" });
  const sg = await c.request("resources/read", { uri: "lemma://style-guide" });
  log(`catalog ${cat.contents[0].text.length} chars, style guide ${sg.contents[0].text.length} chars`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  // GAPS workaround #1: cas has no complex numbers (`i` is a plain symbol), so complex arithmetic is checked via real and imaginary parts.
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars: { x: 0, ...vars } }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  // (a+bi)(c+di) = (ac-bd) + (ad+bc)i : z = 2+i times i -> -1 + 2i
  assert.ok(near(await ev("2*0-1*1"), -1) && near(await ev("2*1+1*0"), 2), "(2+i)i = -1+2i");
  // rotation formula used for the arrow tip: z e^{iP} = (2cosP - sinP) + (2sinP + cosP)i ; at P = pi/2 it is -1 + 2i
  const P90 = Math.PI / 2, P60 = Math.PI / 3;
  assert.ok(near(await ev("2*cos(P)-sin(P)", { P: P90 }), -1) && near(await ev("2*sin(P)+cos(P)", { P: P90 }), 2), "tip at 90 deg");
  const tx = await ev("2*cos(P)-sin(P)", { P: P60 }), ty = await ev("2*sin(P)+cos(P)", { P: P60 });
  assert.ok(near(tx, 1 - Math.sqrt(3) / 2) && near(ty, Math.sqrt(3) + 0.5), `tip at 60 deg ${tx},${ty}`);
  // |z| = sqrt(5) and stays sqrt(5) after any rotation
  assert.ok(near(await ev("sqrt(2^2+1^2)"), Math.sqrt(5)), "|z|=sqrt5");
  assert.ok(yes(await cas({ op: "equivalent", expr: "(2*cos(P)-sin(P))^2+(2*sin(P)+cos(P))^2", other: "5" })), "rotation keeps |z|^2 = 5");
  // GAPS workaround #2: cas has no inverse trig, so arg z = arctan(1/2) = 26.565 deg is checked forwards: tan(26.565 deg) = 1/2, and the 60-degree tip points along 86.565 deg
  const argz = 26.565;
  assert.ok(near(await ev("tan(a*pi/180)", { a: argz }), 0.5, 1e-4), "tan(arg z) = 1/2");
  assert.ok(near(await ev("sqrt(5)*cos(a*pi/180)", { a: argz + 60 }), tx, 1e-3) && near(await ev("sqrt(5)*sin(a*pi/180)", { a: argz + 60 }), ty, 1e-3), "arg(zw) = arg z + 60");
  // angle addition (why e^{ia} e^{ib} = e^{i(a+b)}) and the unit circle identity
  assert.ok(yes(await cas({ op: "equivalent", expr: "cos(a)*cos(b)-sin(a)*sin(b)", other: "cos(a+b)" })), "cos(a+b)");
  assert.ok(yes(await cas({ op: "equivalent", expr: "sin(a)*cos(b)+cos(a)*sin(b)", other: "sin(a+b)" })), "sin(a+b)");
  assert.ok(yes(await cas({ op: "equivalent", expr: "cos(t)^2+sin(t)^2", other: "1" })), "|e^{it}| = 1");
  // e^{i pi} = cos pi + i sin pi = -1 + 0i, so e^{i pi} + 1 = 0
  assert.ok(near(await ev("cos(t)+1", { t: Math.PI }), 0) && near(await ev("sin(t)", { t: Math.PI }), 0, 1e-12), "Euler identity");
  log("CAS (real/imag parts): (2+i)i=-1+2i, tip formula at 90/60 deg, |z|=sqrt5 invariant, arg=26.57 -> 86.57, cos/sin(a+b), cos^2+sin^2=1, e^{i pi}+1=0");

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Complex numbers and Euler's formula",
    recap: false,
    beats: [{
      title: "The question",
      caption: "What if numbers could live in a plane, and multiplying meant turning?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.z}}{z = a + b\\,i} \\qquad i^2 = -1`, at: [640, 330], size: 58 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  // Argand plane: 5 x 5 units in a 520 px square, centre at canvas (320, 355), 104 px per unit
  const AX = [60, 95, 520, 520];
  await call("layout_axes", { id: "ax", x_range: [-2.5, 2.5, 1], y_range: [-2.5, 2.5, 1], rect: AX });
  await call("text_math", { id: "axRe", tex: "\\text{Re}", at: [600, 372], size: 26, color: HEX.muted });
  await call("text_math", { id: "axIm", tex: "\\text{Im}", at: [345, 100], size: 26, color: HEX.muted });
  // z = 2 + i, fixed (dashed ghost once the rotating copy takes over)
  await call("shape_arrow", { id: "zA", space: "ax", from: [0, 0], to: [2, 1], style: { color: HEX.z, width: 5 } });
  await call("text_math", { id: "zL", tex: `\\color{${HEX.z}}{2 + i}`, at: [555, 235], size: 32 });
  // z * e^{iP}: tip = ((2cosP - sinP), (2sinP + cosP))
  await call("var_add", { name: "P", value: 0 });
  const TIPX = "2*cos(P)-sin(P)", TIPY = "2*sin(P)+cos(P)";
  await call("shape_arrow", { id: "zR", space: "ax", from: [0, 0], to: [TIPX, TIPY], style: { color: HEX.rot, width: 5 } });
  await call("text_value", { id: "rot", template: "turned by {P*180/pi:.0f}°", at: [950, 470], size: 34, style: { color: HEX.rot } });
  await call("text_value", { id: "len", template: "length = {sqrt((2*cos(P)-sin(P))^2+(2*sin(P)+cos(P))^2):.2f}", at: [950, 525], size: 34, style: { color: HEX.muted } });
  const RX = 950;
  await call("text_equation", { id: "pA", tex: true, align_on: "=", at: [RX, 190], size: 44, line_height: 82, lines: [
    `\\color{${HEX.z}}{z} = 2 + i`,
    `|z| = \\sqrt{2^2 + 1^2} = \\sqrt{5}`,
    `\\arg z = \\arctan\\tfrac{1}{2} \\approx 26.6^\\circ`,
  ] });
  await call("text_equation", { id: "pB", tex: true, align_on: "=", at: [RX, 190], size: 44, line_height: 82, lines: [
    `z\\cdot i = 2i + i^2`,
    `{} = -1 + 2i`,
  ] });
  await call("text_math", { id: "pB3", tex: `\\times\\, i \\;\\Rightarrow\\; \\text{turn } 90^\\circ`, at: [RX, 400], size: 44, color: HEX.rot });
  await call("text_equation", { id: "pC", tex: true, align_on: "=", at: [RX, 190], size: 44, line_height: 82, lines: [
    `w = \\cos\\theta + i\\sin\\theta`,
    `|w| = 1`,
    `\\arg(zw) = \\arg z + \\theta`,
  ] });
  // unit circle with e^{iT}
  await call("var_add", { name: "T", value: 0 });
  await call("shape_circle", { id: "uc", space: "ax", center: [0, 0], radius: 1, style: { color: HEX.circ, width: 4 } });
  await call("shape_arrow", { id: "eR", space: "ax", from: [0, 0], to: ["cos(T)", "sin(T)"], style: { color: HEX.z, width: 5 } });
  await call("shape_segment", { id: "cosS", space: "ax", from: [0, 0], to: ["cos(T)", 0], style: { color: HEX.re, width: 6 } });
  await call("shape_segment", { id: "sinS", space: "ax", from: ["cos(T)", 0], to: ["cos(T)", "sin(T)"], style: { color: HEX.im, width: 6 } });
  await call("shape_point", { id: "eP", space: "ax", at: ["cos(T)", "sin(T)"], radius: 9, style: { color: HEX.z } });
  await call("text_value", { id: "th", template: "θ = {T*180/pi:.0f}°", at: [950, 540], size: 36, style: { color: HEX.z } });
  await call("text_equation", { id: "eul", tex: true, align_on: "=", at: [RX, 215], size: 50, line_height: 100, lines: [
    `\\color{${HEX.z}}{e^{i\\theta}} = \\color{${HEX.re}}{\\cos\\theta} + i\\,\\color{${HEX.im}}{\\sin\\theta}`,
    `|e^{i\\theta}| = 1`,
  ] });
  await call("text_value", { id: "cs", template: "cos θ = {cos(T):.2f}     sin θ = {sin(T):.2f}", at: [RX, 470], size: 28, style: { color: HEX.muted } });
  await call("text_math", { id: "idn", tex: `e^{i\\pi} + 1 = 0`, at: [RX, 360], size: 66, color: HEX.good });
  await call("text_math", { id: "add", tex: `e^{i\\alpha}\\, e^{i\\beta} = e^{i(\\alpha+\\beta)}`, at: [RX, 470], size: 40, color: HEX.muted });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, duration, at, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "A complex number a + bi is a point in the plane: a across, b up. Here z = 2 + i.", [
    fo("q", 0),
    dr("ax", 0.4, 0.8), fi("axRe", 0.9), fi("axIm", 0.9),
    fi("zA", 1.4, 0.8), fi("zL", 1.8),
    wr("pA", 2.4, 3.0),
  ], { min_duration: 7 });
  await beat("B3", "Multiply by i and the whole arrow turns 90 degrees about the origin: (2 + i) i = −1 + 2i.", [
    fo("pA", 0),
    fi("zR", 0.2, 0.4), wr("pB", 0.6, 2.4), wr("pB3", 3.0, 1.0), fi("rot", 0.8), fi("len", 0.8),
    tw("P", Math.PI / 2, 2.0, 1.6),
  ], { min_duration: 7 });
  await beat("B4", "Any unit complex number cos θ + i sin θ rotates by θ and keeps the length. Here θ = 60 degrees.", [
    fo("pB", 0), fo("pB3", 0),
    tw("P", Math.PI / 3, 1.6, 0.4),
    wr("pC", 1.0, 3.0),
  ], { min_duration: 7 });
  await beat("B5", "On the unit circle the point at angle θ has coordinates (cos θ, sin θ). Euler writes it e to the iθ.", [
    fo("pC", 0), fo("zA", 0), fo("zL", 0), fo("zR", 0), fo("rot", 0), fo("len", 0),
    dr("uc", 0.6, 1.0), fi("eR", 1.4), fi("cosS", 1.6), fi("sinS", 1.6), fi("eP", 1.6),
    fi("th", 1.8), wr("eul", 2.0, 2.4), fi("cs", 3.6),
    tw("T", 1.0, 1.8, 2.6),
  ], { min_duration: 8 });
  await beat("B6", "Turn all the way to θ = π: the point lands on −1, so e to the iπ plus 1 equals 0.", [
    tw("T", Math.PI, 3.0, 0.2),
    fo("eul", 3.4), fo("cs", 3.4), wr("idn", 3.8, 1.6),
  ], { min_duration: 8 });
  await beat("B7", "Multiplying adds angles, just as multiplying powers adds exponents.", [
    fi("add", 0.4, 0.9),
  ], { min_duration: 5 });

  // ============================================================ 5. quality loop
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
    await call("scene_save", { name: "h07" });
    copyFileSync(join(root, "web/src/scenes/h07.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/h07.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/h07.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/h07-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
