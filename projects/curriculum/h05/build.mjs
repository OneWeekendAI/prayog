// h05: Integration by substitution and area between curves, built only through lemma-mcp tool calls.
// node projects/curriculum/h05/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/h05");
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
const HEX = { top: "#58c4dd", bot: "#ffd166", area: "#ba68c8", good: "#83e377", bad: "#ff6b6b", muted: "#c9ced6", u: "#ff8a65" };

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  // u = x^2+1, du = 2x dx
  assert.ok(yes(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "x^2+1" })), other: "2*x" })), "du/dx = 2x");
  assert.ok(near(await ev("x^2+1", { x: 0 }), 1) && near(await ev("x^2+1", { x: 1 }), 2), "limits 0,1 -> 1,2");
  // antiderivative in u and the chain-rule check back in x
  assert.ok(yes(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "2/3*u^(3/2)", var: "u" })), other: "sqrt(u)" })), "d/du");
  assert.ok(yes(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "2/3*(x^2+1)^(3/2)" })), other: "2*x*sqrt(x^2+1)" })), "d/dx");
  const F = (u) => ev("2/3*u^(3/2)", { u });
  const I1 = (await F(2)) - (await F(1));
  assert.ok(near(I1, (2 / 3) * (2 * Math.SQRT2 - 1)), "I1");
  assert.ok(yes(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "x^2" })), other: "2*x" })) && near((await ev("x^2", { x: 1 })) - (await ev("x^2", { x: 0 })), 1), "I2 = 1");
  const A = I1 - 1;
  assert.ok(near(A, await ev("(4*sqrt(2)-5)/3", {})), "A closed form");
  assert.ok(yes(await cas({ op: "equivalent", expr: "2/3*(2*sqrt(2)-1)-1", other: "(4*sqrt(2)-5)/3" })), "A symbolic");
  assert.ok(Math.abs(A - 0.219) < 5e-4, "A ~ 0.219");
  for (const x of [0.1, 0.5, 1]) assert.ok((await ev("2*x*sqrt(x^2+1)-2*x", { x })) > 0, `top above bottom at ${x}`);
  log(`CAS: du=2x dx, limits 1->2, d/du(2/3 u^1.5)=sqrt u, d/dx check, I1=${I1.toFixed(4)}, I2=1, A=${A.toFixed(4)}=(4sqrt2-5)/3, top>bottom`);

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Area between curves, solved by u-substitution",
    recap: false,
    beats: [{
      title: "The question",
      caption: "How much area lies between the curve and the line for 0 ≤ x ≤ 1?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: "\\text{Area between } \\color{" + HEX.top + "}{2x\\sqrt{x^2+1}} \\text{ and } \\color{" + HEX.bot + "}{2x},\\ 0\\le x\\le 1", at: [640, 330], size: 50 } },
        { tool: "anim_write", args: { target: "q", duration: 1.8 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  await call("layout_axes", { id: "ax", x_range: [0, 1.2, 0.2], y_range: [0, 3, 1], rect: [70, 120, 520, 460] });
  await call("text_math", { id: "axX", tex: "x", at: [610, 578], size: 28, color: HEX.muted });
  await call("text_math", { id: "axY", tex: "y", at: [90, 100], size: 28, color: HEX.muted });
  await call("graph_function", { id: "gT", on: "ax", expr: "2*x*sqrt(x^2+1)", style: { color: HEX.top, width: 5 } });
  await call("graph_function", { id: "gB", on: "ax", expr: "2*x", style: { color: HEX.bot, width: 5 } });
  await call("graph_area", { id: "reg", graph: "gT", other: "gB", from: 0, to: 1, samples: 120, style: { fill: HEX.area, fill_opacity: 0.5, color: HEX.area, width: 0 } });
  await call("graph_vline", { id: "v1", on: "ax", x: 1, style: { color: HEX.muted, width: 2, dash: [8, 6] } });
  await call("text_math", { id: "lT", tex: `\\color{${HEX.top}}{y=2x\\sqrt{x^2+1}}`, at: [250, 150], size: 30 });
  await call("text_math", { id: "lB", tex: `\\color{${HEX.bot}}{y=2x}`, at: [480, 470], size: 30 });
  await call("text_math", { id: "lA", tex: `\\color{${HEX.area}}{A}`, at: [400, 410], size: 36 });

  const RX = 925;
  await call("text_math", { id: "a0", tex: `A = \\int_0^1 \\left(\\color{${HEX.top}}{2x\\sqrt{x^2+1}} - \\color{${HEX.bot}}{2x}\\right)\\,dx`, at: [RX, 250], size: 38 });
  await call("text_math", { id: "a1", tex: `= \\id{i1}{\\int_0^1 2x\\sqrt{x^2+1}\\,dx} - \\id{i2}{\\int_0^1 2x\\,dx}`, at: [RX, 350], size: 38 });
  await call("text_math", { id: "s0", tex: `\\color{${HEX.u}}{u = x^2+1} \\quad\\Rightarrow\\quad du = 2x\\,dx`, at: [RX, 210], size: 40 });
  await call("text_math", { id: "s1", tex: `x=0 \\mapsto u=1, \\qquad x=1 \\mapsto u=2`, at: [RX, 300], size: 36, color: HEX.muted });
  await call("text_math", { id: "s2", tex: `\\int_0^1 \\id{p1}{\\sqrt{x^2+1}}\\,\\id{p2}{2x\\,dx} = \\int_1^2 \\id{q1}{\\sqrt{u}}\\,\\id{q2}{du}`, at: [RX, 410], size: 40 });
  await call("text_math", { id: "e0", tex: `\\int_1^2 \\sqrt{u}\\,du = \\left[\\tfrac{2}{3}u^{3/2}\\right]_1^2`, at: [RX, 220], size: 40 });
  await call("text_math", { id: "e1", tex: `= \\tfrac{2}{3}\\left(2\\sqrt{2} - 1\\right)`, at: [RX, 320], size: 40 });
  await call("text_math", { id: "e2", tex: `\\int_0^1 2x\\,dx = \\left[x^2\\right]_0^1 = 1`, at: [RX, 430], size: 40 });
  await call("text_math", { id: "f0", tex: `A = \\tfrac{2}{3}\\left(2\\sqrt{2}-1\\right) - 1`, at: [RX, 250], size: 44 });
  await call("text_math", { id: "f1", tex: `= \\color{${HEX.good}}{\\dfrac{4\\sqrt{2}-5}{3} \\approx 0.219}`, at: [RX, 370], size: 50 });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, parts, at, color = HEX.u, duration = 1.2) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Draw both curves and shade the region between them.", [
    fo("q", 0),
    dr("ax", 0.4, 0.8), fi("axX", 0.9), fi("axY", 0.9),
    dr("gT", 1.2, 1.2), fi("lT", 2.0), dr("gB", 2.0, 1.0), fi("lB", 2.8),
    fi("reg", 3.4, 0.9), fi("v1", 3.4), fi("lA", 3.8),
  ], { min_duration: 6 });
  await beat("B3", "Area between curves is the integral of top minus bottom.", [
    wr("a0", 0.3, 2.0), wr("a1", 2.6, 2.0),
  ], { min_duration: 6 });
  await beat("B4", "Substitute u = x² + 1, so du = 2x dx. The limits become 1 and 2.", [
    fo("a0", 0), fo("a1", 0),
    wr("s0", 0.6, 1.6), wr("s1", 2.4, 1.4), wr("s2", 4.0, 2.0),
    hl("s2", ["p1"], 6.2), hl("s2", ["p2"], 6.7, HEX.bot),
  ], { min_duration: 9 });
  await beat("B5", "Now it is a power rule: the antiderivative of √u is (2/3)u^(3/2). The line integrates to 1.", [
    fo("s0", 0), fo("s1", 0), fo("s2", 0),
    wr("e0", 0.6, 1.8), wr("e1", 2.6, 1.6), wr("e2", 4.4, 1.8),
  ], { min_duration: 8 });
  await beat("B6", "Subtract: A = (4√2 − 5)/3, about 0.219.", [
    fo("e0", 0), fo("e1", 0), fo("e2", 0),
    wr("f0", 0.7, 1.8), wr("f1", 2.8, 2.0),
    { tool: "anim_highlight", args: { target: "lA", color: HEX.area, duration: 1.2 }, at: 4.8 },
  ], { min_duration: 7 });

  // ============================================================ 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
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
    await call("scene_save", { name: "h05" });
    copyFileSync(join(root, "web/src/scenes/h05.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/h05.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/h05.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/h05-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
