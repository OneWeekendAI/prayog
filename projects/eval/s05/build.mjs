// Eval s05: Trig identities, sin^2+cos^2=1 and the addition formula (secondary school). MCP tool calls only.
import { writeFileSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s05");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { s: "#58c4dd", c: "#ff8a65", a: "#ffd166", muted: "#c9ced6", good: "#81c784", u: "#ff8a65", v: "#58c4dd" };
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
const A = 0.7, TH = 1.0; // fixed angle a, final theta
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Trig identities: sin^2+cos^2=1 and the addition formula", length: "45", audience: "secondary school" } });
  log("prompt ok", pr.messages?.length);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log("resource", u, r.contents[0].text.length); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------- CAS: every identity and number shown
  const cas = (a) => call("cas", a);
  const eqv = async (e, o) => { const r = String(await cas({ op: "equivalent", expr: e, other: o })); const ok = /equivalent/i.test(r) && !/not/i.test(r); checks.push({ e, o, ok, r }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const want = async (expr, y, vars = { x: 0 }) => { const v = Number(await cas({ op: "evaluate", expr, vars })); checks.push({ expr, v, y }); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`); }; // workaround 1: evaluate demands vars even with none
  await eqv("cos(x)^2 + sin(x)^2", "1");
  await eqv("sin(a+b)", "sin(a)*cos(b) + cos(a)*sin(b)");
  await eqv("cos(a+b)", "cos(a)*cos(b) - sin(a)*sin(b)");
  // rotation derivation: rotate (cos b, sin b) by a using u=(cos a, sin a), v=(-sin a, cos a)
  await eqv("cos(b)*cos(a) + sin(b)*(-sin(a))", "cos(a+b)");
  await eqv("cos(b)*sin(a) + sin(b)*cos(a)", "sin(a+b)");
  await eqv("cos(a)^2 + sin(a)^2", "1");                   // u and v are unit vectors
  await eqv("(-sin(a))^2 + cos(a)^2", "1");
  await eqv("cos(a)*(-sin(a)) + sin(a)*cos(a)", "0");      // u perpendicular to v
  // numeric example: a = 30 deg, b = 60 deg
  await want("sin(pi/6)", 0.5); await want("cos(pi/3)", 0.5);
  await want("cos(pi/6)", Math.sqrt(3) / 2); await want("sin(pi/3)", Math.sqrt(3) / 2);
  await eqv("sqrt(3)/2*sqrt(3)/2", "3/4");
  await eqv("1/2*1/2 + 3/4", "1");
  await want("sin(pi/6)*cos(pi/3) + cos(pi/6)*sin(pi/3)", 1);
  await want("sin(pi/6 + pi/3)", 1);
  // geometric numbers used on screen: theta=1 rad right triangle
  await want(`cos(${TH})^2 + sin(${TH})^2`, 1);
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Two trig identities",
    recap: false,
    beats: [{
      title: "The question",
      caption: "Two facts about sine and cosine, both read straight off the unit circle.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.c}}{\\cos^2\\theta} + \\color{${HEX.s}}{\\sin^2\\theta} = 1 \\qquad \\sin(a+b) = \\;?`, at: [640, 330], size: 52 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects. circle axes rect [50,150,400,400], range +-1.5: origin px (250,350), 133.33 px/unit
  const U = 500 / 3;
  const px = (x, y) => [290 + U * x, 380 - U * y];
  await call("var_add", { name: "T", value: 0.4 });
  await call("var_add", { name: "B", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [-1.5, 1.5, 0.5], y_range: [-1.5, 1.5, 0.5], rect: [40, 130, 500, 500] });
  await call("shape_circle", { id: "circ", space: "ax", center: [0, 0], radius: 1, style: { color: HEX.muted, width: 3 } });
  // part 1: right triangle
  await call("shape_segment", { id: "rad", space: "ax", from: [0, 0], to: ["cos(T)", "sin(T)"], style: { color: HEX.muted, width: 4 } });
  await call("shape_segment", { id: "wid", space: "ax", from: [0, 0], to: ["cos(T)", 0], style: { color: HEX.c, width: 6 } });
  await call("shape_segment", { id: "hgt", space: "ax", from: ["cos(T)", 0], to: ["cos(T)", "sin(T)"], style: { color: HEX.s, width: 6 } });
  await call("shape_point", { id: "P", space: "ax", at: ["cos(T)", "sin(T)"], radius: 10, style: { color: HEX.a, fill: HEX.a } });
  const [wx, wy] = px(Math.cos(TH) / 2, 0), [hx, hy] = px(Math.cos(TH), Math.sin(TH) / 2), [rx, ry] = px(Math.cos(TH) / 2, Math.sin(TH) / 2);
  await call("text_math", { id: "lcos", tex: `\\color{${HEX.c}}{\\cos\\theta}`, at: [wx, wy + 30], size: 30 });
  await call("text_math", { id: "lsin", tex: `\\color{${HEX.s}}{\\sin\\theta}`, at: [hx + 48, hy], size: 30 });
  await call("text_math", { id: "lone", tex: `1`, at: [rx - 22, ry - 18], size: 30, color: HEX.muted });
  await call("text_math", { id: "lth", tex: `\\theta`, at: [290 + 52, 380 - 14], size: 28, color: HEX.a });
  await call("text_equation", { id: "pyth", tex: true, at: [910, 215], size: 46, line_height: 105, lines: [
    `\\text{right triangle, hypotenuse } 1`,
    `\\color{${HEX.c}}{x} = \\cos\\theta, \\quad \\color{${HEX.s}}{y} = \\sin\\theta`,
    `\\color{${HEX.c}}{x}^2 + \\color{${HEX.s}}{y}^2 = 1^2`,
    `\\color{${HEX.c}}{\\cos^2\\theta} + \\color{${HEX.s}}{\\sin^2\\theta} = 1`,
  ] });
  // part 2: rotated basis u, v and the point at angle a+b
  const ca = Math.cos(A), sa = Math.sin(A);
  await call("shape_segment", { id: "u", space: "ax", from: [0, 0], to: [ca, sa], style: { color: HEX.u, width: 5 } });
  await call("shape_segment", { id: "v", space: "ax", from: [0, 0], to: [-sa, ca], style: { color: HEX.v, width: 5 } });
  await call("shape_point", { id: "Pu", space: "ax", at: [ca, sa], radius: 7, style: { color: HEX.u, fill: HEX.u } });
  await call("shape_point", { id: "Pv", space: "ax", at: [-sa, ca], radius: 7, style: { color: HEX.v, fill: HEX.v } });
  { const [x, y] = px(ca, sa); await call("text_math", { id: "lu", tex: `\\color{${HEX.u}}{\\mathbf u}`, at: [x + 28, y + 6], size: 30 }); }
  { const [x, y] = px(-sa, ca); await call("text_math", { id: "lv", tex: `\\color{${HEX.v}}{\\mathbf v}`, at: [x - 24, y - 6], size: 30 }); }
  // path: along u by cos b, then along v by sin b, arriving at P = (cos(a+b), sin(a+b))
  await call("shape_segment", { id: "pu", space: "ax", from: [0, 0], to: [`cos(B)*${ca}`, `cos(B)*${sa}`], style: { color: HEX.u, width: 7 } });
  await call("shape_segment", { id: "pv", space: "ax", from: [`cos(B)*${ca}`, `cos(B)*${sa}`], to: [`cos(B)*${ca} - sin(B)*${sa}`, `cos(B)*${sa} + sin(B)*${ca}`], style: { color: HEX.v, width: 7 } });
  await call("shape_segment", { id: "pr", space: "ax", from: [0, 0], to: [`cos(B)*${ca} - sin(B)*${sa}`, `cos(B)*${sa} + sin(B)*${ca}`], style: { color: HEX.muted, width: 4 } });
  await call("shape_point", { id: "P2", space: "ax", at: [`cos(B)*${ca} - sin(B)*${sa}`, `cos(B)*${sa} + sin(B)*${ca}`], radius: 10, style: { color: HEX.a, fill: HEX.a } });
  await call("graph_parametric", { id: "arcA", on: "ax", x: "0.3*cos(s)", y: "0.3*sin(s)", s_range: [0, A], style: { color: HEX.u, width: 4 } });
  await call("graph_parametric", { id: "arcB", on: "ax", x: "0.45*cos(s)", y: "0.45*sin(s)", s_range: [A, `${A} + B`], style: { color: HEX.a, width: 4 } });
  { const [x, y] = px(0.42 * Math.cos(A / 2), 0.42 * Math.sin(A / 2)); await call("text_math", { id: "la", tex: `\\color{${HEX.u}}{a}`, at: [x + 6, y + 14], size: 26 }); }
  { const [x, y] = px(0.66 * Math.cos(A + 0.4), 0.66 * Math.sin(A + 0.4)); await call("text_math", { id: "lb", tex: `\\color{${HEX.a}}{b}`, at: [x + 8, y - 4], size: 26 }); }
  await call("text_equation", { id: "add", tex: true, at: [910, 190], size: 42, line_height: 78, lines: [
    `\\color{${HEX.u}}{\\mathbf u} = (\\cos a,\\ \\sin a), \\quad \\color{${HEX.v}}{\\mathbf v} = (-\\sin a,\\ \\cos a)`,
    `P = \\cos b\\,\\color{${HEX.u}}{\\mathbf u} + \\sin b\\,\\color{${HEX.v}}{\\mathbf v}`,
    `\\cos(a+b) = \\cos a\\cos b - \\sin a\\sin b`,
    `\\sin(a+b) = \\sin a\\cos b + \\cos a\\sin b`,
  ] });
  await call("text_math", { id: "ex", tex: `\\sin 90^\\circ = \\tfrac12\\cdot\\tfrac12 + \\tfrac{\\sqrt3}{2}\\cdot\\tfrac{\\sqrt3}{2} = \\tfrac14 + \\tfrac34 = 1`, at: [910, 560], size: 38, color: HEX.good });
  await call("text_math", { id: "exh", tex: `\\text{check: } a = 30^\\circ,\\ b = 60^\\circ`, at: [910, 500], size: 32, color: HEX.muted });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tv = (v, to, at, duration = 1.6, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "A point P sits on the unit circle at angle θ. Drop a vertical: a right triangle with hypotenuse 1.", [
    fo("q", 0), dr("ax", 0.4, 0.9), dr("circ", 0.8, 1.2), fi("rad", 1.8), fi("P", 1.8, 0.4), fi("wid", 2.2), fi("hgt", 2.2),
    tv("T", TH, 2.8, 1.4), fi("lcos", 4.4), fi("lsin", 4.4), fi("lone", 4.4), fi("lth", 4.4),
  ], { min_duration: 7 });
  await beat("B3", "The legs are cos θ and sin θ. Pythagoras on this triangle gives the first identity.", [
    wr("pyth.l0", 0, 1.0), wr("pyth.l1", 1.2, 1.4), wr("pyth.l2", 3.0, 1.4), wr("pyth.l3", 5.0, 1.6),
  ], { min_duration: 8 });
  await beat("B4", "Now the addition formula. Turn the whole frame by a: the axes become u and v.", [
    ...["pyth.l0", "pyth.l1", "pyth.l2", "pyth.l3", "lcos", "lsin", "lone", "lth", "rad", "wid", "hgt", "P"].map((id) => fo(id, 0)),
    fi("u", 0.8), fi("v", 0.8), fi("Pu", 0.8), fi("Pv", 0.8), fi("lu", 1.0), fi("lv", 1.0), fi("arcA", 1.0), fi("la", 1.2),
    wr("add.l0", 1.6, 1.8),
  ], { min_duration: 6.5 });
  await beat("B5", "A point at angle a + b is cos b steps along u, then sin b steps along v.", [
    fi("pr", 0), fi("P2", 0, 0.4), fi("pu", 0.2), fi("pv", 0.2), fi("arcB", 0.2), fi("lb", 0.4),
    tv("B", 0.9, 0.6, 1.8), wr("add.l1", 1.2, 1.8),
  ], { min_duration: 6.5 });
  await beat("B6", "Read off the coordinates of P: the x and y parts give cosine and sine of a + b.", [
    wr("add.l2", 0, 1.8), wr("add.l3", 2.4, 1.8),
    { tool: "anim_highlight", args: { target: "add.l3", color: HEX.a, duration: 1.0 }, at: 4.6 },
  ], { min_duration: 7 });
  await beat("B7", "Check: sin 90° = 1, and the formula agrees.", [
    ...["ax", "circ", "u", "v", "Pu", "Pv", "lu", "lv", "pu", "pv", "pr", "P2", "arcA", "arcB", "la", "lb", "add.l0", "add.l1"].map((id) => fo(id, 0)),
    fi("exh", 0.6), wr("ex", 1.2, 2.2),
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
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval-s05" });
    copyFileSync(join(root, "web/src/scenes/eval-s05.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s05.mp4" });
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
