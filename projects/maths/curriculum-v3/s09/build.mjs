// v3 s09: Vectors: addition and scalar multiples (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s09");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1500) });
  return r;
};
const checks = [];
const HEX = { u: "#58c4dd", v: "#ffd166", sum: "#81c784", w: "#ba68c8", kw: "#ff8a65" };
try {
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "linear", "recipes", "geometry"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const num = async (expr, y, vars = {}, tol = 1e-9) => {
    const s = await cas({ op: "evaluate", expr, vars });
    let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; }
    if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?(e-?\d+)?/i)?.[0]);
    checks.push({ expr, v, y });
    if (Math.abs(v - y) > tol) throw new Error(`${expr} = ${v}, want ${y}`);
  };
  // u=(3,1), v=(2,3), u+v=(5,4); w=(2,1)
  await num("3+2", 5); await num("1+3", 4); await num("2+3", 5); await num("3+1", 4);
  await num("2*2", 4); await num("2*1", 2); await num("0.5*2", 1); await num("0.5*1", 0.5);
  await num("-1*2", -2); await num("-1*1", -1); await num("-2*2", -4); await num("-2*1", -2);
  await num("sqrt((2*2)^2+2^2)", 2 * Math.sqrt(5)); await num("2*sqrt(2^2+1^2)", 2 * Math.sqrt(5));
  const so = await cas({ op: "solve", expr: "2*k = 4", var: "k" });
  if (!/2/.test(String(so))) throw new Error("solve " + so);
  checks.push({ op: "solve", s: String(so).slice(0, 100) });
  log("cas ok", checks.length);

  await call("var_add", { name: "s", value: 0 });
  await call("var_add", { name: "k", value: 1 });
  await call("var_add", { name: "m", value: 0 });
  await call("layout_axes", { id: "sp", x_range: [0, 6, 1], y_range: [0, 5, 1], rect: [40, 40, 780, 560] });
  await call("layout_axes", { id: "sq", x_range: [-5, 6, 1], y_range: [-2, 5, 1], rect: [30, 50, 790, 560] });
  const V = (id, comp, color, width = 7, from, extra = {}, space = "sp") =>
    call("shape_vector", { id, space, components: comp, ...(from ? { from } : {}), style: { color, width, ...extra } });
  const SEG = (id, f, t, color, width = 3, extra = {}, space = "sp") =>
    call("shape_segment", { id, from: f, to: t, space, style: { color, width, ...extra } });
  const gridIds = [], gridQ = [];
  for (let x = 1; x <= 6; x++) { await SEG("gx" + x, [x, 0], [x, 5], "#8892a6", 1.5, { opacity: 0.18 }); gridIds.push("gx" + x); }
  for (let y = 1; y <= 5; y++) { await SEG("gy" + y, [0, y], [6, y], "#8892a6", 1.5, { opacity: 0.18 }); gridIds.push("gy" + y); }
  for (let x = -5; x <= 6; x++) if (x) { await SEG("qx" + (x + 5), [x, -2], [x, 5], "#8892a6", 1.5, { opacity: 0.15 }, "sq"); gridQ.push("qx" + (x + 5)); }
  for (let y = -2; y <= 5; y++) if (y) { await SEG("qy" + (y + 2), [-5, y], [6, y], "#8892a6", 1.5, { opacity: 0.15 }, "sq"); gridQ.push("qy" + (y + 2)); }
  // addition scene
  await V("u", [3, 1], HEX.u, 9);
  await V("v", [2, 3], HEX.v, 9, ["3*s", "1*s"]);
  await V("vg", [2, 3], HEX.v, 4, [0, 0], { dash: [8, 8], opacity: 0.5 });
  await V("sumv", [5, 4], HEX.sum, 10);
  await V("ug", [3, 1], HEX.u, 4, [2, 3], { dash: [8, 8], opacity: 0.6 });
  await V("u2", [3, 1], HEX.u, 9, ["2*m", "3*m"]);
  await SEG("pj1", [3, 1], [5, 4], HEX.v, 3, { dash: [8, 8] });
  const D = { dash: [6, 6] };
  await SEG("ulx", [0, 0], [3, 0], HEX.u, 5, D); await SEG("uly", [3, 0], [3, 1], HEX.u, 5, D);
  await SEG("vlx", [3, 1], [5, 1], HEX.v, 5, D); await SEG("vly", [5, 1], [5, 4], HEX.v, 5, D);
  const L = (id, tex, at, color, size = 44, space = "sp") => call("text_math", { id, tex, space, at, size, color });
  await L("lu", "\\vec{u}", [1.4, 0.85], HEX.u);
  await L("lv", "\\vec{v}", [4.5, 1.9], HEX.v);
  await L("ls", "\\vec{u}+\\vec{v}", [3.0, 4.4], HEX.sum, 46);
  // scaling scene
  await V("w", [2, 1], HEX.w, 6, undefined, { dash: [10, 8] }, "sq");
  await V("kw", ["2*k", "k"], HEX.kw, 9, undefined, {}, "sq");
  await V("g2", [4, 2], HEX.kw, 4, undefined, { dash: [8, 8], opacity: 0.45 }, "sq");
  await V("g5", [1, 0.5], HEX.kw, 4, undefined, { dash: [8, 8], opacity: 0.45 }, "sq");
  await V("gm", [-2, -1], HEX.kw, 4, undefined, { dash: [8, 8], opacity: 0.45 }, "sq");
  await L("lw", "\\vec{w}", [2.3, 1.55], HEX.w, 44, "sq");
  await L("l2", "2\\vec{w}", [4.5, 2.6], HEX.kw, 36, "sq");
  await L("l5", "\\tfrac12\\vec{w}", [0.5, 0.95], HEX.kw, 32, "sq");
  await L("lm", "-\\vec{w}", [-2.3, -1.6], HEX.kw, 36, "sq");
  await call("ui_slider", { id: "ks", var: "k", min: -2, max: 3, at: [900, 110], width: 330, name: "k" });
  const T = (id, tex, y, color, size = 52) => call("text_math", { id, tex, at: [1050, y], size, color });
  await T("a1", "\\color{" + HEX.u + "}{\\vec{u}=(3,\\ 1)}", 120, HEX.u);
  await T("a2", "\\color{" + HEX.v + "}{\\vec{v}=(2,\\ 3)}", 210, HEX.v);
  await T("a3", "\\color{" + HEX.sum + "}{\\vec{u}+\\vec{v}}", 330, HEX.sum);
  await T("a4", "=(3+2,\\ 1+3)", 410, "#ffffff", 46);
  await T("a5", "=(5,\\ 4)", 495, HEX.sum, 58);
  await T("a6", "\\vec{v}+\\vec{u}=(5,\\ 4)", 580, HEX.v, 46);
  await T("k1", "\\color{" + HEX.w + "}{\\vec{w}=(2,\\ 1)}", 250, HEX.w);
  await T("k2", "\\color{" + HEX.kw + "}{k\\vec{w}=(2k,\\ k)}", 390, HEX.kw);
  await T("k3", "k=-1:\\ (-2,\\ -1)", 530, HEX.kw, 42);
  // recap: two small diagrams + equations
  await call("layout_axes", { id: "sr", x_range: [0, 6, 1], y_range: [0, 5, 1], rect: [70, 30, 380, 300] });
  await call("layout_axes", { id: "st", x_range: [-5, 6, 1], y_range: [-2, 5, 1], rect: [610, 30, 620, 300] });
  await V("ur", [3, 1], HEX.u, 6, undefined, {}, "sr"); await V("vr", [2, 3], HEX.v, 6, [3, 1], {}, "sr"); await V("sr_", [5, 4], HEX.sum, 7, undefined, {}, "sr");
  await V("wr", [2, 1], HEX.w, 5, undefined, { dash: [8, 6] }, "st");
  await V("r2", [4, 2], HEX.kw, 5, undefined, {}, "st"); await V("r5", [1, 0.5], HEX.kw, 5, undefined, {}, "st"); await V("rm", [-2, -1], HEX.kw, 5, undefined, {}, "st");
  await call("text_math", { id: "s1", tex: `\\color{${HEX.sum}}{\\vec{u}+\\vec{v}} = (3+2,\\ 1+3) = (5,\\ 4)`, at: [640, 480], size: 56 });
  await call("text_math", { id: "s2", tex: `\\color{${HEX.kw}}{k\\vec{w}} = (k\\cdot 2,\\ k\\cdot 1)`, at: [640, 560], size: 56 });
  await call("text_math", { id: "s3", tex: "\\text{Add the components. Scale every component.}", at: [640, 625], size: 38 });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, at, duration = 2.5) => ({ tool: "anim_tween_var", args: { var: v, to, duration }, at });
  const pulse = (target, at) => ({ tool: "anim_pulse", args: { target }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "A vector has a size and a direction. Slide $\\vec{v}$ so its tail sits on the tip of $\\vec{u}$.", [
    dr("sp", 0, 0.4), ...gridIds.map((g) => dr(g, 0, 0.4)), dr("u", 0, 0.6), fi("lu", 0.6), fi("a1", 0.6), dr("ulx", 0.8, 0.5), dr("uly", 1.2, 0.4),
    dr("vg", 1.4, 0.5), fi("a2", 1.6), dr("v", 1.6, 0.5), fi("lv", 2.0),
    tw("s", 1, 2.4, 2.5), dr("vlx", 5.0, 0.5), dr("vly", 5.4, 0.5),
  ], { min_duration: 7 });
  await beat("B2", "Tip to tail. The sum $\\vec{u}+\\vec{v}$ runs from the very start to the very end.", [
    dr("sumv", 0, 1.0), fi("ls", 0.8), fi("ug", 1.2), dr("pj1", 1.4, 0.5), fi("a3", 2.0),
  ], { min_duration: 5 });
  await beat("B3", "The legs are components: 3 right, 1 up; then 2 right, 3 up.", [
    pulse("vlx", 0.2), wr("a4", 0.4, 1.2), pulse("uly", 1.2), pulse("vly", 1.4), wr("a5", 1.8, 1.0),
  ], { min_duration: 6 });
  await beat("B3b", "Swap the order: slide $\\vec{u}$ onto $\\vec{v}$'s tip. Same landing, $(5,4)$.", [
    dr("u2", 0, 0.4), tw("m", 1, 0.5, 2.5), wr("a6", 3.0, 1.5),
  ], { min_duration: 7 });
  await beat("B4", "Multiply by a number $k$: $\\vec{w}$ stretches or shrinks along the same line.", [
    ...["sp", "u", "v", "vg", "sumv", "ug", "u2", "pj1", "ulx", "uly", "vlx", "vly", "lu", "lv", "ls", "a1", "a2", "a3", "a4", "a5", "a6", ...gridIds].map((t) => fo(t, 0, 0.4)),
    dr("sq", 0.3, 0.5), ...gridQ.map((g) => dr(g, 0.3, 0.5)),
    dr("w", 0.8, 0.6), fi("lw", 1.2), dr("kw", 1.2, 0.6), fi("ks_track", 1.8), fi("ks_knob", 1.8), fi("ks_label", 1.8),
    wr("k1", 1.8, 0.8), wr("k2", 2.6, 1.2), tw("k", 2, 3.4, 1.6), fi("g2", 4.6, 0.5), fi("l2", 4.8), tw("k", 0.5, 5.2, 1.6), fi("g5", 6.5, 0.5), fi("l5", 6.7),
  ], { min_duration: 9 });
  await beat("B5", "A negative $k$ flips the vector to point the opposite way. The whole family sits on one line.", [
    tw("k", -1, 0.3, 2.4), fi("gm", 2.4, 0.5), fi("lm", 2.6), wr("k3", 2.6, 1.2), tw("k", 1, 4.6, 1.6),
  ], { min_duration: 7 });
  await beat("B6", "Add vectors by adding components. Scale a vector by scaling each component.", [
    ...["sq", "w", "kw", "g2", "g5", "gm", "lw", "l2", "l5", "lm", "ks_track", "ks_knob", "ks_label", "k1", "k2", "k3", ...gridQ].map((t) => fo(t, 0, 0.4)),
    dr("sr", 0.2, 0.5), dr("ur", 0.4, 0.5), dr("vr", 0.7, 0.5), dr("sr_", 1.0, 0.5),
    dr("st", 0.2, 0.5), dr("wr", 0.4, 0.5), dr("r2", 0.7, 0.4), dr("r5", 0.9, 0.4), dr("rm", 1.1, 0.4),
    wr("s1", 1.0, 1.4), wr("s2", 2.2, 1.4), wr("s3", 3.6, 1.2),
  ], { min_duration: 6.5 });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 400)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  const l2 = await lintLog("after retime");
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2, null, 1));
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  if (!process.argv.includes("--sheet-only")) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s09/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s09.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done", l2.data?.clean);
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
