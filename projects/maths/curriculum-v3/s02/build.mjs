// v3 s02: Function transformations (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s02");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1000) });
  return r;
};
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  // ---------------- CAS: f(x) = x^2 - 2x
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const eqv = async (e, o) => { const s = await cas({ op: "equivalent", expr: e, other: o }); const ok = /true|equivalent/i.test(s) && !/not equivalent|false/i.test(s); checks.push({ op: "equivalent", e, o, ok, s: s.slice(0, 160) }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${s}`); };
  const ev = async (expr, vars) => { const s = await cas({ op: "evaluate", expr, ...(vars ? { vars } : {}) }); let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; } if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?/)?.[0]); checks.push({ op: "evaluate", expr, vars, v }); return v; };
  const want = async (expr, x, y) => { const v = await ev(expr, { x }); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} at ${x} = ${v}, want ${y}`); };
  const F = (u) => `(${u})^2-2*(${u})`;
  await eqv(F("x"), "x^2-2*x");
  await want(F("x"), 0, 0); await want(F("x"), 2, 0); await want(F("x"), 1, -1);
  await eqv(F("x-3"), "x^2-8*x+15");
  await want(F("x-3"), 3, 0); await want(F("x-3"), 5, 0); await want(F("x-3"), 4, -1);
  await eqv(`${F("x")}+2`, "x^2-2*x+2");
  await want(`${F("x")}+2`, 1, 1);
  await eqv(`2*(${F("x")})`, "2*x^2-4*x");
  await want(`2*(${F("x")})`, 1, -2); await want(`2*(${F("x")})`, 3, 6); await want(F("x"), 3, 3);
  await eqv(`-(${F("x")})`, "-x^2+2*x");
  await want(`-(${F("x")})`, 1, 1);
  await eqv(F("-x"), "x^2+2*x");
  await want(F("-x"), -1, -1); await want(F("-x"), -2, 0);
  const so = await cas({ op: "solve", expr: "x^2-8*x+15", var: "x" }); checks.push({ op: "solve", s: so.slice(0, 200) }); if (!/3/.test(so) || !/5/.test(so)) throw new Error("solve " + so);
  log("cas checks ok", checks.length);

  // ---------------- objects
  for (const [n, v] of [["H", 0], ["K", 0], ["S", 1], ["R", 1], ["X", 1]]) await call("var_add", { name: n, value: v });
  await call("layout_axes", { id: "ax", x_range: [-4, 6, 1], y_range: [-3, 7, 1], rect: [30, 80, 760, 520], tick_format: "int" });
  await call("graph_function", { id: "fG", on: "ax", expr: "x^2-2*x", style: { color: "a", width: 6 } });
  const g = (id, expr) => call("graph_function", { id, on: "ax", expr, style: { color: "accent", width: 6 } });
  await g("gH", "(x-H)^2-2*(x-H)");
  await g("gK", "x^2-2*x+K");
  await g("gS", "S*(x^2-2*x)");
  await g("gR", "R*(x^2-2*x)");
  await g("gX", "(X*x)^2-2*(X*x)");
  const CX = 1030;
  const lab = (id, tex) => call("text_math", { id, tex, at: [CX, 170], size: 72 });
  const note = (id, tex) => call("text_math", { id, tex, at: [CX, 280], size: 44, color: "muted" });
  const res = (id, tex) => call("text_math", { id, tex, at: [CX, 380], size: 48, color: "good" });
  await lab("lf", `\\color{a}{f(x) = x^2 - 2x}`);
  await note("nf", `\\text{lowest point } (1,\\,-1)`);
  await lab("l1", `\\color{accent}{g(x) = f(x \\id{m}{- 3})}`);
  await note("n1", `\\text{replace } x \\text{ by } x-3`);
  await res("e1", `(1,-1) \\to (4,-1)`);
  await lab("l2", `\\color{accent}{g(x) = f(x) \\id{m}{+ 2}}`);
  await note("n2", `\\text{add 2 to every output}`);
  await res("e2", `(1,-1) \\to (1,1)`);
  await lab("l3", `\\color{accent}{g(x) = \\id{m}{2}\\,f(x)}`);
  await note("n3", `\\text{double every output}`);
  await res("e3", `f(3)=3 \\to g(3)=6`);
  await lab("l4", `\\color{accent}{g(x) = \\id{m}{-}f(x)}`);
  await note("n4", `\\text{flip the sign of every output}`);
  await res("e4", `\\text{lowest } (1,-1) \\to \\text{highest } (1,1)`);
  await lab("l5", `\\color{accent}{g(x) = f(\\id{m}{-}x)}`);
  await note("n5", `\\text{flip the sign of every input}`);
  await res("e5", `(1,-1) \\to (-1,-1)`);
  for (const [id, v, mn, mx, nm] of [["sH", "H", 0, 3, "h"], ["sK", "K", 0, 2, "k"], ["sS", "S", 1, 2, "a"], ["sR", "R", -1, 1, "a"], ["sX", "X", -1, 1, "b"]])
    await call("ui_slider", { id, var: v, min: mn, max: mx, at: [850, 520], width: 360, name: nm, style: { color: "accent" } });
  await call("text_math", { id: "q", tex: `y = f(x) \\;\\longrightarrow\\; y = ?`, at: [1030, 330], size: 56 });
  const recs = [["f(x - h)","moves right by h"],["f(x) + k","moves up by k"],["a\\,f(x)","stretches by a"],["-f(x)","flips upside down"],["f(-x)","flips left-right"]];
  for (let i = 0; i < 5; i++) await call("text_math", { id: "r" + (i + 1), tex: `\\color{accent}{${recs[i][0]}} \\;\\text{${recs[i][1]}}`, at: [1040, 170 + i * 95], size: 40 });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, at, duration = 1.6) => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease: "smooth" }, at });
  const hl = (target, parts, at) => ({ tool: "anim_highlight", args: { target, parts, color: "warn", duration: 1.0 }, at });
  const sl = (id) => [fi(`${id}_track`, 0.3), fi(`${id}_knob`, 0.3), fi(`${id}_label`, 0.3)];
  const slo = (id) => [fo(`${id}_track`, 0), fo(`${id}_knob`, 0), fo(`${id}_label`, 0)];
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const B = (id, cap, prev, gNew, labId, noteId, eId, sld, v, to, d = 1.6) => beat(id, cap, [
    ...prev, fi(gNew, 0.1, 0.2), fi(labId, 0.4, 0.6), fi(noteId, 1.4), ...sl(sld), tw(v, to, 1.6, d), fi(eId, 3.4), hl(labId, ["m"], 2.4),
  ], { min_duration: 5.5 });

  await beat("B1", "How do you move, stretch and flip a graph without redrawing it?", [
    dr("ax", 0, 0.5), dr("fG", 0.1, 0.9), fi("q", 1.2, 0.6),
  ], { min_duration: 4 });
  await beat("B2", "Start with $f(x)=x^2-2x$. We will move this one parabola around.", [
    fo("q", 0), fi("lf", 0.4, 0.6), fi("nf", 1.2),
  ], { min_duration: 4 });
  await B("B3", "Shift: $f(x-3)$ slides the graph 3 to the right.", [fo("lf", 0), fo("nf", 0)], "gH", "l1", "n1", "e1", "sH", "H", 3);
  await B("B4", "Shift: $f(x)+2$ lifts the graph 2 up.", [fo("gH", 0), fo("l1", 0), fo("n1", 0), fo("e1", 0), ...slo("sH")], "gK", "l2", "n2", "e2", "sK", "K", 2);
  await B("B5", "Stretch: $2f(x)$ doubles every height.", [fo("gK", 0), fo("l2", 0), fo("n2", 0), fo("e2", 0), ...slo("sK")], "gS", "l3", "n3", "e3", "sS", "S", 2);
  await B("B6", "Reflect: $-f(x)$ flips the graph upside down, across the x-axis.", [fo("gS", 0), fo("l3", 0), fo("n3", 0), fo("e3", 0), ...slo("sS")], "gR", "l4", "n4", "e4", "sR", "R", -1, 2.0);
  await B("B7", "Reflect: $f(-x)$ flips it left to right, across the y-axis.", [fo("gR", 0), fo("l4", 0), fo("n4", 0), fo("e4", 0), ...slo("sR")], "gX", "l5", "n5", "e5", "sX", "X", -1, 2.0);
  const ghost = (g, at) => ({ tool: "anim_opacity", args: { target: g, from: 1, to: 0.4, duration: 0.5 }, at });
  await beat("B8", "Inside the bracket changes $x$, outside changes $y$.", [
    fo("gX", 0), fo("l5", 0), fo("n5", 0), fo("e5", 0), ...slo("sX"),
    ...["gH","gK","gS","gR","gX"].flatMap((g, i) => [fi(g, 0.6 + i * 1.0, 0.3), ghost(g, 1.0 + i * 1.0)]),
    ...[1,2,3,4,5].map((n, i) => fi("r" + n, 0.6 + i * 1.0, 0.6)),
    ...[1,2,3,4,5].map((n, i) => ({ tool: "anim_pulse", args: { target: "r" + n, duration: 0.6 }, at: 1.3 + i * 1.0 })),
  ], { min_duration: 7 });

  // ---------------- quality loop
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
  const lastLint = await lintLog("after retime");
  writeFileSync(join(here, "lint.json"), JSON.stringify(lastLint, null, 1));
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s02/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s02.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
