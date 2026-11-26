// u02: Eigenvectors and eigenvalues, built only through lemma-mcp tool calls.
// node projects/curriculum/u02/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/u02");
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
const HEX = { v1: "#58c4dd", v2: "#83e377", w: "#ff8a65", lam: "#ffd166", grid: "#4fc3f7", ghost: "#5a6270", muted: "#c9ced6", good: "#83e377" };

try {
  // ============================================================ 0. orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Eigenvectors and eigenvalues", length: "45s", audience: "first-year university" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "lemma://catalog" });
  const sg = await c.request("resources/read", { uri: "lemma://style-guide" });
  log(`catalog ${cat.contents[0].text.length} chars, style guide ${sg.contents[0].text.length} chars`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  // A = [[3,1],[0,2]]. p(t) = p + t(Ap - p) = ((1+2t)x + t y, (1+t) y).
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  assert.ok(near(await ev("3*1+1*0"), 3) && near(await ev("0*1+2*0"), 0), "A v1 = 3 v1");
  assert.ok(near(await ev("3*1+1*(-1)"), 2) && near(await ev("0*1+2*(-1)"), -2), "A v2 = 2 v2");
  assert.ok(near(await ev("3*0+1*1"), 1) && near(await ev("0*0+2*1"), 2), "A w = (1,2)");
  assert.ok(!near(await ev("3*0+1*1"), 0), "w leaves its span (x-component 1 != 0)");
  assert.ok(near(await ev("(1+2*t)*1+t*0", { t: 1 }), 3) && near(await ev("(1+t)*0", { t: 0.5 }), 0), "v1(t) stays on y=0, ends at (3,0)");
  assert.ok(yes(await cas({ op: "equivalent", expr: "(1+2*t)*1+t*(-1)", other: "1+t" })), "v2(t) x = 1+t");
  assert.ok(yes(await cas({ op: "equivalent", expr: "(1+t)*(-1)", other: "-(1+t)" })), "v2(t) y = -(1+t), so y = -x always");
  assert.ok(near(await ev("(1+2*t)*0+t*1", { t: 1 }), 1) && near(await ev("(1+t)*1", { t: 1 }), 2), "w(1) = (1,2)");
  assert.ok(yes(await cas({ op: "equivalent", expr: "(3-l)*(2-l)-1*0", other: "l^2-5*l+6" })), "char poly");
  assert.ok(near(await ev("l^2-5*l+6", { l: 3 }), 0) && near(await ev("l^2-5*l+6", { l: 2 }), 0), "roots 2 and 3");
  assert.ok(!near(await ev("l^2-5*l+6", { l: 1 }), 0), "1 is not a root");
  assert.ok(near(await ev("3+2"), 5) && near(await ev("3*2"), 6), "trace/det");
  log("CAS: Av1=3v1, Av2=2v2, Aw=(1,2) off its line, v1(t),v2(t) stay on their lines, char poly l^2-5l+6, roots 2,3");

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Eigenvectors and eigenvalues",
    recap: false,
    beats: [{
      title: "The question",
      caption: "A matrix turns vectors. Are there special vectors it only stretches?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `A = \\begin{pmatrix} 3 & 1 \\\\ 0 & 2 \\end{pmatrix} \\qquad \\mathbf{x} \\mapsto A\\mathbf{x}`, at: [640, 330], size: 60 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  await call("layout_axes", { id: "ax", x_range: [-4.5, 4.5, 1], y_range: [-4.5, 4.5, 1], rect: [60, 95, 520, 520] });
  await call("var_add", { name: "t", value: 0 });
  const grp = [];
  for (let k = 0; k <= 4; k++) {
    const a = (k - 2) / 2;
    await call("shape_segment", { id: `gv${k}`, space: "ax", from: [a, -1], to: [a, 1], style: { color: HEX.ghost, width: 2 } });
    await call("shape_segment", { id: `gh${k}`, space: "ax", from: [-1, a], to: [1, a], style: { color: HEX.ghost, width: 2 } });
    await call("shape_segment", { id: `tv${k}`, space: "ax", from: [`(1+2*t)*${a} - t`, "-(1+t)"], to: [`(1+2*t)*${a} + t`, "(1+t)"], style: { color: HEX.grid, width: 2 } });
    await call("shape_segment", { id: `th${k}`, space: "ax", from: [`-(1+2*t) + t*${a}`, `${a}*(1+t)`], to: [`(1+2*t) + t*${a}`, `${a}*(1+t)`], style: { color: HEX.grid, width: 2 } });
    grp.push(`gv${k}`, `gh${k}`, `tv${k}`, `th${k}`);
  }
  await call("shape_segment", { id: "L1", space: "ax", from: [-4.3, 0], to: [4.3, 0], style: { color: HEX.v1, width: 2, dash: [10, 8] } });
  await call("shape_segment", { id: "L2", space: "ax", from: [-4.3, 4.3], to: [4.3, -4.3], style: { color: HEX.v2, width: 2, dash: [10, 8] } });
  await call("shape_segment", { id: "L3", space: "ax", from: [0, -4.3], to: [0, 4.3], style: { color: HEX.w, width: 2, dash: [10, 8] } });
  await call("shape_arrow", { id: "a1", space: "ax", from: [0, 0], to: ["1+2*t", 0], style: { color: HEX.v1, width: 6 } });
  await call("shape_arrow", { id: "a2", space: "ax", from: [0, 0], to: ["1+t", "-(1+t)"], style: { color: HEX.v2, width: 6 } });
  await call("shape_arrow", { id: "a3", space: "ax", from: [0, 0], to: ["t", "1+t"], style: { color: HEX.w, width: 6 } });

  const RX = 930;
  await call("text_math", { id: "mat", tex: `A = \\begin{pmatrix} 3 & 1 \\\\ 0 & 2 \\end{pmatrix}`, at: [RX, 170], size: 56 });
  await call("text_math", { id: "e1", tex: `\\color{${HEX.v1}}{A\\mathbf{v}_1} = \\color{${HEX.lam}}{3}\\,\\color{${HEX.v1}}{\\mathbf{v}_1}`, at: [RX, 300], size: 52 });
  await call("text_math", { id: "e2", tex: `\\color{${HEX.v2}}{A\\mathbf{v}_2} = \\color{${HEX.lam}}{2}\\,\\color{${HEX.v2}}{\\mathbf{v}_2}`, at: [RX, 400], size: 52 });
  await call("text_math", { id: "e3", tex: `\\color{${HEX.w}}{A\\mathbf{w}} \\neq \\lambda\\,\\color{${HEX.w}}{\\mathbf{w}}`, at: [RX, 500], size: 52 });
  await call("text_math", { id: "def", tex: `A\\mathbf{v} = \\color{${HEX.lam}}{\\lambda}\\,\\mathbf{v} \\quad (\\mathbf{v} \\neq \\mathbf{0})`, at: [RX, 300], size: 52 });
  await call("text_math", { id: "cp", tex: `\\det(A - \\lambda I) = (3-\\lambda)(2-\\lambda) = 0`, at: [RX, 400], size: 40 });
  await call("text_math", { id: "cp2", tex: `\\lambda = \\color{${HEX.lam}}{3},\\ \\color{${HEX.lam}}{2}`, at: [RX, 500], size: 52 });
  await call("text_math", { id: "recap", tex: `\\text{eigenvector: } A\\mathbf{v} = \\lambda\\mathbf{v} \\;\\Rightarrow\\; \\mathbf{v} \\text{ stays on its span}`, at: [640, 250], size: 40, color: HEX.good });
  await call("text_math", { id: "recap2", tex: `\\det(A - \\lambda I) = 0 \\;\\Rightarrow\\; \\text{eigenvalues } \\lambda`, at: [640, 430], size: 50 });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (v, to, duration, at, ease = "smooth") => ({ tool: "anim_tween_var", args: { var: v, to, duration, ease }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const ghost = grp.filter((n) => n.startsWith("g"));
  const live = grp.filter((n) => n.startsWith("t"));

  await beat("B2", "Three vectors sit on the plane, each with the line it spans, shown dashed.", [
    fo("q", 0),
    dr("ax", 0.4, 0.8),
    ...ghost.map((n) => fi(n, 1.0, 0.6)),
    fi("L1", 1.4), fi("L2", 1.4), fi("L3", 1.4),
    fi("a1", 2.0), fi("a2", 2.0), fi("a3", 2.0),
    wr("mat", 2.2, 1.4),
  ], { min_duration: 6 });
  await beat("B3", "Now apply A to every point and watch what happens to each vector.", [
    ...live.map((n) => fi(n, 0, 0.4)),
    tw("t", 1, 3.6, 0.8),
  ], { min_duration: 6 });
  await beat("B4", "The blue and green vectors stay on their lines and are only stretched. The orange one is turned off its line.", [
    wr("e1", 0.2, 1.4), wr("e2", 1.8, 1.4), wr("e3", 3.4, 1.4),
  ], { min_duration: 6.5 });
  await beat("B5", "Such a vector is an eigenvector: A v equals lambda v. The stretch factor lambda is its eigenvalue.", [
    fo("e1", 0), fo("e2", 0), fo("e3", 0), wr("def", 0.5, 2.0),
  ], { min_duration: 6 });
  await beat("B6", "To find lambda, solve det of A minus lambda I equal to 0. Here that gives 3 and 2.", [
    wr("cp", 0.3, 2.0), wr("cp2", 2.6, 1.4),
  ], { min_duration: 6.5 });
  const everything = ["ax", "a1", "a2", "a3", "L1", "L2", "L3", "mat", "def", "cp", "cp2", ...grp];
  await beat("B7", "Eigenvectors are the directions a matrix does not turn, and eigenvalues say how much it stretches them.", [
    ...everything.map((n) => fo(n, 0)),
    wr("recap", 0.6, 2.2), wr("recap2", 3.0, 1.8),
  ], { min_duration: 6.5 });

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
    await call("scene_save", { name: "u02" });
    copyFileSync(join(root, "web/src/scenes/u02.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/u02.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/u02.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/u02-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
