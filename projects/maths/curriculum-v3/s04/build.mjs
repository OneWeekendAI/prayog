// v3 s04: Unit circle and sine/cosine graphs (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s04");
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
const TAU = 2 * Math.PI;
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Unit circle and sine/cosine graphs" } });
  writeFileSync(join(here, "_prompt.txt"), JSON.stringify(pr, null, 1));
  for (const [uri, f] of [["prayog://catalog", "_catalog.txt"], ["prayog://style-guide", "_style-guide.txt"]]) {
    const r = await c.request("resources/read", { uri });
    writeFileSync(join(here, f), r.contents.map((x) => x.text).join("\n"));
  }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "linear"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  // ---------------- CAS
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const eqv = async (e, o) => { const r = await cas({ op: "equivalent", expr: e, other: o }); const ok = /true|equivalent/i.test(r) && !/not equiv|false/i.test(r); checks.push({ e, o, ok, r: r.slice(0, 120) }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const want = async (expr, y) => {
    const s = await cas({ op: "evaluate", expr, vars: { x: 0 } });
    let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; }
    if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?(e-?\d+)?/i)?.[0]);
    checks.push({ expr, v, y });
    if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`);
  };
  await eqv("cos(x)^2 + sin(x)^2", "1");
  await eqv("sin(x + 2*pi)", "sin(x)");
  await eqv("cos(x + 2*pi)", "cos(x)");
  await eqv("cos(x)", "sin(x + pi/2)");
  for (const [e, y] of [["sin(0)", 0], ["sin(pi/2)", 1], ["sin(pi)", 0], ["sin(3*pi/2)", -1], ["sin(2*pi)", 0],
    ["cos(0)", 1], ["cos(pi/2)", 0], ["cos(pi)", -1], ["cos(3*pi/2)", 0], ["cos(2*pi)", 1],
    ["pi/2", Math.PI / 2], ["2*pi", TAU], ["sin(0.9)", Math.sin(0.9)], ["cos(0.9)", Math.cos(0.9)]]) await want(e, y);
  const so = await cas({ op: "solve", expr: "sin(x)-1/2", var: "x" }); checks.push({ op: "solve", s: so.slice(0, 200) });
  if (!/0\.52359877/.test(so) || !/2\.61799387/.test(so)) throw new Error("solve " + so);
  log("cas checks ok", checks.length);

  // ---------------- objects. Same height and y range on both axes, so 1 unit is the same length vertically.
  const H = 490, Y0 = 70, YR = 1.25, U = H / (2 * YR);       // 196 px per unit
  const cRect = [15, Y0, H, H];
  const wRect = [525, Y0, 715, H];
  const OX = 15 + H / 2, OY = Y0 + H / 2;                            // circle origin px
  const SX = 715 / (3 * Math.PI), WX = 525 + (Math.PI / 2) * SX; // wave px per radian, wave origin px
  const lk = (u) => `(${OX} + ${U}*cos(${u}) - ${WX})/${SX}`;   // circle point's x, in the wave axes' units
  await call("var_add", { name: "T", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [-YR, YR, 0.5], y_range: [-YR, YR, 0.5], rect: cRect, tick_format: "decimal", tick_label_size: 22 });
  await call("layout_axes", { id: "ax2", x_range: [-Math.PI / 2, 5 * Math.PI / 2, 1], y_range: [-YR, YR, 0.5], rect: wRect, tick_format: "pi", tick_label_size: 24 });
  await call("shape_circle", { id: "circ", space: "ax", center: [0, 0], radius: 1, style: { color: "muted", width: 4 } });
  await call("graph_parametric", { id: "arc", on: "ax", x: "cos(s)", y: "sin(s)", s_range: [0, "T"], style: { color: "accent", width: 9 } });
  await call("shape_segment", { id: "rad", space: "ax", from: [0, 0], to: ["cos(T)", "sin(T)"], style: { color: "muted", width: 4 } });
  await call("shape_segment", { id: "hgt", space: "ax", from: ["cos(T)", 0], to: ["cos(T)", "sin(T)"], style: { color: "a", width: 7 } });
  await call("shape_segment", { id: "wid", space: "ax", from: [0, 0], to: ["cos(T)", 0], style: { color: "warn", width: 7 } });
  await call("shape_point", { id: "P", space: "ax", at: ["cos(T)", "sin(T)"], radius: 12, style: { color: "accent", fill: "accent" } });
  await call("shape_segment", { id: "len", space: "ax2", from: [0, 0], to: ["T", 0], style: { color: "accent", width: 9 } });
  await call("graph_function", { id: "sinG", on: "ax2", expr: "sin(x)", x_range: [0, "T"], style: { color: "a", width: 7 } });
  await call("graph_function", { id: "cosG", on: "ax2", expr: "cos(x)", x_range: [0, "T"], style: { color: "warn", width: 7 } });
  await call("shape_segment", { id: "link", space: "ax2", from: [lk("T"), "sin(T)"], to: ["T", "sin(T)"], style: { color: "a", width: 3, dash: [8, 6] } });
  await call("shape_point", { id: "Q", space: "ax2", at: ["T", "sin(T)"], radius: 12, style: { color: "a", fill: "a" } });
  await call("shape_point", { id: "Qc", space: "ax2", at: ["T", "cos(T)"], radius: 12, style: { color: "warn", fill: "warn" } });
  for (const [i, x] of [Math.PI / 2, Math.PI, 3 * Math.PI / 2, TAU].entries()) await call("graph_vline", { id: `g${i}`, on: "ax2", x, style: { color: "muted", width: 1.5, dash: [4, 6], opacity: 0.5 } });
  await call("text_math", { id: "thx", tex: "\\theta", at: [1235, OY - 24], size: 36, color: "muted" });
  await call("text_math", { id: "yy", tex: `\\color{#58c4dd}{y=\\sin\\theta}`, at: [960, 36], size: 40 });
  await call("text_math", { id: "yc", tex: `\\color{#ff8a65}{y=\\cos\\theta}`, at: [1170, 36], size: 40 });
  await call("text_value", { id: "th", template: "θ = {T:.2f} rad", at: [260, 36], size: 36, style: { color: "accent" } });
  await call("text_value", { id: "sv", template: "sin θ = {sin(T):.2f}", at: [640, 36], size: 36, style: { color: "a" } });
  await call("text_value", { id: "cv", template: "cos θ = {cos(T):.2f}", at: [640, 36], size: 36, style: { color: "warn" } });
  await call("text_math", { id: "pcoord", tex: `\\color{#ffd166}{P=(\\color{#ff8a65}{\\cos\\theta},\\ \\color{#58c4dd}{\\sin\\theta})}`, at: [260, 612], size: 40 });
  await call("text_equation", { id: "sum", tex: true, at: [250, 250], size: 46, line_height: 110, lines: [
    `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = 1`,
    `\\color{#ff8a65}{\\cos\\theta} = \\color{#58c4dd}{\\sin}\\left(\\theta + \\tfrac{\\pi}{2}\\right)`,
  ] });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (to, at, duration = 1.6, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: "T", to, duration, ease }, at });
  

  const beats = [
    { caption: "Walk a point round a circle of radius 1. What does its height do?", steps: [
      dr("ax", 0, 0.9), dr("circ", 0.3, 1.2), fi("rad", 1.2), fi("P", 1.2, 0.4), fi("th", 1.4), dr("ax2", 0.4, 1.0), fi("thx", 1.2), ...[0, 1, 2, 3].map((i) => fi(`g${i}`, 1.2)),
      fi("pcoord", 2.0), tw(0.9, 2.4, 1.6), fi("hgt", 2.6), fi("wid", 2.6), fi("arc", 2.6) ] },
    { caption: "Height is sine. Unwrap one lap: the angle swept becomes distance along the axis (at a smaller scale), in units of $\\pi$.", steps: [
      fo("wid", 0), fo("pcoord", 0), fi("sv", 0.2), fi("yy", 1.0),
      fi("link", 1.6, 0.4), fi("Q", 1.6, 0.4), fi("sinG", 1.6, 0.1), fi("len", 1.6, 0.4), tw(TAU, 2.0, 8.0, "linear") ] },
    { caption: "Rewind. The orange leg is cosine.", steps: [
      fi("wid", 0.2), fo("link", 0), fo("hgt", 0), fo("yy", 0), fo("sv", 0), tw(0, 0, 1.4), fo("Q", 0), fo("sinG", 1.2, 0.3) ] },
    { caption: "Unwrap it too: the same wave, shifted left by a quarter turn.", steps: [
      fo("len", 0), fi("cv", 0.4), fi("yc", 0.6), fi("yy", 0.6), fi("sinG", 0.8, 0.5), fi("cosG", 0.8, 0.1), fi("Qc", 0.8, 0.3), tw(TAU, 1.2, 8.0, "linear") ] },
    { caption: "Both waves repeat every $2\\pi$, and always $\\cos^2\\theta+\\sin^2\\theta=1$.", steps: [
      ...["ax", "circ", "arc", "rad", "hgt", "wid", "P", "Qc", "th", "cv"].map((id) => fo(id, 0)),


      wr("sum", 0.8, 3.0) ] },
  ];
  await call("lesson_storyboard", { title: "The unit circle and the sine wave", audience: "secondary", recap: false, show_titles: false, title_card: false, append: true, beats });

  // ---------------- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 12 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  await call("lesson_autofix", {});
  const l2 = await lintLog("after autofix2");
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2.data ?? l2, null, 1));
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s04/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s04.mp4" });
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
