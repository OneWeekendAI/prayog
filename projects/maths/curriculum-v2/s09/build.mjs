// v2 s09: Vectors: addition and scalar multiples (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s09");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1500) });
  return r;
};
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
const HEX = { u: "#58c4dd", v: "#ffd166", sum: "#81c784", w: "#ba68c8", kw: "#ff8a65" };
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Vectors: addition and scalar multiples", audience: "secondary school" } });
  writeFileSync(join(here, "_prompt.txt"), JSON.stringify(pr, null, 1));
  for (const [uri, f] of [["prayog://catalog", "_catalog.txt"], ["prayog://style-guide", "_style-guide.txt"]]) {
    const r = await c.request("resources/read", { uri });
    writeFileSync(join(here, f), r.contents.map((x) => x.text).join("\n"));
  }
  await call("help", {});
  await call("toolsets_list", {});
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
  // u=(3,1), v=(2,3), u+v=(5,4); w=(2,1), k w = (2k,k)
  await num("3+2", 5); await num("1+3", 4);
  await num("2+3", 5); await num("3+1", 4); // commutative
  await num("sqrt(5^2+4^2)", Math.sqrt(41));
  await num("2*2", 4); await num("2*1", 2); await num("0.5*2", 1); await num("0.5*1", 0.5);
  await num("-1*2", -2); await num("-1*1", -1); await num("3*2", 6); await num("3*1", 3);
  await num("sqrt((2*2)^2+2^2)", 2 * Math.sqrt(5)); // |2w| = 2|w|
  await num("2*sqrt(2^2+1^2)", 2 * Math.sqrt(5));
  const ex = await cas({ op: "expand", expr: "2*(3+2)" }); checks.push({ op: "expand", s: String(ex).slice(0, 120) });
  const so = await cas({ op: "solve", expr: "2*k = 4", var: "k" }); checks.push({ op: "solve", s: String(so).slice(0, 120) });
  if (!/2/.test(String(so))) throw new Error("solve 2k=4 " + so);
  log("cas checks ok", checks.length);


  // ---- beats 1: title + tip-to-tail via recipe, then components
  await call("lesson_storyboard", {
    title: "Vectors: adding and scaling",
    audience: "secondary",
    recap: false,
    show_titles: false,
    beats: [{
      caption: "A vector has a size and a direction. Add $\\vec{u}=(3,1)$ and $\\vec{v}=(2,3)$ tip to tail: the sum is $(5,4)$.",
      recipe: { name: "recipe_vector_addition", args: { id: "va", u: [3, 1], v: [2, 3], title: "", color: "a", accent: "accent" } },
    }],
  });

  await call("var_add", { name: "k", value: 1 });
  const R = [70, 60, 810, 540];
  await call("layout_axes", { id: "sp", x_range: [-3, 6, 1], y_range: [-2, 4, 1], rect: R });
  await call("shape_vector", { id: "wv", space: "sp", components: [2, 1], style: { color: HEX.w, width: 6, dash: [10, 8] } });
  await call("shape_vector", { id: "kwv", space: "sp", components: ["2*k", "k"], style: { color: HEX.kw, width: 8 } });
  await call("text_math", { id: "wl", tex: "\\vec{w}", space: "sp", at: [0.5, 1.1], size: 40, color: HEX.w });
  await call("ui_slider", { id: "ks", var: "k", min: -1, max: 3, at: [950, 200], width: 260, name: "k" });
  await call("text_math", { id: "kf", tex: "k\\vec{w}=(2k,\\ k)", at: [1090, 330], size: 40, color: HEX.kw });
  await call("text_math", { id: "kf2", tex: "\\vec{w}=(2,\\ 1)", at: [1090, 420], size: 40, color: HEX.w });
  // final summary
  await call("text_math", { id: "s1", tex: `\\color{${HEX.sum}}{\\vec{u}+\\vec{v}} = (3+2,\\ 1+3) = (5,\\ 4)`, at: [640, 250], size: 64 });
  await call("text_math", { id: "s2", tex: `\\color{${HEX.kw}}{k\\vec{w}} = (k\\cdot 2,\\ k\\cdot 1)`, at: [640, 400], size: 64 });
  await call("text_math", { id: "s3", tex: "\\text{Add the components. Scale every component.}", at: [640, 520], size: 44 });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (to, at, duration = 2.5) => ({ tool: "anim_tween_var", args: { var: "k", to, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Multiply by a number $k$: every component is scaled, so $k\\vec{w}=(2k,\\,k)$ stretches or shrinks $\\vec{w}$.", [
    fo("va", 0, 0.6), dr("sp", 0.5, 0.8), dr("wv", 1.2, 0.6), fi("wl", 1.6), dr("kwv", 1.8, 0.6),
    fi("ks_track", 2.4), fi("ks_knob", 2.4), fi("ks_label", 2.4), wr("kf2", 2.6, 0.8), wr("kf", 3.2, 1.2),
    tw(2.5, 4.5, 2.5), tw(0.5, 7.2, 2.2),
  ], { min_duration: 9.6 });
  await beat("B3", "A negative $k$ flips the vector round to point the opposite way: $k=-1$ gives $(-2,-1)$.", [
    tw(-1, 0.6, 2.8),
  ], { min_duration: 5 });
  await beat("B4", "Add vectors by adding components. Scale a vector by scaling each component.", [
    fo("sp", 0), fo("wv", 0), fo("kwv", 0), fo("wl", 0), fo("ks_track", 0), fo("ks_knob", 0), fo("ks_label", 0), fo("kf", 0), fo("kf2", 0),
    wr("s1", 0.25, 1.4), wr("s2", 1.9, 1.4), wr("s3", 3.5, 1.2),
  ], { min_duration: 6 });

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
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/s09/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s09.mp4" });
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
