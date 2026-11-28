// h04 v3: Optimisation with derivatives (open box from a 12 cm sheet), audience higher. Only prayog-mcp tool calls.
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
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : JSON.stringify(r).slice(0, 600) });
  return r;
};
const A = "#58c4dd", B = "#ffb74d", Y = "#ffd166", G = "#81c784", R = "#ef5350";

try {
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = (a) => call("cas", a);
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const V = "x*(12-2*x)^2";
  const ex = String(await cas({ op: "expand", expr: V }));
  assert.ok(ok(await cas({ op: "equivalent", expr: ex, other: "4*x^3-48*x^2+144*x" })), "expanded V");
  const dV = String(await cas({ op: "derivative", expr: V }));
  assert.ok(ok(await cas({ op: "equivalent", expr: dV, other: "12*x^2-96*x+144" })), "V' expanded");
  assert.ok(ok(await cas({ op: "equivalent", expr: dV, other: "12*(x-2)*(x-6)" })), "V' factored");
  const sol = String(await cas({ op: "solve", expr: "12*x^2-96*x+144 = 0", var: "x", lo: 0, hi: 6 }));
  assert.ok(/2/.test(sol) && /6/.test(sol), "roots 2 and 6");
  assert.equal(await num(V, { x: 2 }), 128, "V(2)");
  assert.equal(await num("(12-2*x)^2*x", { x: 2 }), 128, "8*8*2");
  assert.ok(Math.abs(await num(V, { x: 6 })) < 1e-12, "V(6)=0");
  assert.equal(await num("12*x^2-96*x+144", { x: 4 }), -48, "slope at 4 (live readout)");
  assert.equal(await num("12*(x-2)*(x-6)", { x: 1 }), 60, "slope at 1");
  assert.ok((await num("24*x-96", { x: 2 })) < 0, "V''(2)<0 max");
  log("CAS ok");

  await call("scene_new", { title: "Optimisation with derivatives" });
  await call("scene_settings", { audience: "higher" });
  await call("var_add", { name: "s", value: 1 });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const tw = (to, at, duration) => ({ tool: "anim_tween_var", args: { var: "s", to, duration }, at });
  const col = (hex, t) => `\\color{${hex}}{${t}}`;

  // sheet (12 units x 36 px), left half
  const u = 36, cx = 290, cy = 315, W = 12 * u, L = cx - W / 2, T = cy - W / 2, Rr = cx + W / 2, Bb = cy + W / 2;
  await call("shape_rect", { id: "sheet", at: [cx, cy], width: W, height: W, style: { color: A, fill: A, fill_opacity: 0.18, width: 5 } });
  const sq = (id, x0, y0, sx, sy, color, fo_) => call("shape_polygon", { id, points: [[x0, y0], [x0 + sx, y0], [x0 + sx, y0 + sy], [x0, y0 + sy]].map(([a, b]) => [a, b]), style: { color, fill: color, fill_opacity: fo_, width: 3, dash: "dashed" } });
  // corner squares follow s (side s*u): expressions as strings
  const E = (n, k) => `${n}${k >= 0 ? "+" : "-"}${Math.abs(k)}*s`;
  const corner = (id, ox, oy, dx, dy) => call("shape_polygon", { id, points: [[ox, oy], [E(ox, dx * u), oy], [E(ox, dx * u), E(oy, dy * u)], [ox, E(oy, dy * u)]], style: { color: B, fill: B, fill_opacity: 0.6, width: 3, dash: "dashed" } });
  await corner("k0", L, T, 1, 1);
  await corner("k1", Rr, T, -1, 1);
  await corner("k2", Rr, Bb, -1, -1);
  await corner("k3", L, Bb, 1, -1);
  await call("text_math", { id: "l12", tex: "12", at: [cx, T - 24], size: 38 });
  await call("text_math", { id: "lx", tex: col(B, "x"), at: [L - 26, T + 40], size: 34 });
  await call("text_math", { id: "lb", tex: col(A, "12-2x"), at: [cx, Bb + 44], size: 42 });
  await call("text_add", { id: "head", text: "Optimisation: the biggest open box", at: [cx + 340, 34], size: 34 });
  await call("text_value", { id: "rd", template: "x = {s:.1f}     V = {s*(12-2*s)^2:.0f}", at: [cx, Bb + 88], size: 38 });
  const sheetIds = ["sheet", "k0", "k1", "k2", "k3", "l12", "rd", "lx", "lb"];

  // graph, right half
  await call("layout_axes", { id: "ax", x_range: [0, 6, 1], y_range: [0, 160, 40], rect: [590, 60, 650, 520], tick_format: "int" });
  await call("graph_function", { id: "gv", on: "ax", expr: V, style: { color: A, width: 6 } });
  await call("graph_point_on", { id: "dot", graph: "gv", x: "s", radius: 10, style: { color: Y, fill: Y } });
  await call("graph_tangent", { id: "tg", graph: "gv", x: "s", length: 220, style: { color: Y, width: 5 } });
  await call("text_math", { id: "vlab", tex: `V(x)=${col(B, "x")}${col(A, "(12-2x)^2")}`, at: [1030, 110], size: 50 });
  await call("text_value", { id: "slope", template: "slope V' = {12*(s-2)*(s-6):.0f}", at: [1085, 195], size: 38 });

  // derivation, left half (replaces the sheet while we solve)
  await call("text_equation", { id: "dform", tex: true, at: [920, 230], size: 52, line_height: 120, lines: [`V'(x)=12x^2-96x+144`, `=12(x-2)(x-6)`], align_on: "=" });
  await call("text_equation", { id: "sol", tex: true, at: [920, 470], size: 60, line_height: 100, lines: [`x=${col(Y, "2")}\\ \\text{or}\\ x=6`, `V(${col(Y, "2")})=${col(Y, "128")}`], align_on: "=" });
  await call("text_math", { id: "dims", tex: `8\\times 8\\times ${col(B, "2")}=${col(Y, "128")}\\ \\text{cm}^3`, at: [cx, Bb + 88], size: 42 });

  const gids = ["ax", "gv", "dot", "tg", "vlab", "slope"];
  await call("timeline_beat", { id: "S1", start: 0, caption: "Cut a square of side $x$ from each corner of a 12 cm sheet.", min_duration: 5,
    steps: [fi("head", 0, 0.4), fi("sheet", 0, 0.6), fi("l12", 0.3, 0.5), fi("k0", 0.8, 0.4), fi("k1", 1.0, 0.4), fi("k2", 1.2, 0.4), fi("k3", 1.4, 0.4), fi("rd", 1.9, 0.5), fi("lx", 1.9, 0.5), fi("ax", 0.4, 0.8),
      { tool: "anim_pulse", args: { target: "k0" }, at: 2.6 }] });
  await call("timeline_beat", { id: "S2", start: "end", caption: "Fold up the sides to make a box. Bigger corners give a taller box, but a smaller base.", min_duration: 8,
    steps: [fi("dot", 0, 0.4), tw(4, 0.3, 3.2), tw(0.5, 3.8, 3.0), tw(2, 7, 1.0)] });
  await call("timeline_beat", { id: "S2b", start: "end", caption: "Height $x$, base side $12-2x$: so the volume is $V(x)=x(12-2x)^2$.", min_duration: 6,
    steps: [fi("lb", 0, 0.6), { tool: "anim_pulse", args: { target: "lx" }, at: 0.8 }, { tool: "anim_pulse", args: { target: "lb" }, at: 1.6 }, fi("vlab", 2.4, 0.9)] });
  await call("timeline_beat", { id: "S3", start: "end", caption: "Plot the volume as $x$ slides: it rises, peaks, then falls back to zero.", min_duration: 10,
    steps: [{ tool: "anim_draw", args: { target: "gv", duration: 2.0 }, at: 0.2 }, fi("dot", 1.4, 0.4), tw(0.1, 1.4, 0.3), tw(5.5, 2.0, 5.0)] });
  await call("timeline_beat", { id: "S4", start: "end", caption: "Slide back: the tangent flattens at the peak, so $V'(x)=0$.", min_duration: 11,
    steps: [fi("tg", 0, 0.5), fi("slope", 0.4, 0.5), tw(2, 1.0, 7.0), { tool: "anim_pulse", args: { target: "dot", factor: 1.8 }, at: 8.2 }, { tool: "anim_highlight", args: { target: "slope", style: "box", color: Y }, at: 8.4 }] });
  await call("timeline_beat", { id: "S5", start: "end", caption: "Differentiate and factor: $V'(x)=12(x-2)(x-6)$ is zero at $x=2$ or $x=6$.", min_duration: 8,
    steps: [...gids.map((t) => fo(t, 0, 0.6)), { tool: "anim_write", args: { target: "dform", duration: 2.5 }, at: 0.8 }, fi("sol", 4.0, 0.8)] });
  await call("timeline_beat", { id: "S6", start: "end", caption: "$x=6$ gives no box at all, so $x=2$ is the maximum.", min_duration: 8,
    steps: [fo("rd", 0, 0.4), fi("dims", 0.5, 0.8), { tool: "anim_pulse", args: { target: "dims", factor: 1.2 }, at: 1.8 }, { tool: "anim_highlight", args: { target: "sol", style: "box", color: Y }, at: 2.4 }] });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2400) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2, null, 1));
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheetImg = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheetImg.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/h04/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/h04.mp4" });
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
