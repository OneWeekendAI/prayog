// v3 s01: Quadratics, completing the square and roots (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s01");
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
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  // ---------------- CAS
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const eqv = async (e, o) => { const s = await cas({ op: "equivalent", expr: e, other: o }); const ok = /^\s*(true|equivalent)/i.test(s.replace(/^[^a-z]*/i, "")) && !/not equivalent|false/i.test(s); checks.push({ op: "equivalent", e, o, ok, s: s.slice(0, 200) }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${s}`); };
  const ev = async (expr, vars) => { const s = await cas({ op: "evaluate", expr, ...(vars ? { vars } : {}) }); const m = s.match(/-?\d+(\.\d+)?(e-?\d+)?/); const v = Number(JSON.parse(s)?.value ?? JSON.parse(s)?.data?.value ?? (m && m[0])); checks.push({ op: "evaluate", expr, vars, v }); return v; };
  await eqv("x^2+6*x+9", "(x+3)^2");
  await eqv("(x+3)^2", "x^2+6*x+9");
  await eqv("x^2+6*x+5", "(x+3)^2-9+5");
  await eqv("(x+3)^2-9+5", "(x+3)^2-4");
  await eqv("x^2+6*x+5", "(x+3)^2-4");
  await eqv("(x+3)^2", "x^2+3*x+3*x+9");
  const ex = await cas({ op: "expand", expr: "(x+3)^2-4" }); checks.push({ op: "expand", s: ex.slice(0, 200) }); if (!/x\^2/.test(ex) || !/6/.test(ex) || !/5/.test(ex)) throw new Error("expand " + ex);
  const so = await cas({ op: "solve", expr: "x^2+6*x+5", var: "x" }); checks.push({ op: "solve", s: so.slice(0, 200) }); if (!/-1/.test(so) || !/-5/.test(so)) throw new Error("solve " + so);
  for (const r of [-1, -5]) { const v = await ev("x^2+6*x+5", { x: r }); if (Math.abs(v) > 1e-9) throw new Error(`root ${r} -> ${v}`); }
  if ((await ev("(x+3)^2-4", { x: -3 })) !== -4) throw new Error("vertex y");
  if ((await ev("(x+3)^2-4", { x: 0 })) !== 5) throw new Error("y-intercept");
  if ((await ev("6^2-4*1*5")) !== 16) throw new Error("disc");
  if ((await ev("sqrt(16)")) !== 4) throw new Error("sqrt16");
  if ((await ev("3*3")) !== 9) throw new Error("corner");
  await eqv("(-6+sqrt(6^2-4*1*5))/(2*1)", "-1");
  await eqv("(-6-sqrt(6^2-4*1*5))/(2*1)", "-5");
  await eqv("(x+3)^2-4", "(x+3-2)*(x+3+2)");
  log("cas checks ok", checks.length);

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const mv = (target, to, at = 0, duration = 1.2) => ({ tool: "anim_move", args: { target, to, duration }, at });
  const hl = (target, color, at, parts) => ({ tool: "anim_highlight", args: { target, color, duration: 1, ...(parts ? { parts } : {}) }, at });
  const pu = (target, at) => ({ tool: "anim_pulse", args: { target, duration: 1 }, at });
  await call("lesson_storyboard", {
    title: "Completing the square",
    audience: "secondary",
    recap: false,
    beats: [
      { title: "The question", caption: "Where does $y = x^2 + 6x + 5$ cross the x-axis?", steps: [{ tool: "text_math", args: { id: "q", tex: "x^2 + 6x + 5 = 0 \\quad ?", at: [640, 330], size: 80 } }, wr("q", 0.3, 1.4)] },
    ],
  });
  // ---------------- geometry: x^2 + 6x as a square and two strips (unit: x = 190 px, 3 = 95 px)
  const X = 250, T = 125;
  const sty = (color) => ({ color, fill: color, fill_opacity: 0.45, width: 3 });
  const S = [250, 330];
  await call("shape_rect", { id: "S", at: S, width: X, height: X, style: sty("a") });
  await call("shape_rect", { id: "R1", at: [470, 330], width: T, height: X, style: sty("b") });
  await call("shape_rect", { id: "R2", at: [610, 330], width: T, height: X, style: sty("b") });
  await call("shape_rect", { id: "C", at: [437.5, 517.5], width: T, height: T, style: { color: "warn", fill: "warn", fill_opacity: 0.35, width: 3, dash: "dashed" } });
  await call("text_math", { id: "lS", tex: "x^2", at: S, size: 64 });
  await call("text_math", { id: "l1", tex: "3x", at: [470, 330], size: 46 });
  await call("text_math", { id: "l2", tex: "3x", at: [610, 330], size: 46 });
  await call("text_math", { id: "lC", tex: "9", at: [437.5, 517.5], size: 56, color: "warn" });
  await call("text_math", { id: "tx", tex: "x", at: [250, 176], size: 44, color: "a" });
  await call("text_math", { id: "t3", tex: "3", at: [437.5, 176], size: 44, color: "b" });
  await call("text_math", { id: "lx", tex: "x", at: [85, 330], size: 44, color: "a" });
  await call("text_math", { id: "l3", tex: "3", at: [85, 517.5], size: 44, color: "b" });
  await call("text_math", { id: "tw", tex: "x+3", at: [312.5, 176], size: 52, color: "accent" });
  await call("text_math", { id: "lw", tex: "x+3", at: [55, 392.5], size: 44, color: "accent" });

  // right-hand algebra column
  await call("text_math", { id: "ea", tex: "x^2 + 6x + 5", at: [960, 170], size: 62 });
  await call("text_math", { id: "f9", tex: "x^2 + 6x + \\color{warn}{9} = (x+3)^2", at: [960, 280], size: 52 });
  await call("text_math", { id: "eb", tex: "x^2 + 6x + 5 = (x+3)^2 \\color{warn}{- 9} + 5", at: [960, 390], size: 46 });
  await call("text_math", { id: "ec", tex: "= (x+3)^2 - 4", at: [960, 495], size: 62, color: "accent" });

  // graph
  await call("layout_axes", { id: "ax", x_range: [-7, 1, 1], y_range: [-5, 6, 1], rect: [50, 90, 640, 470] });
  await call("graph_function", { id: "par", on: "ax", expr: "x^2+6*x+5", style: { color: "a", width: 5 } });
  await call("graph_vline", { id: "sym", on: "ax", x: -3, style: { color: "muted" } });
  await call("shape_point", { id: "vtx", at: [-3, -4], space: "ax", style: { color: "accent" } });
  await call("text_math", { id: "vl", tex: "(-3,\\,-4)", at: [500, 555], size: 38, color: "accent" });
  await call("shape_point", { id: "r1", at: [-1, 0], space: "ax", style: { color: "good" } });
  await call("shape_point", { id: "r5", at: [-5, 0], space: "ax", style: { color: "good" } });
  await call("text_math", { id: "vf", tex: "y = (x+3)^2 - 4", at: [970, 170], size: 62, color: "accent" });
  await call("text_math", { id: "vfn", tex: "\\text{square} \\ge 0 \\ \\Rightarrow\\  \\text{lowest point } (-3,-4)", at: [970, 265], size: 32, color: "muted" });
  await call("text_math", { id: "rt0", tex: "y = 0:\\  (x+3)^2 = 4", at: [970, 300], size: 48 });
  await call("text_math", { id: "rt", tex: "x + 3 = \\pm 2", at: [970, 395], size: 54 });
  await call("text_math", { id: "rt2", tex: "x = -5 \\quad\\text{or}\\quad x = -1", at: [970, 500], size: 52, color: "good" });
  await call("text_math", { id: "qf", tex: "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", at: [970, 200], size: 60, color: "accent" });
  await call("text_math", { id: "abc", tex: "a=1,\\  b=6,\\  c=5", at: [970, 320], size: 40, color: "muted" });
  await call("text_math", { id: "qf2", tex: "x = \\frac{-6 \\pm \\sqrt{16}}{2} = \\frac{-6 \\pm 4}{2}", at: [970, 430], size: 44 });
  await call("text_math", { id: "qf3", tex: "x = -5 \\text{ or } -1", at: [970, 550], size: 50, color: "good" });


  await call("lesson_storyboard", { title: "Completing the square", append: true, recap: false, show_titles: false, beats: [
      { caption: "$x^2 + 6x$ is a square plus two strips, each $3$ wide.", steps: [
        fo("q", 0), fi("S", 0.5), fi("lS", 0.6), fi("R1", 1.2), fi("l1", 1.3), fi("R2", 1.8), fi("l2", 1.9), wr("ea", 2.2, 1.2) ] },
      { caption: "Wrap the strips around the square.", steps: [
        mv("R1", [437.5, 330], 0.3, 1.3), mv("l1", [437.5, 330], 0.3, 1.3),
        { tool: "anim_rotate", args: { target: "R2", angle: 90, duration: 1.3 }, at: 1.8 },
        mv("R2", [250, 517.5], 1.8, 1.3), mv("l2", [250, 517.5], 1.8, 1.3) ] },
      { caption: "One corner is missing: a $3$ by $3$ square, area $9$.", steps: [
        fi("tx", 0.2), fi("t3", 0.4), fi("lx", 0.6), fi("l3", 0.8), fi("C", 1.5, 0.8), fi("lC", 1.8), hl("C", "warn", 2.6), pu("lC", 3.0) ] },
      { caption: "Fill it in: the whole shape is a square of side $x+3$.", steps: [
        fo("tx", 0), fo("t3", 0), fo("lx", 0), fo("l3", 0), fi("tw", 0.6), fi("lw", 0.6), pu("tw", 1.2), pu("lw", 1.2), wr("f9", 1.5, 1.6) ] },
      { caption: "We added $9$, so take $9$ away to keep the value the same.", steps: [
        wr("eb", 0.3, 1.8), hl("eb", "warn", 2.4, undefined), wr("ec", 3.4, 1.2), pu("ec", 4.8) ] },
      { caption: "Same idea on a graph: $(x+3)^2$ is never negative, so the lowest point is $(-3,-4)$.", steps: [
        ...["S", "R1", "R2", "C", "lS", "l1", "l2", "lC", "tw", "lw", "ea", "f9", "eb", "ec"].map((o) => fo(o, 0)),
        dr("ax", 0.6, 0.9), dr("par", 1.4, 1.5), wr("vf", 1.6, 1.2), fi("sym", 3.0), fi("vtx", 3.2), fi("vl", 3.4), fi("vfn", 3.6) ] },
      { caption: "On the x-axis $y=0$, so $(x+3)^2=4$ and $x+3=\\pm 2$.", steps: [
        fo("vfn", 0), fo("vf", 0), wr("rt0", 0.5, 1.4), wr("rt", 2.0, 1.2) ] },
      { caption: "The roots are $x=-5$ and $x=-1$. The parabola crosses there.", steps: [
        wr("rt2", 0.3, 1.2), fi("r5", 1.0), fi("r1", 1.4), pu("r5", 2.0), pu("r1", 2.3) ] },
      { caption: "Completing the square for any $ax^2+bx+c$ gives the quadratic formula.", steps: [
        fo("rt0", 0), fo("rt", 0), fo("rt2", 0), wr("qf", 0.6, 1.8), fi("abc", 2.4), wr("qf2", 2.8, 1.8), wr("qf3", 4.4, 1.0), pu("r5", 5.0), pu("r1", 5.3) ] },
  ] });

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
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  const lf = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify(lf.data ?? lf, null, 1));

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s01/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s01.mp4" });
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
