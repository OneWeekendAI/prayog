// p01: addition with carrying on a number line (primary). Only MCP tool calls.
//   node projects/eval/p01/build.mjs [--sheet-only] [--no-video]
import { writeFileSync, copyFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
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
const HEX = { ones: "#58c4dd", tens: "#ffd166", carry: "#ff8a65", good: "#83e377", muted: "#c9ced6" };
let casCount = 0;

try {
  // 0. orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Addition with carrying on a number line", length: "45 seconds", audience: "primary school" } });
  log("prompt ok", JSON.stringify(pr).length);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log("read", u, r.contents[0].text.length); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });

  // 1. CAS: every number step
  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr, vars: { x: 0 } })); // workaround 1: evaluate demands vars even for constants
    casCount++;
    assert.equal(v, want, `${expr} = ${v}, wanted ${want}`);
    log(`cas: ${expr} = ${v}`);
  };
  await ev("8+7", 15);
  await ev("15-10", 5);
  await ev("3+2+1", 6);
  await ev("38+27", 65);
  await ev("38+20", 58);
  await ev("58+2", 60);
  await ev("60+5", 65);
  await ev("2+5", 7);
  await ev("20+7", 27);
  const eq = String(await call("cas", { op: "equivalent", expr: "38+20+2+5", other: "38+27" })); casCount++;
  assert.ok(/true|equivalent|yes/i.test(eq) && !/not/i.test(eq), eq);
  log("cas: 38+20+2+5 == 38+27:", eq);

  // 2. title + question
  await call("lesson_storyboard", {
    title: "Adding with carrying",
    audience: "primary",
    recap: false,
    beats: [{
      title: "The question",
      caption: "What is 38 + 27? Let's add the ones first, then the tens.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.tens}}{38} + \\color{${HEX.ones}}{27} = \\ ?`, at: [640, 330], size: 96 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // 3. column addition objects (digits at fixed columns)
  const X10 = 560, X1 = 680, Y1 = 270, Y2 = 380, YR = 510;
  const dig = (id, d, x, y, color, size = 110) => call("text_math", { id, tex: String(d), at: [x, y], size, color });
  await dig("a3", 3, X10, Y1, "#e8eaed"); await dig("a8", 8, X1, Y1, "#e8eaed");
  await call("text_math", { id: "plus", tex: "+", at: [440, Y2], size: 100, color: "#e8eaed" });
  await dig("b2", 2, X10, Y2, "#e8eaed"); await dig("b7", 7, X1, Y2, "#e8eaed");
  await call("shape_segment", { id: "bar", from: [400, 440], to: [760, 440], style: { color: "#e8eaed", width: 5 } });
  await dig("r5", 5, X1, YR, HEX.ones); await dig("r6", 6, X10, YR, HEX.tens);
  await dig("cy", 1, X10 - 10, 150, HEX.carry, 70);
  await call("text_add", { id: "onesT", text: "ones", at: [X1, 590], size: 30, style: { color: HEX.ones } });
  await call("text_add", { id: "tensT", text: "tens", at: [X10, 590], size: 30, style: { color: HEX.tens } });
  await call("text_math", { id: "s1", tex: `\\color{${HEX.ones}}{8 + 7 = 15}`, at: [1000, 300], size: 60 });
  await call("text_math", { id: "s1b", tex: `15 = \\color{${HEX.carry}}{1}\\text{ ten} + \\color{${HEX.ones}}{5}\\text{ ones}`, at: [1000, 400], size: 40 });
  await call("text_math", { id: "s2", tex: `\\color{${HEX.tens}}{3 + 2 + \\color{${HEX.carry}}{1} = 6}`, at: [1000, 330], size: 60 });

  // 4. number line
  const LEN = 1100, R0 = 35, R1 = 70, CX = 640, NY = 520;
  const px = (v) => CX + (v - (R0 + R1) / 2) * (LEN / (R1 - R0));
  await call("layout_number_line", { id: "nl", range: [R0, R1, 5], at: [CX, NY], length: LEN, style: { color: "#c9ced6", width: 4 } });
  const jumps = [[38, 58, "+20", HEX.tens], [58, 60, "+2", HEX.carry], [60, 65, "+5", HEX.ones]];
  for (const [i, [a, b, lab, col]] of jumps.entries()) {
    const cx = (px(a) + px(b)) / 2, r = (px(b) - px(a)) / 2;
    await call("shape_arc", { id: `j${i}`, center: [cx, NY], radius: r, from_angle: 0, to_angle: 180, arrow: "end", style: { color: col, width: 6 } });
    await call("text_math", { id: `jl${i}`, tex: lab, at: [cx, NY - r - 28], size: 48, color: col });
  }
  for (const [id, v, col] of [["p38", 38, HEX.tens], ["p58", 58, HEX.tens], ["p60", 60, HEX.carry], ["p65", 65, HEX.good]]) {
    await call("shape_point", { id, at: [px(v), NY], style: { color: col, width: 14 } });
    await call("text_math", { id: `${id}l`, tex: String(v), at: [px(v) + (v === 58 ? -26 : v === 60 ? 26 : 0), NY + 72], size: 52, color: col });
  }
  await call("text_math", { id: "why", tex: `\\text{crossing } 60 = \\text{a new ten (the carry)}`, at: [640, 85], size: 36, color: HEX.carry });

  // 5. recap
  await call("text_math", { id: "rec", tex: `\\color{${HEX.tens}}{38} + \\color{${HEX.ones}}{27} = \\color{${HEX.good}}{65}`, at: [640, 280], size: 100 });
  await call("text_math", { id: "rec2", tex: `8 + 7 = 15 \\;\\to\\; \\text{write } 5,\\ \\text{carry } \\color{${HEX.carry}}{1}`, at: [640, 440], size: 50 });

  // 6. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Stack the numbers. Start with the ones: 8 + 7 = 15.", [
    fo("q", 0),
    fi("a3", 0.4), fi("a8", 0.4), fi("plus", 0.8), fi("b2", 0.8), fi("b7", 0.8), dr("bar", 1.2),
    fi("onesT", 1.6), fi("tensT", 1.6),
    wr("s1", 2.4, 1.2),
    { tool: "anim_highlight", args: { target: "a8", color: HEX.ones, duration: 1 }, at: 2.4 },
    { tool: "anim_highlight", args: { target: "b7", color: HEX.ones, duration: 1 }, at: 2.4 },
  ], { min_duration: 6 });
  await beat("B3", "15 is one ten and five ones. Write 5, and carry the 1 ten to the tens column.", [
    fi("s1b", 0, 0.8), fi("r5", 1.0, 0.6), fi("cy", 2.2, 0.8),
    { tool: "anim_pulse", args: { target: "cy", duration: 0.8 }, at: 3.2 },
  ], { min_duration: 6 });
  await beat("B4", "Now the tens: 3 + 2 + the carried 1 makes 6. So the answer is 65.", [
    fo("s1", 0), fo("s1b", 0), wr("s2", 0.7, 1.2), fi("r6", 2.2, 0.6),
    { tool: "anim_highlight", args: { target: "cy", color: HEX.carry, duration: 1 }, at: 1.2 },
  ], { min_duration: 6 });
  const colObjs = ["a3", "a8", "plus", "b2", "b7", "bar", "r5", "r6", "cy", "onesT", "tensT", "s2"];
  await beat("B5", "Check on a number line. Start at 38 and jump 20.", [
    ...colObjs.map((o) => fo(o, 0)),
    fi("nl", 0.7, 0.8), fi("p38", 1.5), fi("p38l", 1.5),
    dr("j0", 2.2, 1.0), fi("jl0", 2.8), fi("p58", 3.2), fi("p58l", 3.2),
  ], { min_duration: 6 });
  await beat("B6", "Add 7 more: jump 2 to reach 60, a brand new ten, then jump 5 more.", [
    dr("j1", 0.2, 0.7), fi("jl1", 0.6), fi("p60", 0.9), fi("p60l", 0.9), fi("why", 1.4, 0.8),
    dr("j2", 2.8, 0.9), fi("jl2", 3.3), fi("p65", 3.7), fi("p65l", 3.7),
    { tool: "anim_pulse", args: { target: "p65l", duration: 0.8 }, at: 4.2 },
  ], { min_duration: 7 });
  const nlObjs = ["nl", "j0", "j1", "j2", "jl0", "jl1", "jl2", "p38", "p58", "p60", "p65", "p38l", "p58l", "p60l", "p65l", "why"];
  await beat("B7", "Both ways agree: 38 + 27 = 65. Remember: write the ones, carry the ten.", [
    ...nlObjs.map((o) => fo(o, 0)),
    wr("rec", 0.7, 1.4), fi("rec2", 2.4, 0.8),
  ], { min_duration: 6 });

  // 7. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? ""}`);
  let l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, issues: l2.data?.issues ?? [], cas: casCount, duration: sum.data?.duration }));

  // 8. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval_p01" });
    copyFileSync(join(root, "web/src/scenes/eval_p01.json"), join(here, "scene.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/p01.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p01-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
