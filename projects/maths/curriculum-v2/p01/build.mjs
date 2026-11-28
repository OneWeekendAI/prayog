// p01 v2: addition with carrying on a number line (primary). Only MCP tool calls.
//   node projects/maths/curriculum-v2/p01/build.mjs [--sheet-only] [--no-video]
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect } from "../../taylor/mcp.mjs";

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
let casCount = 0;

try {
  // 0. orient
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Addition with carrying on a number line", length: "45 seconds", audience: "primary school" } });
  for (const u of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri: u });
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });

  // 1. CAS
  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr })); // constants need no vars now
    casCount++;
    assert.equal(v, want, `${expr} = ${v}, wanted ${want}`);
    log(`cas: ${expr} = ${v}`);
  };
  await ev("8+7", 15); await ev("3+2+1", 6); await ev("38+27", 65);
  await ev("38+20", 58); await ev("58+2", 60); await ev("60+5", 65); await ev("2+5", 7);
  const eq = String(await call("cas", { op: "equivalent", expr: "38+20+2+5", other: "38+27" })); casCount++;
  assert.ok(/^equivalent/i.test(eq), eq);
  log("cas equivalent:", eq);
  const ex = String(await call("cas", { op: "expand", expr: "(30+8)+(20+7)" })); casCount++;
  log("cas expand (30+8)+(20+7):", ex);
  assert.ok(ex.includes("65"), ex);

  // 2. title + question (audience set first, via storyboard)
  await call("lesson_storyboard", {
    title: "Adding with carrying",
    audience: "primary",
    recap: false,
    beats: [{
      title: false,
      caption: "What is $38 + 27$? Let's add the ones first, then the tens.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: "\\color{#ffd166}{38} + \\color{#58c4dd}{27} = \\ ?", at: [640, 300], size: 110 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // 3. objects
  await call("layout_columns_addition", { id: "col", a: 38, b: 27, op: "+", at: [400, 290], size: 100 });
  await call("text_math", { id: "s1", tex: "\\color{#58c4dd}{8 + 7 = 15}", at: [960, 250], size: 64 });
  await call("text_math", { id: "s1b", tex: "15 = \\color{#ff8a65}{1}\\text{ ten} + \\color{#58c4dd}{5}\\text{ ones}", at: [960, 360], size: 44 });
  await call("text_math", { id: "s2", tex: "\\color{#ffd166}{3 + 2 + \\color{#ff8a65}{1} = 6}", at: [960, 300], size: 64 });

  await call("layout_number_line", { id: "nl", range: [35, 70, 5], at: [640, 470], length: 1120, style: { color: "muted", width: 4 } });
  const jumps = [["j0", 38, 58, "+20", "accent"], ["j1", 58, 60, "+2", "warn"], ["j2", 60, 65, "+5", "a"]];
  for (const [id, f, t, lab, col] of jumps) await call("number_line_jump", { id, line: "nl", from: f, to: t, label: lab, style: { color: col, width: 6 }, label_size: 44 });
  for (const [id, v, col] of [["p38", 38, "accent"], ["p58", 58, "accent"], ["p60", 60, "warn"], ["p65", 65, "good"]])
    await call("shape_point", { id, at: [640 + (v - 52.5) * 1120 / 35, 470], style: { color: col, width: 16 } });
  await call("text_math", { id: "why", tex: "\\text{crossing } 60 = \\text{a new ten (the carry)}", at: [640, 130], size: 44, color: "warn" });
  await call("text_math", { id: "rec", tex: "\\color{#ffd166}{38} + \\color{#58c4dd}{27} = \\color{#83e377}{65}", at: [640, 270], size: 120 });
  await call("text_math", { id: "rec2", tex: "8 + 7 = 15 \\;\\to\\; \\text{write } 5,\\ \\text{carry } \\color{#ff8a65}{1}", at: [640, 450], size: 56 });

  // 4. beats (append to storyboard)
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.8) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, color, at) => ({ tool: "anim_highlight", args: { target, color, duration: 1 }, at });
  const colAll = ["col_a0", "col_b0", "col_a1", "col_b1", "col_op", "col_rule", "col_r0", "col_r1", "col_c1"];
  await call("lesson_storyboard", {
    title: "Adding with carrying", append: true, recap: false, show_titles: false,
    beats: [
      { caption: "Stack the numbers. Start with the ones: $8 + 7 = 15$.", steps: [
        fo("q", 0),
        fi("col_a1", 0.4), fi("col_a0", 0.4), fi("col_op", 0.8), fi("col_b1", 0.8), fi("col_b0", 0.8), dr("col_rule", 1.2),
        wr("s1", 2.0, 1.2) ] },
      { caption: "15 is one ten and five ones. Write 5, and carry the 1 ten to the tens column.", steps: [
        fi("s1b", 0, 0.8), fi("col_r0", 1.0, 0.6), fi("col_c1", 2.2, 0.8) ] },
      { caption: "Now the tens: $3 + 2 + 1 = 6$. So the answer is 65.", steps: [
        fo("s1", 0), fo("s1b", 0), wr("s2", 0.7, 1.2), fi("col_r1", 2.2, 0.6) ] },
      { caption: "Check on a number line. Start at 38 and jump 20.", steps: [
        ...[...colAll, "s2"].map((o) => fo(o, 0)),
        fi("nl", 0.7, 0.8), fi("p38", 1.5), dr("j0", 2.2, 1.0), fi("j0_label", 2.8), fi("p58", 3.2) ] },
      { caption: "Add 7 more: jump 2 to reach 60, a brand new ten, then jump 5 more.", steps: [
        dr("j1", 0.2, 0.7), fi("j1_label", 0.6), fi("p60", 0.9), fi("why", 1.4, 0.8),
        dr("j2", 2.8, 0.9), fi("j2_label", 3.3), fi("p65", 3.7) ] },
      { caption: "Both ways agree: $38 + 27 = 65$. Write the ones, carry the ten.", steps: [
        ...["nl", "j0", "j1", "j2", "j0_label", "j1_label", "j2_label", "p38", "p58", "p60", "p65", "why"].map((o) => fo(o, 0)),
        wr("rec", 0.7, 1.4), fi("rec2", 2.4, 0.8) ] },
    ],
  });

  // 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {}); log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 13 }); log(`retime: ${rt.summary ?? ""}`);
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, issues: l2.data?.issues ?? [], cas: casCount, duration: sum.data?.duration }));

  // 6. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/p01/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/p01.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p01v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
