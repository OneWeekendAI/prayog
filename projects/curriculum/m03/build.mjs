// m03: Solving linear equations (3x + 5 = 20, balance steps), middle school, built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/m03");
const sheetOnly = process.argv.slice(2).includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { x: "#ffd166", op: "#ff8a65", good: "#81c784", beam: "#58c4dd", muted: "#c9ced6" };

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });

  // ---- 1. CAS checks on every step
  const eqv = async (a, b) => { const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`); };
  const ev = async (e, x = 0) => Number(await call("cas", { op: "evaluate", expr: e, vars: { x } })); // WORKAROUND 1: evaluate demands vars even for constants
  assert.equal(await ev("3*x+5", 5), 20); // x = 5 satisfies 3x+5 = 20
  assert.equal(await ev("20-5"), 15);
  assert.equal(await ev("15/3"), 5);
  assert.equal(await ev("3*5+5"), 20);
  // each step keeps the same solution: (3x+5)-5 = 3x, (3x)/3 = x
  await eqv("3*x+5-5", "3*x");
  await eqv("3*x/3", "x");
  // equation-level equivalence via difference: lhs-rhs vanishes at x=5 in every form
  for (const f of ["3*x+5-20", "3*x+5-5-(20-5)", "3*x-15", "3*x/3-15/3", "x-5"]) assert.equal(await ev(f, 5), 0, f);
  // and not at another value, so the steps are not trivial
  assert.notEqual(await ev("x-5", 4), 0);
  const sol = await call("cas", { op: "solve", expr: "3*x+5-20", var: "x" }).catch((e) => `solve unavailable: ${e.message.slice(0, 120)}`);
  log(`cas solve: ${typeof sol === "string" ? sol : JSON.stringify(sol)}`);
  log("cas ok: 3x+5=20 -> 3x=15 -> x=5, check 3*5+5=20");

  // ---- 2. title + first beat
  await call("lesson_storyboard", {
    title: "Solving linear equations: 3x + 5 = 20",
    recap: false,
    beats: [{
      title: "The balance",
      caption: "An equation is a balance. Whatever we do to one side, we do to the other.",
      steps: [
        { tool: "text_math", args: { id: "e0", tex: `\\color{${HEX.x}}{3x} + 5 = 20`, at: [640, 330], size: 80 } },
        { tool: "anim_write", args: { target: "e0", duration: 1.5 }, at: 0.3 },
      ],
    }],
  });

  // ---- 3. objects
  const T = (id, tex, at, size = 72) => call("text_math", { id, tex, at, size });
  await T("e1", `\\color{${HEX.x}}{3x} + 5 \\color{${HEX.op}}{- 5} = 20 \\color{${HEX.op}}{- 5}`, [640, 200]);
  await T("e2", `\\color{${HEX.x}}{3x} = 15`, [640, 200]);
  await T("e3", `\\frac{\\color{${HEX.x}}{3x}}{\\color{${HEX.op}}{3}} = \\frac{15}{\\color{${HEX.op}}{3}}`, [640, 200]);
  await T("e4", `\\color{${HEX.x}}{x} = \\color{${HEX.good}}{5}`, [640, 200]);
  await call("shape_segment", { id: "beam", from: [330, 430], to: [950, 430], style: { color: HEX.beam, width: 6 } });
  await call("shape_polygon", { id: "pivot", points: [[600, 540], [680, 540], [640, 436]], style: { color: HEX.beam, width: 4, fill: HEX.beam, fill_opacity: 0.4 } });
  const pan = (id, tex, x) => T(id, tex, [x, 375], 56);
  await pan("L0", `3x + 5`, 440); await pan("R0", `20`, 840);
  await pan("L1", `\\color{${HEX.x}}{3x}`, 440); await pan("R1", `15`, 840);
  await pan("L2", `\\color{${HEX.x}}{x}`, 440); await pan("R2", `\\color{${HEX.good}}{5}`, 840);
  await T("chk", `3(5) + 5 = 15 + 5 = \\color{${HEX.good}}{20}`, [640, 420], 64);

  // ---- 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "We want x alone. First undo the plus 5: subtract 5 from both sides, and the balance stays level.", [
    fo("e0", 0), dr("beam", 0.3, 0.6), dr("pivot", 0.3, 0.6), fi("L0", 0.8), fi("R0", 0.8), wr("e1", 1.2, 1.6),
  ], { min_duration: 4 });
  await beat("B3", "Plus 5 and minus 5 cancel on the left, so only 3x is left. On the right, 20 minus 5 is 15.", [
    fo("e1", 0), fo("L0", 0), fo("R0", 0), wr("e2", 0.5, 1), fi("L1", 0.5), fi("R1", 0.5),
  ], { min_duration: 3 });
  await beat("B4", "3x means 3 times x. To undo times 3, divide both sides by 3.", [
    fo("e2", 0), wr("e3", 0.5, 1.4), fo("L1", 1.8), fo("R1", 1.8),
  ], { min_duration: 4 });
  await beat("B5", "That leaves x = 5. One x balances 5.", [
    fo("e3", 0), wr("e4", 0.5, 1), fi("L2", 0.6), fi("R2", 0.6),
    { tool: "anim_highlight", args: { target: "e4", color: HEX.good, duration: 1 }, at: 1.6 },
  ], { min_duration: 3 });
  await beat("B6", "Always check: put 5 back in. 3 times 5 is 15, plus 5 is 20. Both sides match, so x = 5 is right.", [
    fo("L2", 0), fo("R2", 0), fo("beam", 0), fo("pivot", 0), wr("chk", 0.6, 1.6),
  ], { min_duration: 4 });

  // ---- 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  // ---- 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 16, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "m03" });
    copyFileSync(join(root, "web/src/scenes/m03.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/m03.json"));
    await call("export_vtt", { path: "exports/curriculum/m03.vtt" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/m03.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m03-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
