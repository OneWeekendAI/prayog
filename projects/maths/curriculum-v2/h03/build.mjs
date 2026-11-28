// h03 v2: Chain rule and product rule. Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const A = "#58c4dd", B = "#ffb74d", G = "#81c784", M = "#c9ced6";

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = (a) => call("cas", a);
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const d1 = String(await cas({ op: "derivative", expr: "sin(x^2)" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d1, other: "2*x*cos(x^2)" })), "d sin(x^2)");
  assert.ok(ok(await cas({ op: "equivalent", expr: "cos(x^2)*(2*x)", other: d1 })), "chain structure");
  const h = 1e-5, x0 = 1.3;
  const cd = ((await num("sin(x^2)", { x: x0 + h })) - (await num("sin(x^2)", { x: x0 - h }))) / (2 * h);
  assert.ok(Math.abs(cd - (await num("2*x*cos(x^2)", { x: x0 }))) < 1e-6, "central difference");
  const xp = await num("sqrt(pi/2)");
  assert.ok(Math.abs(xp - 1.2533141373) < 1e-8, "sqrt(pi/2)");
  assert.ok(Math.abs(await num("2*x*cos(x^2)", { x: xp })) < 1e-9 && Math.abs((await num("sin(x^2)", { x: xp })) - 1) < 1e-9, "flat at peak");
  const d2 = String(await cas({ op: "derivative", expr: "x*sin(x)" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d2, other: "sin(x)+x*cos(x)" })), "d x sin x");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "x^2*sin(x)" })), other: "2*x*sin(x)+x^2*cos(x)" })), "product rule instance");
  const ex = String(await cas({ op: "expand", expr: "(u+a)*(v+b)-u*v" }));
  log(`expand: ${ex}`);
  assert.ok(ok(await cas({ op: "equivalent", expr: ex, other: "v*a+u*b+a*b" })), "area model");
  log(`CAS ok; d=${d1}; d(x sin x)=${d2}`);

  // ---- audience first, then the lesson
  await call("scene_new", { title: "Chain rule and product rule" });
  await call("scene_settings", { audience: "higher" });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const col = (hex, t) => `\\color{${hex}}{${t}}`;

  // composition boxes: x -> [square] -> x^2 -> [sin] -> sin(x^2)
  const X = (v) => v + 45, Y = 240;
  await call("text_math", { id: "x_in", tex: "x", at: [X(100), Y], size: 60 });
  await call("shape_arrow", { id: "ar1", from: [X(135), Y], to: [X(215), Y], style: { color: M, width: 4 } });
  await call("shape_rect", { id: "box1", at: [X(300), Y], width: 170, height: 130, style: { color: A, width: 5 } });
  await call("text_math", { id: "box1_t", tex: col(A, "(\\,\\cdot\\,)^2"), at: [X(300), Y], size: 60 });
  await call("shape_arrow", { id: "ar2", from: [X(390), Y], to: [X(470), Y], style: { color: M, width: 4 } });
  await call("text_math", { id: "u_mid", tex: "x^2", at: [X(525), Y], size: 60 });
  await call("shape_arrow", { id: "ar3", from: [X(580), Y], to: [X(660), Y], style: { color: M, width: 4 } });
  await call("shape_rect", { id: "box2", at: [X(750), Y], width: 170, height: 130, style: { color: B, width: 5 } });
  await call("text_math", { id: "box2_t", tex: col(B, "\\sin"), at: [X(750), Y], size: 60 });
  await call("shape_arrow", { id: "ar4", from: [X(840), Y], to: [X(920), Y], style: { color: M, width: 4 } });
  await call("text_math", { id: "x_out", tex: "\\sin(x^2)", at: [X(1040), Y], size: 60 });
  await call("text_math", { id: "g_lbl", tex: col(A, "g(x)=x^2"), at: [X(300), 355], size: 40 });
  await call("text_math", { id: "f_lbl", tex: col(B, "f(u)=\\sin u"), at: [X(750), 355], size: 40 });
  const comp = ["x_in", "ar1", "box1", "box1_t", "ar2", "u_mid", "ar3", "box2", "box2_t", "ar4", "x_out", "g_lbl", "f_lbl"];

  await call("text_math", { id: "dg", tex: col(A, "g'(x)=2x"), at: [X(300), 450], size: 46 });
  await call("text_math", { id: "df", tex: col(B, "f'(u)=\\cos u"), at: [X(750), 450], size: 46 });
  await call("text_math", { id: "chain", tex: `\\frac{d}{dx}f(g(x))=${col(B, "f'(g(x))")}\\cdot ${col(A, "g'(x)")}`, at: [640, 570], size: 58 });

  await call("timeline_beat", { id: "C1", start: 0, caption: "$\\sin(x^2)$ is a composition: square first, then take the sine.",
    steps: [fi("x_in", 0, 0.4), fi("ar1", 0.3, 0.4), fi("box1", 0.6, 0.5), fi("box1_t", 0.6, 0.5), fi("ar2", 1.1, 0.4), fi("u_mid", 1.4, 0.4), fi("ar3", 1.8, 0.4), fi("box2", 2.1, 0.5), fi("box2_t", 2.1, 0.5), fi("ar4", 2.6, 0.4), fi("x_out", 2.9, 0.5), fi("g_lbl", 3.2, 0.5), fi("f_lbl", 3.5, 0.5)], min_duration: 5 });
  await call("timeline_beat", { id: "C2", start: "end", caption: "Differentiate each box and multiply: $\\frac{d}{dx}f(g(x))=f'(g(x))\\,g'(x)$.",
    steps: [fi("dg", 0, 0.6), fi("df", 0.8, 0.6), fi("chain", 1.8, 0.8)], min_duration: 6 });

  await call("text_equation", { id: "worked", tex: true, at: [640, 230], size: 72, line_height: 170, lines: [
    `\\frac{d}{dx}\\sin(x^2)=${col(B, "\\cos(x^2)")}\\cdot ${col(A, "2x")}`,
    `=2x\\cos(x^2)`,
  ], align_on: "=" });
  await call("timeline_beat", { id: "C3", start: "end", caption: "For $\\sin(x^2)$ this gives $\\cos(x^2)\\cdot 2x$.",
    steps: [...comp, "dg", "df", "chain"].map((t) => fo(t, 0, 0.5)).concat([fi("worked", 0.7, 0.9)]), min_duration: 7 });

  // graph of sin(x^2) and its derivative
  await call("layout_axes", { id: "ax", x_range: [-2, 2, 1], y_range: [-4, 4, 1], rect: [160, 40, 960, 540], tick_format: "int" });
  await call("graph_function", { id: "gf", on: "ax", expr: "sin(x^2)", style: { color: A, width: 5 } });
  await call("graph_derivative", { id: "gd", of: "gf", style: { color: B, width: 5 } });
  await call("graph_vline", { id: "pk", on: "ax", x: xp, style: { color: M, dash: "dashed" } });
  await call("text_math", { id: "lg1", tex: col(A, "f(x)=\\sin(x^2)"), at: [1000, 80], size: 40 });
  await call("text_math", { id: "lg2", tex: col(B, "f'(x)=2x\\cos(x^2)"), at: [1000, 140], size: 40 });
  await call("timeline_beat", { id: "C4", start: "end", caption: "$f'(x)=0$ exactly at the peaks of $\\sin(x^2)$, such as $x=\\sqrt{\\pi/2}$.",
    steps: [fo("worked", 0, 0.5), fi("ax", 0.6, 0.6), fi("gf", 1.0, 1.2), fi("gd", 2.4, 1.2), fi("lg1", 1.2, 0.5), fi("lg2", 2.6, 0.5), fi("pk", 4.0, 0.6)], min_duration: 7 });

  // product rule: area model
  const cx = 330, cy = 330, W = 300, H = 200, dw = 56, dh = 36;
  await call("shape_rect", { id: "rect_uv", at: [cx, cy], width: W, height: H, style: { color: A, fill: A, fill_opacity: 0.25, width: 4 } });
  await call("shape_rect", { id: "rect_du", at: [cx + W / 2 + dw / 2, cy], width: dw, height: H, style: { color: B, fill: B, fill_opacity: 0.55, width: 3 } });
  await call("shape_rect", { id: "rect_dv", at: [cx, cy - H / 2 - dh / 2], width: W, height: dh, style: { color: G, fill: G, fill_opacity: 0.55, width: 3 } });
  await call("shape_rect", { id: "rect_c", at: [cx + W / 2 + dw / 2, cy - H / 2 - dh / 2], width: dw, height: dh, style: { color: M, fill: M, fill_opacity: 0.3, width: 2 } });
  await call("text_math", { id: "l_u", tex: "u", at: [cx, cy + H / 2 + 40], size: 46 });
  await call("text_math", { id: "l_v", tex: "v", at: [cx - W / 2 - 36, cy], size: 46 });
  await call("text_math", { id: "l_du", tex: col(B, "\\Delta u"), at: [cx + W / 2 + dw / 2, cy + H / 2 + 40], size: 40 });
  await call("text_math", { id: "l_dv", tex: col(G, "\\Delta v"), at: [cx - W / 2 - 36, cy - H / 2 - dh / 2], size: 40 });
  await call("text_equation", { id: "prod", tex: true, at: [900, 250], size: 62, line_height: 130, lines: [
    `(uv)'=${col(B, "u'v")}+${col(G, "uv'")}`,
  ], align_on: "=" });
  await call("text_math", { id: "prod_note", tex: `${col(B, "v\\,\\Delta u")}+${col(G, "u\\,\\Delta v")}\\ \\text{(the strips)}`, at: [900, 390], size: 40 });
  await call("timeline_beat", { id: "P1", start: "end", caption: "For a product the area grows by two strips: $(uv)'=u'v+uv'$.",
    steps: [...["ax", "gf", "gd", "pk", "lg1", "lg2"].map((t) => fo(t, 0, 0.5)), ...["rect_uv", "l_u", "l_v"].map((t) => fi(t, 0.7, 0.6)), fi("rect_du", 1.8, 0.6), fi("l_du", 1.8, 0.6), fi("rect_dv", 2.6, 0.6), fi("l_dv", 2.6, 0.6), fi("rect_c", 3.4, 0.5), fi("prod", 2.4, 0.8), fi("prod_note", 4.4, 0.8)], min_duration: 8 });

  await call("text_equation", { id: "ex", tex: true, at: [900, 520], size: 54, line_height: 110, lines: [
    `(x\\sin x)'=${col(B, "1\\cdot\\sin x")}+${col(G, "x\\cos x")}`,
  ], align_on: "=" });
  await call("timeline_beat", { id: "P2", start: "end", caption: "Example: with $u=x$ and $v=\\sin x$, $(x\\sin x)'=\\sin x+x\\cos x$.",
    steps: [fi("ex", 0.3, 0.9)], min_duration: 6 });

  // ---- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2400) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 500)}`);
  await lintLog("after autofix");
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

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/h03/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/h03.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ runLog }, null, 1));
  c.close();
}
