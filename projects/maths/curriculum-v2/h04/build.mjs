// h04 v2: Optimisation with derivatives (open box from a sheet). Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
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
const A = "#58c4dd", B = "#ffb74d", G = "#81c784", M = "#c9ced6", Y = "#ffd166";

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = (a) => call("cas", a);
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const V = "x*(12-2*x)^2";
  const ex = String(await cas({ op: "expand", expr: V }));
  log(`expand V: ${ex}`);
  assert.ok(ok(await cas({ op: "equivalent", expr: ex, other: "4*x^3-48*x^2+144*x" })), "expanded V");
  const dV = String(await cas({ op: "derivative", expr: V }));
  log(`V' = ${dV}`);
  assert.ok(ok(await cas({ op: "equivalent", expr: dV, other: "12*x^2-96*x+144" })), "V' expanded");
  assert.ok(ok(await cas({ op: "equivalent", expr: dV, other: "12*(x-2)*(x-6)" })), "V' factored");
  const sol = String(await cas({ op: "solve", expr: "12*x^2-96*x+144 = 0", var: "x", lo: 0, hi: 6 }));
  log(`solve: ${sol}`);
  assert.ok(/2/.test(sol) && /6/.test(sol), "roots 2 and 6");
  assert.equal(await num(V, { x: 2 }), 128, "V(2)");
  assert.ok(Math.abs(await num(V, { x: 6 })) < 1e-12, "V(6)=0");
  assert.ok((await num(V, { x: 1.9 })) < 128 && (await num(V, { x: 2.1 })) < 128, "2 is a max (nearby values lower)");
  const d2 = await num("24*x-96", { x: 2 });
  assert.ok(d2 < 0, "V''(2)<0");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: dV })), other: "24*x-96" })), "V''");
  assert.equal(await num("12*x^2-96*x+144", { x: 1 }), 60, "slope at 1");
  assert.equal(await num("12*x^2-96*x+144", { x: 4 }), -48, "slope at 4");
  log("CAS ok");

  // ---- audience first, then the lesson
  await call("scene_new", { title: "Optimisation with derivatives" });
  await call("scene_settings", { audience: "higher" });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const col = (hex, t) => `\\color{${hex}}{${t}}`;

  // sheet: 12 x 12, 34 px per unit; corners of side x = 2 (68 px)
  const s = 40, cx = 330, cy = 335, W = 12 * s, q = 2 * s;
  await call("shape_rect", { id: "sheet", at: [cx, cy], width: W, height: W, style: { color: A, fill: A, fill_opacity: 0.22, width: 5 } });
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([dx, dy], i) => ({ id: `cut${i}`, p: [cx + dx * (W / 2 - q / 2), cy + dy * (W / 2 - q / 2)] }));
  for (const k of corners) await call("shape_rect", { id: k.id, at: k.p, width: q, height: q, style: { color: B, fill: B, fill_opacity: 0.55, width: 3, dash: "dashed" } });
  await call("text_math", { id: "l_x", tex: col(B, "x"), at: [corners[0].p[0], corners[0].p[1]], size: 44 });
  await call("text_math", { id: "l_12", tex: "12", at: [cx, cy - W / 2 - 34], size: 44 });
  await call("text_math", { id: "l_b", tex: col(A, "12-2x"), at: [cx, cy + W / 2 + 36], size: 44 });
  const sheet = ["sheet", "cut0", "cut1", "cut2", "cut3", "l_x", "l_12", "l_b"];

  await call("text_equation", { id: "dims", tex: true, at: [990, 330], size: 72, line_height: 140, lines: [`h=${col(B, "x")}`, `b=${col(A, "12-2x")}`], align_on: "=" });
  await call("text_math", { id: "vform", tex: `V(x)=${col(B, "x")}${col(A, "(12-2x)^2")}`, at: [990, 120], size: 54 });
  await call("text_equation", { id: "dform", tex: true, at: [990, 290], size: 46, line_height: 100, lines: [`V'(x)=12x^2-96x+144`, `=12(x-2)(x-6)`], align_on: "=" });
  await call("text_equation", { id: "sol", tex: true, at: [1000, 500], size: 50, line_height: 90, lines: [`x=${col(Y, "2")}\\ \\text{or}\\ x=6`, `V(${col(Y, "2")})=${col(Y, "128")}`], align_on: "=" });

  await call("timeline_beat", { id: "S1", start: 0, caption: "Cut a square of side $x$ from each corner of a 12 cm sheet, then fold up the sides.",
    steps: [fi("sheet", 0, 0.6), fi("l_12", 0.4, 0.5), ...["cut0", "cut1", "cut2", "cut3"].map((t, i) => fi(t, 0.9 + 0.25 * i, 0.4)), fi("l_x", 1.9, 0.5), fi("l_b", 2.4, 0.5), fi("dims", 3.0, 0.8)], min_duration: 6 });
  await call("timeline_beat", { id: "S2", start: "end", caption: "The box has height $x$ and a square base of side $12-2x$, so $V(x)=x(12-2x)^2$.",
    steps: [fo("dims", 0, 0.5), fi("vform", 0.7, 0.9)], min_duration: 6 });

  // graph of V(x) with tangents
  await call("layout_axes", { id: "ax", x_range: [0, 6, 1], y_range: [0, 160, 40], rect: [90, 50, 600, 490], tick_format: "int" });
  await call("graph_function", { id: "gv", on: "ax", expr: V, style: { color: A, width: 6 } });
  await call("graph_tangent", { id: "t1", graph: "gv", x: 1, length: 190, style: { color: G, width: 4 } });
  await call("graph_tangent", { id: "t3", graph: "gv", x: 4, length: 260, style: { color: "#ef5350", width: 5 } });
  await call("graph_point_on", { id: "p1", graph: "gv", x: 1, radius: 7, style: { color: G, fill: G } });
  await call("graph_point_on", { id: "p3", graph: "gv", x: 4, radius: 7, style: { color: "#ef5350", fill: "#ef5350" } });
  await call("graph_tangent", { id: "t2", graph: "gv", x: 2, length: 220, style: { color: Y, width: 5 } });
  await call("graph_point_on", { id: "pk", graph: "gv", x: 2, radius: 9, style: { color: Y, fill: Y } });
  await call("graph_vline", { id: "vl", on: "ax", x: 2, style: { color: M, dash: "dashed", width: 3 } });
  await call("text_label", { id: "pk_lbl", target: "pk", text: "max", side: "above" });
  await call("timeline_beat", { id: "S3", start: "end", caption: "Plot $V$. Before the peak the tangent slopes up, after it the tangent slopes down.",
    steps: [...sheet.map((t) => fo(t, 0, 0.5)), fi("ax", 0.6, 0.6), fi("gv", 1.1, 1.4), fi("t1", 2.8, 0.6), fi("p1", 2.8, 0.6), fi("t3", 3.6, 0.6), fi("p3", 3.6, 0.6)], min_duration: 7 });
  await call("timeline_beat", { id: "S4", start: "end", caption: "At the maximum the tangent is flat, so $V'(x)=0$.",
    steps: [fi("t2", 0, 0.7), fi("pk", 0.5, 0.5), fi("vl", 1.0, 0.5), fi("pk_lbl", 1.2, 0.5), fi("dform", 1.8, 1.0)], min_duration: 6 });
  await call("timeline_beat", { id: "S5", start: "end", caption: "$V'(x)=12(x-2)(x-6)$ is zero at $x=2$, which gives the largest volume, $128\\,\\text{cm}^3$.",
    steps: [fi("sol", 0.3, 1.0)], min_duration: 7 });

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

  const sheetImg = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheetImg.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheetImg).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/h04/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/h04.mp4" });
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
