// h04: Optimisation with derivatives (open box from a 12 cm square sheet), built only through lemma-mcp tool calls.
// node projects/curriculum/h04/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/h04");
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
const HEX = { V: "#58c4dd", cut: "#ff8a65", d: "#ffd166", good: "#83e377", bad: "#ff6b6b", muted: "#c9ced6" };

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const V = "x*(12-2*x)^2";
  assert.ok(yes(await cas({ op: "equivalent", expr: V, other: "4*x^3-48*x^2+144*x" })), "expanded V");
  const dV = String(await cas({ op: "derivative", expr: V }));
  log(`V' = ${dV}`);
  assert.ok(yes(await cas({ op: "equivalent", expr: dV, other: "12*x^2-96*x+144" })), "V' expanded");
  assert.ok(yes(await cas({ op: "equivalent", expr: dV, other: "12*(x-2)*(x-6)" })), "V' factored");
  const ev = async (expr, x) => Number(await cas({ op: "evaluate", expr, vars: { x } }));
  assert.ok(Math.round(await ev("12*(x-2)*(x-6)", 2)) === 0);
  assert.ok(Math.round(await ev("12*(x-2)*(x-6)", 6)) === 0);
  assert.ok(Math.round(await ev(V, 2)) === 128);
  assert.ok(Math.round(await ev(V, 6)) === 0);
  assert.ok(Math.round(await ev("12-2*x", 2)) === 8);
  const d2 = String(await cas({ op: "derivative", expr: "12*x^2-96*x+144" }));
  assert.ok(yes(await cas({ op: "equivalent", expr: d2, other: "24*x-96" })), "V''");
  assert.ok(Math.round(await ev("24*x-96", 2)) === -48);
  // x=2 beats neighbours (sanity for 'maximum')
  for (const x of [1.5, 2.5, 1, 3]) assert.ok((await ev(V, x)) < 128, `V(${x}) < 128`);
  log("CAS: V expanded, V' (expanded+factored), V'(2)=V'(6)=0, V(2)=128, V(6)=0, V''=24x-96, V''(2)=-48, neighbours below 128");

  // ============================================================ 2. title + beat 1 (figure)
  // sheet: 12 cm at 25 px/cm centred (300, 400); corner squares x = 3 cm (75 px) for the picture
  const S = 25, cx = 300, cy = 395, xs = 3;
  await call("lesson_storyboard", {
    title: "Optimisation: the biggest open box",
    recap: false,
    beats: [{
      title: "The question",
      caption: "A flat 12 cm square sheet can be folded into an open box. Which box holds the most?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: "\\text{Open box from a } 12 \\times 12 \\text{ sheet: maximise } \\color{" + HEX.V + "}{V}", at: [640, 330], size: 54 } },
        { tool: "anim_write", args: { target: "q", duration: 1.8 }, at: 0.3 },
      ],
    }],
  });
  await call("shape_rect", { id: "sheet", at: [cx, cy], width: 12 * S, height: 12 * S, anchor: "center", style: { color: HEX.V, width: 4, fill: HEX.V, fill_opacity: 0.18 } });
  const cs = [];
  for (const [i, [dx, dy]] of [[-1, -1], [1, -1], [-1, 1], [1, 1]].entries()) {
    const x0 = cx + dx * (6 * S - xs * S / 2), y0 = cy + dy * (6 * S - xs * S / 2);
    await call("shape_rect", { id: `cut${i}`, at: [x0, y0], width: xs * S, height: xs * S, anchor: "center", style: { color: HEX.cut, width: 3, fill: HEX.cut, fill_opacity: 0.55 } });
    cs.push(`cut${i}`);
  }
  await call("group_create", { id: "cuts", ids: cs });
  await call("text_math", { id: "xL", tex: `\\color{${HEX.cut}}{x}`, at: [cx - 6 * S + xs * S / 2, cy - 6 * S - 24], size: 36 });
  await call("text_math", { id: "sL", tex: "12", at: [cx, cy + 6 * S + 30], size: 34, color: HEX.muted });
  await call("text_math", { id: "bL", tex: `\\text{base side } 12-2x`, at: [cx, cy], size: 30, color: HEX.V });

  // ============================================================ 3. formulas
  await call("text_equation", { id: "vol", tex: true, align_on: "=", at: [930, 300], size: 46, line_height: 90, lines: [
    `\\color{${HEX.V}}{V} = \\id{h}{x}\\,\\id{b}{(12-2x)^2}`,
    `= 4x^3 - 48x^2 + 144x`,
  ] });
  await call("text_math", { id: "hint", tex: `\\text{height } x \\ \\times\\ \\text{base area } (12-2x)^2`, at: [930, 440], size: 28, color: HEX.muted });
  await call("text_equation", { id: "der", tex: true, align_on: "=", at: [640, 260], size: 54, line_height: 110, lines: [
    `V'(x) = 12x^2 - 96x + 144`,
    `= \\id{f1}{12(x-2)(x-6)}`,
    `\\color{${HEX.d}}{V'(x)=0} \\ \\Rightarrow\\ \\id{r2}{x=2} \\ \\text{or}\\ \\id{r6}{x=6}`,
  ] });

  // graph
  await call("var_add", { name: "X", value: 0.5 });
  await call("layout_axes", { id: "ax", x_range: [0, 6, 1], y_range: [0, 160, 40], rect: [90, 110, 1100, 430] });
  await call("text_math", { id: "axX", tex: "x\\ (\\text{cm})", at: [1215, 560], size: 26, color: HEX.muted });
  await call("text_math", { id: "axY", tex: "V\\ (\\text{cm}^3)", at: [130, 90], size: 26, color: HEX.muted });
  await call("graph_function", { id: "Vg", on: "ax", expr: `x*(12-2*x)^2`, style: { color: HEX.V, width: 5 } });
  await call("graph_point_on", { id: "pt", graph: "Vg", x: "X", style: { color: HEX.d } });
  await call("graph_tangent", { id: "tg", graph: "Vg", x: "X", length: 240, style: { color: HEX.d, width: 3 } });
  await call("text_value", { id: "slope", template: "slope V' = {12*X^2-96*X+144:.1f}", at: [900, 150], size: 32, style: { color: HEX.d } });
  await call("text_value", { id: "volR", template: "V = {X*(12-2*X)^2:.1f}", at: [900, 200], size: 32, style: { color: HEX.V } });
  await call("graph_vline", { id: "v2", on: "ax", x: 2, style: { color: HEX.good, width: 2, dash: [8, 6] } });
  await call("text_math", { id: "maxL", tex: `\\color{${HEX.good}}{x=2,\\ V=128}`, at: [640, 180], size: 34 });
  await call("text_math", { id: "second", tex: `V''(2) = 24\\cdot 2 - 96 = -48 < 0 \\ \\Rightarrow\\ \\text{maximum}`, at: [640, 640], size: 34, color: HEX.good });
  await call("text_math", { id: "v6", tex: `x=6:\\ V=0`, at: [1090, 450], size: 28, color: HEX.bad });
  await call("text_math", { id: "recap", tex: `\\text{Cut } x = 2\\text{ cm} \\ \\Rightarrow\\ 8 \\times 8 \\times 2 \\text{ box},\\quad V_{\\max} = \\color{${HEX.good}}{128\\ \\text{cm}^3}`, at: [640, 330], size: 44 });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, parts, at, color = HEX.d, duration = 1.2) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });
  const tw = (to, duration, at, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: "X", to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "Cut a square of side x from each corner, then fold up the sides.", [

    fi("sheet", 0.6, 0.8), fi("cuts", 1.4, 0.8), fi("xL", 2.0), fi("sL", 2.4), fi("bL", 2.8),
  ], { min_duration: 5 });
  await beat("B2", "The box has height x and a square base of side 12 − 2x, so its volume is V = x(12 − 2x)².", [
    wr("vol.l0", 0.2, 1.8), hl("vol.l0", ["h"], 2.1, HEX.cut), hl("vol.l0", ["b"], 2.6, HEX.V),
    fi("hint", 3.0), wr("vol.l1", 3.4, 1.4),
  ], { min_duration: 6 });
  await beat("B3", "The biggest volume is where the slope is zero. Differentiate and solve V′ = 0.", [
    fo("sheet", 0), fo("cuts", 0), fo("xL", 0), fo("sL", 0), fo("bL", 0), fo("vol.l0", 0), fo("vol.l1", 0), fo("hint", 0),
    wr("der.l0", 0.6, 1.4), wr("der.l1", 2.2, 1.2), hl("der.l1", ["f1"], 3.4),
    wr("der.l2", 3.8, 1.6), hl("der.l2", ["r2"], 5.6, HEX.good), hl("der.l2", ["r6"], 6.0, HEX.bad),
  ], { min_duration: 8 });
  await beat("B4", "Slide along the curve. The tangent gets flatter, and at x = 2 it is horizontal: that is the peak.", [
    fo("der.l0", 0), fo("der.l1", 0), fo("der.l2", 0),
    dr("ax", 0.4, 0.8), fi("axX", 0.9), fi("axY", 0.9),
    dr("Vg", 1.0, 1.4), fi("pt", 2.2), fi("tg", 2.2), fi("slope", 2.4), fi("volR", 2.4),
    tw(2, 3.2, 3.0),
  ], { min_duration: 7.5 });
  await beat("B5", "At x = 2 the volume is 128 cm³. The other root, x = 6, is a dead end: the base shrinks to nothing.", [
    fi("v2", 0), fi("maxL", 0.5), fi("v6", 2.2),
  ], { min_duration: 6 });
  await beat("B6", "The second derivative confirms it: V″(2) = −48 is negative, so x = 2 is a maximum.", [
    fi("second", 0.2, 0.8),
  ], { min_duration: 5.5 });
  const graphIds = ["ax", "axX", "axY", "Vg", "pt", "tg", "slope", "volR", "v2", "maxL", "v6", "second"];
  await beat("B7", "Answer: cut 2 cm squares for an 8 by 8 by 2 box of volume 128 cm³.", [
    ...graphIds.map((id) => fo(id, 0)), wr("recap", 0.7, 2.2),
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
  if (argv.includes("--tl")) { const tl = await call("timeline_list", {}); console.log(JSON.stringify(tl).match(/\{[^{}]*(vol|der|hint|"q")[^{}]*\}/g)?.join("\n")); }

  // ============================================================ 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "h04" });
    copyFileSync(join(root, "web/src/scenes/h04.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/h04.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/h04.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/h04-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
