// v3 s05: Trig identities: sin^2+cos^2=1 and the addition formula (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s05");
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
  const want = async (expr, y) => {
    const s = await cas({ op: "evaluate", expr, vars: { x: 0 } });
    let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; }
    if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?(e-?\d+)?/i)?.[0]);
    checks.push({ expr, v, y });
    if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`);
  };
  await eqv("cos(x)^2 + sin(x)^2", "1");
  await eqv("sin(a+b)", "sin(a)*cos(b)+cos(a)*sin(b)");
  await eqv("cos(a+b)", "cos(a)*cos(b)-sin(a)*sin(b)");
  await want("cos(0.9)^2 + sin(0.9)^2", 1);
  await want("sin(0.5+0.7)", Math.sin(1.2));
  await want("sin(0.5)*cos(0.7)+cos(0.5)*sin(0.7)", Math.sin(1.2));
  await want("cos(0.5)*cos(0.7)-sin(0.5)*sin(0.7)", Math.cos(1.2));
  await want("cos(0.5)*cos(0.7)-sin(0.5)*sin(0.7)-(cos(0.7)*cos(0.5)-sin(0.5)*sin(0.7))", 0);
  const ex = await cas({ op: "expand", expr: "(cos(x)+sin(x))^2" }); checks.push({ op: "expand", s: ex.slice(0, 160) });
  log("cas checks ok", checks.length);


  // ---------------- geometry. Equal aspect: same px per unit both ways.
  const H = 490, Y0 = 70, YR = 1.25, U = H / (2 * YR);   // 196 px per unit
  const XL = -1.25, XR = 1.6, W = U * (XR - XL);
  const OX = 15 - XL * U, OY = Y0 + H / 2;
  const px = (x, y) => [Math.round(OX + U * x), Math.round(OY - U * y)];
  const A = 0.5, B = 0.7, t0 = 0.9;
  const u = [Math.cos(A), Math.sin(A)], v = [-Math.sin(A), Math.cos(A)];
  const F = [Math.cos(B) * u[0], Math.cos(B) * u[1]];
  const Q = [F[0] + Math.sin(B) * v[0], F[1] + Math.sin(B) * v[1]];
  const G = [F[0], 0], R = [Q[0], F[1]];
  const PX = 940;                       // right panel centre
  const BL = 640, BW = 600;             // bar left, bar width
  await call("var_add", { name: "T", value: 0.9 });
  await call("var_add", { name: "S", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [XL, XR, 0.5], y_range: [-YR, YR, 0.5], rect: [15, Y0, W, H], tick_format: "decimal", tick_label_size: 22 });
  await call("shape_circle", { id: "circ", space: "ax", center: [0, 0], radius: 1, style: { color: "muted", width: 4 } });
  // part 1
  await call("shape_polygon", { id: "sqc", space: "ax", points: [[0, 0], ["cos(T)", 0], ["cos(T)", "-cos(T)"], [0, "-cos(T)"]], style: { color: "warn", fill: "warn", fill_opacity: 0.45, width: 4 } });
  await call("shape_polygon", { id: "sqs", space: "ax", points: [["cos(T)", 0], ["cos(T)+sin(T)", 0], ["cos(T)+sin(T)", "sin(T)"], ["cos(T)", "sin(T)"]], style: { color: "a", fill: "a", fill_opacity: 0.45, width: 4 } });
  await call("graph_parametric", { id: "arc", on: "ax", x: "0.3*cos(s)", y: "0.3*sin(s)", s_range: [0, "T"], style: { color: "accent", width: 6 } });
  await call("shape_segment", { id: "rad", space: "ax", from: [0, 0], to: ["cos(T)", "sin(T)"], style: { color: "primary", width: 6 } });
  await call("shape_segment", { id: "hgt", space: "ax", from: ["cos(T)", 0], to: ["cos(T)", "sin(T)"], style: { color: "a", width: 8 } });
  await call("shape_segment", { id: "wid", space: "ax", from: [0, 0], to: ["cos(T)", 0], style: { color: "warn", width: 8 } });
  await call("shape_point", { id: "P", space: "ax", at: ["cos(T)", "sin(T)"], radius: 12, style: { color: "accent", fill: "accent" } });
  await call("text_math", { id: "lh", tex: `\\color{#e8eaed}{1}`, at: px(0.26, 0.52), size: 44 });
  await call("text_math", { id: "ls", tex: `\\color{#58c4dd}{\\sin\\theta}`, at: px(Math.cos(t0) + 0.3, Math.sin(t0) / 2 + 0.38), size: 40 });
  await call("text_math", { id: "lc", tex: `\\color{#ff8a65}{\\cos\\theta}`, at: px(Math.cos(t0) / 2, 0.14), size: 40 });
  await call("text_math", { id: "lt", tex: `\\color{#ffd166}{\\theta}`, at: px(0.5, 0.17), size: 40 });
  await call("text_math", { id: "q", tex: `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = ?`, at: [PX, 330], size: 72 });
  await call("text_math", { id: "lgc", tex: `\\color{#ff8a65}{\\cos^2\\theta}`, at: [BL + 80, 100], size: 44 });
  await call("text_math", { id: "lgs", tex: `\\color{#58c4dd}{\\sin^2\\theta}`, at: [BL + BW - 80, 100], size: 44 });
  await call("shape_polygon", { id: "barc", space: "canvas", points: [[BL, 135], [`${BL}+${BW}*cos(T)^2`, 135], [`${BL}+${BW}*cos(T)^2`, 215], [BL, 215]], style: { color: "warn", fill: "warn", fill_opacity: 0.7, width: 3 } });
  await call("shape_polygon", { id: "bars", space: "canvas", points: [[`${BL}+${BW}*cos(T)^2`, 135], [BL + BW, 135], [BL + BW, 215], [`${BL}+${BW}*cos(T)^2`, 215]], style: { color: "a", fill: "a", fill_opacity: 0.7, width: 3 } });
  await call("shape_segment", { id: "one", space: "canvas", from: [BL, 245], to: [BL + BW, 245], style: { color: "primary", width: 4 } });
  await call("text_math", { id: "onet", tex: `\\text{whole bar} = 1`, at: [PX, 280], size: 38, color: "muted" });
  await call("text_value", { id: "cv", template: "cos²θ = {cos(T)^2:.2f}", at: [BL + 150, 345], size: 40, style: { color: "warn" } });
  await call("text_value", { id: "sv", template: "sin²θ = {sin(T)^2:.2f}", at: [BL + BW - 150, 345], size: 40, style: { color: "a" } });
  await call("text_value", { id: "sq", template: "sum = {cos(T)^2+sin(T)^2:.2f}", at: [PX, 410], size: 48, style: { color: "accent" } });
  await call("text_math", { id: "pb", tex: `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = \\color{#e8eaed}{1^2}`, at: [PX, 500], size: 56 });
  await call("text_math", { id: "pc", tex: `\\cos^2\\theta + \\sin^2\\theta = 1`, at: [PX, 580], size: 64, color: "accent" });
  const U2 = 560 / 1.3, OX2 = 15 + 0.2 * U2, OY2 = 50 + 1.15 * U2;
  const px2 = (x, y) => [Math.round(OX2 + U2 * x), Math.round(OY2 - U2 * y)];
  await call("layout_axes", { id: "ax2", x_range: [-0.2, 1.1, 0.5], y_range: [-0.15, 1.15, 0.5], rect: [15, 50, 560, 560], tick_format: "decimal", tick_label_size: 22 });
  await call("graph_parametric", { id: "c2", on: "ax2", x: "cos(s)", y: "sin(s)", s_range: [0, 1.5], style: { color: "muted", width: 4 } });
  // part 2: alpha, beta
  await call("graph_parametric", { id: "aA", on: "ax2", x: "0.25*cos(s)", y: "0.25*sin(s)", s_range: [0, A], style: { color: "accent", width: 6 } });
  await call("graph_parametric", { id: "aB", on: "ax2", x: "0.4*cos(s)", y: "0.4*sin(s)", s_range: [A, A + B], style: { color: "d", width: 6 } });
  await call("shape_segment", { id: "rA", space: "ax2", from: [0, 0], to: [u[0] * 1.1, u[1] * 1.1], style: { color: "muted", width: 3, dash: [8, 6] } });
  await call("shape_segment", { id: "rQ", space: "ax2", from: [0, 0], to: Q, style: { color: "primary", width: 6 } });
  await call("shape_point", { id: "QP", space: "ax2", at: Q, radius: 12, style: { color: "accent", fill: "accent" } });
  await call("text_math", { id: "tA", tex: `\\color{#ffd166}{\\alpha}`, at: px2(0.31, 0.06), size: 40 });
  await call("text_math", { id: "tB", tex: `\\color{#ba68c8}{\\beta}`, at: px2(0.30, 0.43), size: 40 });
  await call("text_math", { id: "tQ", tex: `Q`, at: px2(Q[0] + 0.07, Q[1] + 0.05), size: 40 });
  await call("shape_segment", { id: "sF", space: "ax2", from: [0, 0], to: F, style: { color: "warn", width: 8 } });
  await call("shape_segment", { id: "sQ", space: "ax2", from: F, to: Q, style: { color: "a", width: 8 } });
  await call("text_math", { id: "tF", tex: `\\color{#ff8a65}{\\cos\\beta}`, at: px2(0.47, 0.16), size: 32 });
  await call("text_math", { id: "tS", tex: `\\color{#58c4dd}{\\sin\\beta}`, at: px2((F[0] + Q[0]) / 2 + 0.12 * u[0], (F[1] + Q[1]) / 2 + 0.12 * u[1]), size: 32 });
  await call("shape_polygon", { id: "tri1", space: "ax2", points: [[0, 0], F, G], style: { color: "warn", fill: "warn", fill_opacity: 0.28, width: 2 } });
  await call("shape_polygon", { id: "tri2", space: "ax2", points: [F, Q, R], style: { color: "a", fill: "a", fill_opacity: 0.28, width: 2 } });
  await call("shape_segment", { id: "gf", space: "ax2", from: G, to: F, style: { color: "warn", width: 9 } });
  await call("shape_segment", { id: "gf2", space: "ax2", from: [`${G[0]}-S*${G[0]-R[0]}`, 0], to: [`${G[0]}-S*${G[0]-R[0]}`, F[1]], style: { color: "warn", width: 9 } });
  await call("shape_segment", { id: "rq", space: "ax2", from: R, to: Q, style: { color: "a", width: 9 } });
  await call("shape_segment", { id: "fr", space: "ax2", from: F, to: R, style: { color: "d", width: 7 } });
  await call("shape_segment", { id: "gx", space: "ax2", from: [0, 0], to: [F[0], 0], style: { color: "warn", width: 9 } });
  await call("shape_segment", { id: "gb", space: "ax2", from: [F[0], 0], to: [Q[0], 0], style: { color: "d", width: 9 } });
  const L = (id, tex, y, size = 44) => call("text_math", { id, tex, at: [PX, y], size });
  await L("r1", `\\color{#ffd166}{\\alpha}\\text{ then }\\color{#ba68c8}{\\beta}\\text{: turn by }\\alpha+\\beta`, 150, 46);
  await L("r2", `\\color{#ff8a65}{\\cos\\beta}\\text{ along the }\\alpha\\text{ ray}`, 250, 46);
  await L("r3", `\\color{#58c4dd}{\\sin\\beta}\\text{ at a right angle}`, 340, 46);
  await L("h1", `\\color{#ff8a65}{\\text{rise }\\sin\\alpha\\cos\\beta}`, 190, 50);
  await L("h2", `\\color{#58c4dd}{\\text{rise }\\cos\\alpha\\sin\\beta}`, 290, 50);
  await L("hs", `\\text{height of }Q = \\sin(\\alpha+\\beta)`, 400, 46);
  await L("sa", `\\sin(\\alpha+\\beta) = \\color{#ff8a65}{\\sin\\alpha\\cos\\beta} + \\color{#58c4dd}{\\cos\\alpha\\sin\\beta}`, 500, 40);
  await L("k1", `\\color{#ff8a65}{\\text{across }\\cos\\alpha\\cos\\beta}`, 190, 50);
  await L("k2", `\\color{#ba68c8}{\\text{back }\\sin\\alpha\\sin\\beta}`, 290, 50);
  await L("kc", `\\text{width of }Q = \\cos(\\alpha+\\beta)`, 400, 46);
  await L("ca", `\\cos(\\alpha+\\beta) = \\color{#ff8a65}{\\cos\\alpha\\cos\\beta} - \\color{#ba68c8}{\\sin\\alpha\\sin\\beta}`, 500, 40);
  await call("text_equation", { id: "fin", tex: true, at: [PX, 330], size: 40, line_height: 110, lines: [
    `\\color{#ff8a65}{\\cos^2\\theta} + \\color{#58c4dd}{\\sin^2\\theta} = 1`,
    `\\sin(\\alpha+\\beta) = \\sin\\alpha\\cos\\beta + \\cos\\alpha\\sin\\beta`,
    `\\cos(\\alpha+\\beta) = \\cos\\alpha\\cos\\beta - \\sin\\alpha\\sin\\beta`,
  ] });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (to, at, duration = 1.6, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: "T", to, duration, ease }, at });
  const mv = (target, by, at, duration = 1.4) => ({ tool: "anim_move", args: { target, by, space: "ax2", duration }, at });
  const outs = (ids, at = 0) => ids.map((id) => fo(id, at));

  const part1 = ["rad", "hgt", "wid", "P", "arc", "lh", "ls", "lc", "lt", "sqc", "sqs", "barc", "bars", "lgc", "lgs", "one", "onet", "cv", "sv", "sq", "pb", "pc"];
  const beats = [
    { caption: "Walk a point round a circle of radius 1. Its right triangle always has hypotenuse 1.", steps: [
      fi("q", 0, 0.4), dr("ax", 0, 0.9), dr("circ", 0.6, 1.2), fi("rad", 1.8), fi("P", 1.8, 0.4), fi("wid", 2.4), fi("hgt", 2.4), fi("arc", 2.4),
      tw(0.45, 2.6, 1.3), tw(t0, 4.0, 1.3), fi("lh", 3.2), fi("lc", 5.4), fi("ls", 5.6), fi("lt", 5.8) ] },
    { caption: "Build a square on each leg. As the point moves, one square grows while the other shrinks.", steps: [
      fo("q", 0), fo("ls", 0), fo("lc", 0), fo("lt", 0), fo("lh", 0),
      fi("sqc", 0.4, 0.8), fi("sqs", 1.0, 0.8), fi("lgc", 1.4), fi("lgs", 1.4), fi("barc", 1.6), fi("bars", 1.6), fi("cv", 2.0), fi("sv", 2.0),
      tw(0.2, 2.6, 1.8), tw(1.35, 4.6, 2.6), tw(t0, 7.4, 1.4) ] },
    { caption: "The two areas always fill one whole bar: the sum stays $1$.", steps: [
      fi("one", 0.2), fi("onet", 0.4), fi("sq", 1.0), tw(0.35, 1.6, 1.6), tw(1.2, 3.4, 2.0), tw(t0, 5.6, 1.2) ] },
    { caption: "That is Pythagoras: legs squared add to the hypotenuse squared, so $\\cos^2\\theta+\\sin^2\\theta=1$.", steps: [
      fi("pb", 0.4, 1.0), fi("pc", 2.6, 1.0) ] },
    { caption: "Now turn by $\\alpha$, then by $\\beta$. How high does the point $Q$ end up?", steps: [
      ...outs([...part1, "ax", "circ"]), dr("ax2", 0.3, 0.8), fi("c2", 0.4, 0.8), fi("aA", 0.7, 0.8), fi("tA", 0.9), fi("rA", 0.9), fi("aB", 1.8, 0.8), fi("tB", 2.0), fi("rQ", 2.0), fi("QP", 2.2, 0.4), fi("tQ", 2.4), fi("r1", 1.2, 0.8) ] },
    { caption: "Walk $\\cos\\beta$ along the $\\alpha$ ray, then $\\sin\\beta$ at a right angle. That reaches $Q$.", steps: [
      fi("sF", 0.4), fi("tF", 0.6), fi("r2", 0.6), fi("sQ", 1.8), fi("tS", 2.0), fi("r3", 2.0) ] },
    { caption: "Cut out two small right triangles. Each one has the angle $\\alpha$, so each rises by a height we know.", steps: [
      ...outs(["r1", "r2", "r3"]), fi("tri1", 0.6, 0.8), fi("gf", 1.0), fi("h1", 1.2), fi("tri2", 2.8, 0.8), fi("fr", 3.2), fi("rq", 3.4), fi("h2", 3.6) ] },
    { caption: "Slide the orange rise under the blue one. Stacked, they reach exactly the height of $Q$.", steps: [
      fi("gf2", 0.2, 0.3), { tool: "anim_tween_var", args: { var: "S", to: 1, duration: 1.6, ease: "smooth" }, at: 0.6 }, fi("hs", 2.4), fi("sa", 3.4, 1.0) ] },
    { caption: "The widths work the same way: go across by $\\cos\\alpha\\cos\\beta$, then back by $\\sin\\alpha\\sin\\beta$.", steps: [
      ...outs(["h1", "h2", "hs", "sa", "gf2", "tri1", "tri2", "gf", "rq", "fr"]), fi("gx", 0.6), fi("k1", 0.8), fi("gb", 2.0), fi("k2", 2.2), fi("kc", 3.4), fi("ca", 4.4, 1.0) ] },
    { caption: "Recap: the squares on the legs sum to $1$, and stacked triangles give the addition formulas.", steps: [
      ...outs(["k1", "k2", "kc", "ca"]), fi("tri1", 0.4), fi("tri2", 0.4), fi("gf", 0.4), fi("rq", 0.4), fi("fr", 0.4), wr("fin", 0.6, 2.4) ] },
  ];
  await call("lesson_storyboard", { title: "Two trig identities", audience: "secondary", recap: false, show_titles: false, title_card: false, append: true, beats });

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
    await call("scene_save", { path: "projects/maths/curriculum-v3/s05/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s05.mp4" });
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
