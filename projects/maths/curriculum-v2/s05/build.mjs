// v2 s05: Trig identities, sin^2+cos^2=1 and the addition formula (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s05");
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
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Trig identities: sin^2+cos^2=1 and the addition formula" } });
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
  const num = async (expr, y, vars = {}) => {
    const s = await cas({ op: "evaluate", expr, vars });
    let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; }
    if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?(e-?\d+)?/i)?.[0]);
    checks.push({ expr, v, y });
    if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`);
  };
  const A = 0.6, B = 0.9;
  await eqv("cos(x)^2 + sin(x)^2", "1");
  await eqv("sin(a+b)", "sin(a)*cos(b)+cos(a)*sin(b)");
  await eqv("cos(a+b)", "cos(a)*cos(b)-sin(a)*sin(b)");
  await num("cos(0.9)^2 + sin(0.9)^2", 1);
  await num("sin(0.6+0.9)", Math.sin(1.5));
  await num("sin(0.6)*cos(0.9)+cos(0.6)*sin(0.9)", Math.sin(1.5));
  await num("cos(0.6)*cos(0.9)-sin(0.6)*sin(0.9)", Math.cos(1.5));
  await num("sin(0.9)", Math.sin(0.9)); await num("cos(0.9)", Math.cos(0.9));
  await num("cos(0.6)", Math.cos(0.6)); await num("sin(0.6)", Math.sin(0.6));
  const ex = await cas({ op: "expand", expr: "(cos(x)+sin(x))^2" }); checks.push({ op: "expand", s: ex.slice(0, 160) });
  const so = await cas({ op: "solve", expr: "cos(x)^2 + sin(x)^2 - 1", var: "x" }).catch((e) => String(e)); checks.push({ op: "solve", s: String(so).slice(0, 160) });
  const k = await cas({ op: "constants", expr: "pi" }).catch((e) => String(e)); checks.push({ op: "constants", s: String(k).slice(0, 120) });
  const ez = await cas({ op: "complex", expr: "exp(i*(0.6+0.9))" }).catch((e) => String(e)); checks.push({ op: "complex", s: String(ez).slice(0, 160) });
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Two trig identities",
    audience: "secondary",
    recap: false,
    show_titles: false,
    beats: [{
      caption: "Put a right triangle inside a circle of radius 1. What can we learn about $\\sin$ and $\\cos$?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = \\;?`, at: [640, 330], size: 92 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects. Equal aspect circle: same px per unit both ways.
  const H = 490, Y0 = 70, YR = 1.25, U = H / (2 * YR);
  const OX = 15 + H / 2, OY = Y0 + H / 2;
  const px = (x, y) => [Math.round(OX + U * x), Math.round(OY - U * y)];
  await call("var_add", { name: "T", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [-YR, YR, 0.5], y_range: [-YR, YR, 0.5], rect: [15, Y0, H, H], tick_format: "decimal", tick_label_size: 22 });
  await call("shape_circle", { id: "circ", space: "ax", center: [0, 0], radius: 1, style: { color: "muted", width: 4 } });
  // part 1: right triangle at angle T
  await call("graph_parametric", { id: "arc", on: "ax", x: "0.3*cos(s)", y: "0.3*sin(s)", s_range: [0, "T"], style: { color: "accent", width: 6 } });
  await call("shape_segment", { id: "rad", space: "ax", from: [0, 0], to: ["cos(T)", "sin(T)"], style: { color: "primary", width: 6 } });
  await call("shape_segment", { id: "hgt", space: "ax", from: ["cos(T)", 0], to: ["cos(T)", "sin(T)"], style: { color: "a", width: 8 } });
  await call("shape_segment", { id: "wid", space: "ax", from: [0, 0], to: ["cos(T)", 0], style: { color: "warn", width: 8 } });
  await call("shape_segment", { id: "m1", space: "ax", from: ["cos(T)-0.09", 0], to: ["cos(T)-0.09", 0.09], style: { color: "muted", width: 3 } });
  await call("shape_segment", { id: "m2", space: "ax", from: ["cos(T)-0.09", 0.09], to: ["cos(T)", 0.09], style: { color: "muted", width: 3 } });
  await call("shape_point", { id: "P", space: "ax", at: ["cos(T)", "sin(T)"], radius: 12, style: { color: "accent", fill: "accent" } });
  const t0 = 0.9;
  await call("text_math", { id: "lh", tex: `\\color{#e8eaed}{1}`, at: px(0.27, 0.5), size: 44 });
  await call("text_math", { id: "ls", tex: `\\color{#58c4dd}{\\sin\\theta}`, at: px(Math.cos(t0) + 0.42, Math.sin(t0) / 2), size: 44 });
  await call("text_math", { id: "lc", tex: `\\color{#ff8a65}{\\cos\\theta}`, at: px(Math.cos(t0) / 2, -0.27), size: 44 });
  await call("text_math", { id: "lt", tex: `\\color{#ffd166}{\\theta}`, at: px(0.45, 0.2), size: 40 });
  const RX = 900;
  await call("text_value", { id: "cv", template: "cos θ = {cos(T):.2f}", at: [RX, 130], size: 40, style: { color: "warn" } });
  await call("text_value", { id: "sv", template: "sin θ = {sin(T):.2f}", at: [RX, 205], size: 40, style: { color: "a" } });
  await call("text_value", { id: "sq", template: "cos²θ + sin²θ = {cos(T)^2+sin(T)^2:.2f}", at: [RX, 280], size: 40, style: { color: "accent" } });
  await call("text_math", { id: "pa", tex: `\\color{#ff8a65}{a}^2 + \\color{#58c4dd}{b}^2 = \\color{#e8eaed}{c}^2`, at: [RX, 420], size: 56 });
  await call("text_math", { id: "pb", tex: `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = 1^2`, at: [RX, 520], size: 56 });
  await call("text_math", { id: "pc", tex: `\\cos^2\\theta + \\sin^2\\theta = 1`, at: [RX, 620], size: 60, color: "accent" });

  // part 2: addition formula. u = (cos a, sin a), v = (-sin a, cos a); Q = cos b * u + sin b * v
  const u = [Math.cos(A), Math.sin(A)], v = [-Math.sin(A), Math.cos(A)];
  const F = [Math.cos(B) * u[0], Math.cos(B) * u[1]];
  const Q = [F[0] + Math.sin(B) * v[0], F[1] + Math.sin(B) * v[1]];
  const BX = 1.12;
  await call("graph_parametric", { id: "aA", on: "ax", x: "0.32*cos(s)", y: "0.32*sin(s)", s_range: [0, A], style: { color: "accent", width: 6 } });
  await call("graph_parametric", { id: "aB", on: "ax", x: "0.5*cos(s)", y: "0.5*sin(s)", s_range: [A, A + B], style: { color: "d", width: 6 } });
  await call("shape_segment", { id: "rA", space: "ax", from: [0, 0], to: u, style: { color: "muted", width: 4, dash: [8, 6] } });
  await call("shape_segment", { id: "rQ", space: "ax", from: [0, 0], to: Q, style: { color: "primary", width: 6 } });
  await call("shape_segment", { id: "sF", space: "ax", from: [0, 0], to: F, style: { color: "warn", width: 8 } });
  await call("shape_segment", { id: "sQ", space: "ax", from: F, to: Q, style: { color: "a", width: 8 } });
  await call("shape_point", { id: "QP", space: "ax", at: Q, radius: 12, style: { color: "accent", fill: "accent" } });
  await call("shape_segment", { id: "hF", space: "ax", from: F, to: [BX, F[1]], style: { color: "muted", width: 2, dash: [5, 5] } });
  await call("shape_segment", { id: "hQ", space: "ax", from: Q, to: [BX, Q[1]], style: { color: "muted", width: 2, dash: [5, 5] } });
  await call("shape_segment", { id: "h0", space: "ax", from: [0, 0], to: [BX, 0], style: { color: "muted", width: 2, dash: [5, 5] } });
  await call("shape_segment", { id: "bw", space: "ax", from: [BX, 0], to: [BX, F[1]], style: { color: "warn", width: 8 } });
  await call("shape_segment", { id: "ba", space: "ax", from: [BX, F[1]], to: [BX, Q[1]], style: { color: "a", width: 8 } });
  await call("text_math", { id: "tA", tex: `\\color{#ffd166}{\\alpha}`, at: px(0.46, 0.1), size: 40 });
  await call("text_math", { id: "tB", tex: `\\color{#ba68c8}{\\beta}`, at: px(0.34, 0.59), size: 40 });
  await call("text_math", { id: "tF", tex: `\\color{#ff8a65}{\\cos\\beta}`, at: px(F[0] + 0.42, F[1] - 0.16), size: 34 });
  await call("text_math", { id: "tQ", tex: `\\color{#58c4dd}{\\sin\\beta}`, at: px((F[0] + Q[0]) / 2 + 0.42 * u[0], (F[1] + Q[1]) / 2 + 0.42 * u[1]), size: 34 });
  await call("text_math", { id: "r1", tex: `\\color{#ffd166}{\\alpha}\\text{ then }\\color{#ba68c8}{\\beta}\\text{: turn by }\\alpha+\\beta`, at: [RX, 140], size: 48 });
  await call("text_math", { id: "r2", tex: `\\color{#ff8a65}{\\cos\\beta}\\text{ along the }\\alpha\\text{ ray}`, at: [RX, 250], size: 46 });
  await call("text_math", { id: "r3", tex: `\\color{#58c4dd}{\\sin\\beta}\\text{ at a right angle}`, at: [RX, 340], size: 46 });
  await call("text_equation", { id: "add", tex: true, at: [900, 470], size: 44, line_height: 100, lines: [
    `\\sin(\\alpha+\\beta) = \\color{#ff8a65}{\\sin\\alpha\\cos\\beta} + \\color{#58c4dd}{\\cos\\alpha\\sin\\beta}`,
    `\\cos(\\alpha+\\beta) = \\cos\\alpha\\cos\\beta - \\sin\\alpha\\sin\\beta`,
  ] });
  await call("text_equation", { id: "fin", tex: true, at: [640, 300], size: 56, line_height: 120, lines: [
    `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = 1`,
    `\\sin(\\alpha+\\beta) = \\sin\\alpha\\cos\\beta + \\cos\\alpha\\sin\\beta`,
    `\\cos(\\alpha+\\beta) = \\cos\\alpha\\cos\\beta - \\sin\\alpha\\sin\\beta`,
  ] });
  await call("text_math", { id: "chk", tex: `\\sin 1.5 = 0.9975 = \\sin 0.6\\cos 0.9 + \\cos 0.6\\sin 0.9`, at: [RX, 620], size: 34, color: "muted" });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (to, at, duration = 1.6, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: "T", to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Pick a point $P$ on the unit circle. Drop a vertical line: a right triangle with hypotenuse $1$.", [
    fo("q", 0), dr("ax", 0.4, 0.9), dr("circ", 0.8, 1.2), fi("rad", 1.8), fi("P", 1.8, 0.4), fi("wid", 2.4), fi("hgt", 2.4), fi("arc", 2.4), fi("m1", 3.0), fi("m2", 3.0),
    tw(t0, 2.4, 1.4), fi("lh", 3.4), fi("ls", 3.6), fi("lc", 3.8), fi("lt", 4.0),
    fi("cv", 1.8), fi("sv", 2.2), fi("sq", 2.6),
  ], { min_duration: 7 });
  await beat("B3", "Pythagoras: the legs squared add up to the hypotenuse squared. So $\\cos^2\\theta+\\sin^2\\theta=1$.", [
    wr("pa", 0.4, 1.0), wr("pb", 2.4, 1.4), wr("pc", 5.0, 1.4),
  ], { min_duration: 9 });
  await beat("B4", "Now turn by $\\alpha$, then by $\\beta$. Walk $\\cos\\beta$ along the $\\alpha$ ray, then $\\sin\\beta$ at a right angle.", [
    ...["rad", "hgt", "wid", "m1", "m2", "P", "arc", "lh", "ls", "lc", "lt", "cv", "sv", "sq", "pa", "pb", "pc"].map((id) => fo(id, 0)),
    fi("aA", 0.6, 0.8), fi("tA", 0.8), fi("rA", 0.8), fi("aB", 1.6, 0.8), fi("tB", 1.8), fi("rQ", 1.8), fi("QP", 2.0, 0.4),
    fi("r1", 1.0), fi("sF", 3.0), fi("tF", 3.2), fi("r2", 3.2), fi("sQ", 4.4), fi("tQ", 4.6), fi("r3", 4.6),
  ], { min_duration: 9 });
  await beat("B5", "Now read off the height of $Q$: the two pieces stack up, and that is the addition formula.", [
    fo("r1", 0), fo("r2", 0), fo("r3", 0),
    fi("h0", 0.4), fi("hF", 0.4), fi("hQ", 0.4), fi("bw", 0.8), fi("ba", 1.8), wr("add", 2.6, 3.4), fi("chk", 6.4),
  ], { min_duration: 10 });
  await beat("B6", "Two identities from one picture: $\\cos^2\\theta+\\sin^2\\theta=1$, and the formula for $\\sin(\\alpha+\\beta)$.", [
    ...["ax", "circ", "aA", "aB", "rA", "rQ", "sF", "sQ", "QP", "hF", "hQ", "h0", "bw", "ba", "tA", "tB", "tF", "tQ", "chk", "add"].map((id) => fo(id, 0)), wr("fin", 0.2, 3.0),
  ], { min_duration: 5 });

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
    await call("scene_save", { path: "projects/maths/curriculum-v2/s05/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s05.mp4" });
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
