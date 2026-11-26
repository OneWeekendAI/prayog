// u01: Matrices as linear transformations and the determinant, built only through lemma-mcp tool calls.
// node projects/curriculum/u01/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/u01");
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const wantVideo = !argv.includes("--no-video") && !sheetOnly;
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { i: "#58c4dd", j: "#ff8a65", sq: "#ffd166", grid: "#4fc3f7", ghost: "#5a6270", muted: "#c9ced6", good: "#83e377" };

try {
  // ============================================================ 0. orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Matrices as linear transformations and the determinant", length: "45s", audience: "first-year university" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "lemma://catalog" });
  const sg = await c.request("resources/read", { uri: "lemma://style-guide" });
  log(`catalog ${cat.contents[0].text.length} chars, style guide ${sg.contents[0].text.length} chars`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  // A = [[1,1],[0,2]]. A(x,y) = (x+y, 2y). Interpolated point p(t) = p + t(Ap - p) = (x + t y, y (1+t)).
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  // columns of A are the images of i-hat = (1,0) and j-hat = (0,1)
  assert.ok(near(await ev("1*1+1*0"), 1) && near(await ev("0*1+2*0"), 0), "A i-hat = (1,0)");
  assert.ok(near(await ev("1*0+1*1"), 1) && near(await ev("0*0+2*1"), 2), "A j-hat = (1,2)");
  // linearity: A(p+q) = Ap + Aq (grid lines stay straight and evenly spaced)
  assert.ok(yes(await cas({ op: "equivalent", expr: "1*(x+u)+1*(y+v)", other: "(1*x+1*y)+(1*u+1*v)" })), "linearity row 1");
  assert.ok(yes(await cas({ op: "equivalent", expr: "0*(x+u)+2*(y+v)", other: "(0*x+2*y)+(0*u+2*v)" })), "linearity row 2");
  // interpolation p(t) hits p at t=0 and Ap at t=1
  assert.ok(yes(await cas({ op: "equivalent", expr: "x + 1*y", other: "x + y" })), "p(1) x-part");
  assert.ok(near(await ev("1+t*1", { t: 1 }), 2) && near(await ev("1*(1+t)", { t: 1 }), 2), "square corner (1,1) -> (2,2)");
  // det A = 1*2 - 1*0 = 2
  assert.ok(near(await ev("1*2-1*0"), 2), "det A = 2");
  // parallelogram with edges (1,0) and (t, 1+t): area = 1*(1+t) - 0*t = 1+t -> 2 at t = 1
  assert.ok(yes(await cas({ op: "equivalent", expr: "1*(1+t)-0*t", other: "1+t" })), "area(t) = 1+t");
  assert.ok(near(await ev("1+t", { t: 1 }), 2), "area(1) = 2");
  // shoelace of (0,0),(1,0),(2,2),(1,2) = 2
  assert.ok(near(await ev("((0*0-1*0)+(1*2-2*0)+(2*2-1*2)+(1*0-0*2))/2"), 2), "shoelace area = 2");
  // general: det of [[a,b],[c,d]] is ad - bc and the area scales by |det| for any shape (checked on the 2x3 rectangle: 6 -> 12)
  assert.ok(near(await ev("abs(1*2-1*0)*2*3"), 12), "2x3 rectangle area 6 -> 12");
  log("CAS: columns of A, linearity, p(t) endpoints, area(t)=1+t, det=2, shoelace=2, 2x3 rectangle 6 -> 12");

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Matrices as linear transformations and the determinant",
    audience: "university",
    recap: false,
    beats: [{
      title: "The question",
      caption: "A 2 by 2 matrix moves every point of the plane. How does it change area?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `A = \\begin{pmatrix} 1 & 1 \\\\ 0 & 2 \\end{pmatrix} \\qquad \\mathbf{x} \\mapsto A\\mathbf{x}`, at: [640, 330], size: 60 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  // plane: 9 x 9 units in a 520 px square at (60,95): 57.8 px per unit, centre (320, 355)
  await call("layout_axes", { id: "ax", x_range: [-4.5, 4.5, 1], y_range: [-4.5, 4.5, 1], rect: [60, 95, 520, 520] });
  await call("var_add", { name: "t", value: 0 });
  const grp = [];
  // faint original grid (ghost) and live transformed grid; p(t) = (x + t y, y (1 + t))
  for (let a = -2; a <= 2; a++) {
    await call("shape_segment", { id: `gv${a + 2}`, space: "ax", from: [a, -2], to: [a, 2], style: { color: HEX.ghost, width: 2 } });
    await call("shape_segment", { id: `gh${a + 2}`, space: "ax", from: [-2, a], to: [2, a], style: { color: HEX.ghost, width: 2 } });
    await call("shape_segment", { id: `tv${a + 2}`, space: "ax", from: [`${a} + t*(-2)`, "-2*(1+t)"], to: [`${a} + t*2`, "2*(1+t)"], style: { color: HEX.grid, width: 3 } });
    await call("shape_segment", { id: `th${a + 2}`, space: "ax", from: [`-2 + t*${a}`, `${a}*(1+t)`], to: [`2 + t*${a}`, `${a}*(1+t)`], style: { color: HEX.grid, width: 3 } });
    grp.push(`gv${a + 2}`, `gh${a + 2}`, `tv${a + 2}`, `th${a + 2}`);
  }
  await call("shape_polygon", { id: "sq", space: "ax", points: [[0, 0], [1, 0], ["1+t", "1+t"], ["t", "1+t"]], style: { color: HEX.sq, width: 4, fill: HEX.sq, fill_opacity: 0.35 } });
  await call("shape_arrow", { id: "ei", space: "ax", from: [0, 0], to: [1, 0], style: { color: HEX.i, width: 6 } });
  await call("shape_arrow", { id: "ej", space: "ax", from: [0, 0], to: ["t", "1+t"], style: { color: HEX.j, width: 6 } });

  const RX = 950;
  await call("text_math", { id: "mat", tex: `A = \\begin{pmatrix} \\color{${HEX.i}}{1} & \\color{${HEX.j}}{1} \\\\ \\color{${HEX.i}}{0} & \\color{${HEX.j}}{2} \\end{pmatrix}`, at: [RX, 185], size: 60 });
  await call("text_math", { id: "cols", tex: `A\\mathbf{e}_1 = \\color{${HEX.i}}{\\begin{pmatrix} 1 \\\\ 0 \\end{pmatrix}} \\qquad A\\mathbf{e}_2 = \\color{${HEX.j}}{\\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}}`, at: [RX, 340], size: 44 });
  await call("text_value", { id: "area", template: "area of the square = {1+t:.2f}", at: [RX, 440], size: 34, style: { color: HEX.sq } });
  await call("text_math", { id: "det", tex: `\\color{${HEX.sq}}{\\det A} = 1\\cdot 2 - 1\\cdot 0 = 2`, at: [RX, 540], size: 52 });
  await call("text_math", { id: "recap", tex: `\\text{area scale factor} = |\\det A| \\qquad \\det A = 0 \\;\\Rightarrow\\; \\text{plane squashed flat}`, at: [640, 250], size: 40, color: HEX.good });
  await call("text_math", { id: "recap2", tex: `\\det\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix} = ad - bc`, at: [640, 430], size: 56 });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, duration, at, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const ghost = grp.filter((n) => n.startsWith("g"));
  const live = grp.filter((n) => n.startsWith("t"));

  await beat("B2", "Picture the plane with its grid and the unit square. The two basis vectors are the edges of that square.", [
    fo("q", 0),
    dr("ax", 0.4, 0.8),
    ...ghost.map((n) => fi(n, 1.0, 0.6)),
    fi("sq", 1.6), fi("ei", 2.0), fi("ej", 2.0),
  ], { min_duration: 6 });
  await beat("B3", "The columns of A say where the basis vectors land: e1 goes to (1, 0), e2 goes to (1, 2).", [
    wr("mat", 0.2, 1.6), wr("cols", 2.0, 2.0),
  ], { min_duration: 6 });
  await beat("B4", "Apply A to every point: the grid bends into slanted lines, but stays straight, parallel and evenly spaced.", [
    ...live.map((n) => fi(n, 0, 0.4)),
    tw("t", 1, 3.2, 0.8),
  ], { min_duration: 6 });
  await beat("B5", "The unit square becomes a parallelogram. Its area is the factor by which A scales every area.", [
    fo("cols", 0), fi("area", 0.4),
  ], { min_duration: 6 });
  await beat("B6", "That factor is the determinant: det A = ad - bc = 1 times 2 minus 1 times 0, which is 2.", [
    wr("det", 0.4, 2.0),
  ], { min_duration: 6 });
  const everything = ["ax", "sq", "ei", "ej", "mat", "area", "det", ...grp];
  await beat("B7", "A determinant of 0 would squash the whole plane onto a line.", [
    ...everything.map((n) => fo(n, 0)),
    wr("recap", 0.6, 2.0), wr("recap2", 2.8, 1.8),
  ], { min_duration: 6 });

  // ============================================================ 5. quality loop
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
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""} ${JSON.stringify(f2.data?.remaining ?? []).slice(0, 600)}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ============================================================ 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "u01" });
    copyFileSync(join(root, "web/src/scenes/u01.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/u01.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/u01.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/u01-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
