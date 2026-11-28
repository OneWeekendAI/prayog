// p01 v3: addition with carrying on a number line (primary). Only MCP tool calls.
//   node projects/maths/curriculum-v3/p01/build.mjs [--sheet-only] [--no-video]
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
  await call("layout_columns_addition", { id: "col", a: 38, b: 27, op: "+", at: [430, 300], size: 100 });
  await call("text_math", { id: "s1", tex: "\\color{#58c4dd}{8 + 7 = 15}", at: [950, 280], size: 90 });
  await call("text_math", { id: "s1b", tex: "15 = \\color{#ff8a65}{1}\\text{ ten} + \\color{#58c4dd}{5}\\text{ ones}", at: [950, 410], size: 64 });
  await call("text_math", { id: "s2", tex: "\\color{#ffd166}{3 + 2 + \\color{#ff8a65}{1} = 6}", at: [950, 330], size: 90 });

  await call("layout_number_line", { id: "nl", range: [35, 70, 5], at: [640, 470], length: 1200, tick_label_size: 36, style: { color: "muted", width: 4 } });
  const j_h = (id) => ({ j0: 200, j1: 90, j2: 120 })[id];
  const jumps = [["j0", 38, 58, "+20", "accent"], ["j1", 58, 60, "+2", "warn"], ["j2", 60, 65, "+5", "a"]];
  for (const [id, f, t, lab, col] of jumps) await call("number_line_jump", { id, line: "nl", from: f, to: t, label: lab, style: { color: col, width: 6 }, label_size: 56, height: j_h(id) });
  for (const [id, v, col] of [["p38", 38, "accent"], ["p58", 58, "accent"], ["p60", 60, "warn"], ["p65", 65, "good"]])
    await call("shape_point", { id, at: [640 + (v - 52.5) * 1200 / 35, 470], style: { color: col, width: 24 } });
  await call("text_math", { id: "why", tex: "\\text{crossing } 60 = \\text{the bundle of 10 (the carry)}", at: [640, 130], size: 44, color: "warn" });
  await call("text_math", { id: "rec", tex: "\\color{#ffd166}{38} + \\color{#58c4dd}{27} = \\color{#83e377}{65}", at: [640, 270], size: 120 });
  await call("text_math", { id: "rec2", tex: "8 + 7 = 15 \\;\\to\\; \\text{write } 5,\\ \\text{carry } \\color{#ff8a65}{1}", at: [640, 450], size: 56 });


  // 3b. tens-and-ones intuition (grid_of_squares + rearrange)
  const gs = (id, rows, cols, at, color) => call("grid_of_squares", { id, rows, cols, at, cell: 34, gap: 0, style: { color, fill: color, fill_opacity: 0.45, width: 2 } });
  await gs("tA", 10, 3, [150, 340], "accent");
  await gs("oA", 1, 8, [340, 340], "b");
  await gs("tB", 10, 2, [700, 340], "accent");
  await gs("oB", 1, 7, [880, 340], "b");
  await call("text_math", { id: "n38", tex: "\\color{#ffd166}{38}", at: [250, 130], size: 90 });
  await call("text_math", { id: "n27", tex: "\\color{#58c4dd}{27}", at: [790, 130], size: 90 });
  await call("text_math", { id: "tot", tex: "\\color{#ffd166}{6\\text{ tens}} + \\color{#58c4dd}{5\\text{ ones}} = 65", at: [640, 600], size: 70 });
  // rearrange is not allowed inside lesson_storyboard steps: same effect with anim_move per piece
  const rr = (pieces, tos, at = 0, dur = 1.2, st = 0.1) => pieces.map((t, i) => ({ tool: "anim_move", args: { target: t, to: tos[i], duration: dur }, at: at + i * st }));
  const stackPcs = ["oA_r0c0","oA_r0c1","oA_r0c2","oA_r0c3","oA_r0c4","oA_r0c5","oA_r0c6","oA_r0c7","oB_r0c5","oB_r0c6"];
  const stackTos = stackPcs.map((_, k) => [226, 340 + (k - 4.5) * 34]);
  const gridAll = ["tA", "oA", "tB", "oB", "n38", "n27", "tot"];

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

      { caption: "Think of 38 and 27 as tens and ones.", steps: [
        fo("q", 0), fi("tA", 0.5, 0.8), fi("oA", 0.9, 0.8), fi("n38", 0.5, 0.8), fi("tB", 1.6, 0.8), fi("oB", 2.0, 0.8), fi("n27", 1.6, 0.8) ] },
      { caption: "8 ones and 7 ones. Slide 2 ones across to fill a ten.", steps: [
        ...rr(["oB_r0c5", "oB_r0c6"], [[493, 340], [527, 340]], 0.4, 1.2, 0.2),
        { tool: "anim_highlight", args: { target: "oA", color: "warn", duration: 1 }, at: 2.0 } ] },
      { caption: "10 ones make 1 ten. That bundle is the carry!", steps: [
        ...rr(stackPcs, stackTos, 0.3, 1.2, 0.08),
        { tool: "anim_pulse", args: { target: "tA", duration: 1 }, at: 2.4 } ] },
      { caption: "Now count: 6 tens and 5 ones.", steps: [
        ...rr(["tB", "oB_r0c0","oB_r0c1","oB_r0c2","oB_r0c3","oB_r0c4"], [[290, 340],[560, 340],[594, 340],[628, 340],[662, 340],[696, 340]], 0.3, 1.4, 0.1),
        wr("tot", 2.0, 1.4) ] },
      { caption: "Stack the numbers. Start with the ones: $8 + 7 = 15$.", steps: [
        ...gridAll.map((o) => fo(o, 0)),
        fi("col_a1", 0.4), fi("col_a0", 0.4), fi("col_op", 0.8), fi("col_b1", 0.8), fi("col_b0", 0.8), dr("col_rule", 1.2),
        wr("s1", 2.0, 1.2) ] },
      { caption: "15 is one ten and five ones. Write 5, and carry the 1 ten to the tens column.", steps: [
        fi("s1b", 0, 0.8), fi("col_r0", 1.0, 0.6), fi("col_c1", 2.2, 0.8), { tool: "anim_pulse", args: { target: "col_c1", duration: 1 }, at: 3.1 } ] },
      { caption: "Now the tens: $3 + 2 + 1 = 6$. So the answer is 65.", steps: [
        fo("s1", 0), fo("s1b", 0), wr("s2", 0.7, 1.2), fi("col_r1", 2.2, 0.6), { tool: "anim_highlight", args: { target: "col_r1", color: "good", duration: 1 }, at: 3.0 } ] },
      { caption: "Check on a number line. Start at 38 and jump 20.", steps: [
        ...[...colAll, "s2"].map((o) => fo(o, 0)),
        fi("nl", 0.7, 0.8), fi("p38", 1.5), dr("j0", 2.2, 1.0), fi("j0_label", 2.8), fi("p58", 3.2) ] },
      { caption: "Add 7 more: jump 2 to reach 60, a brand new ten, then jump 5 more.", steps: [
        dr("j1", 0.2, 0.7), fi("j1_label", 0.6), fi("p60", 0.9), { tool: "anim_pulse", args: { target: "p60", duration: 1 }, at: 1.2 }, fi("why", 1.4, 0.8), { tool: "anim_highlight", args: { target: "why", color: "warn", duration: 1 }, at: 2.2 },
        dr("j2", 2.8, 0.9), fi("j2_label", 3.3), fi("p65", 3.7) ] },
      { caption: "Both ways agree: $38 + 27 = 65$. Write the ones, carry the ten.", steps: [
        ...["nl", "j0", "j1", "j2", "j0_label", "j1_label", "j2_label", "p38", "p58", "p60", "p65", "why"].map((o) => fo(o, 0)),
        { tool: "anim_write", args: { target: "rec", duration: 1.4, mode: "fade" }, at: 0.7 }, fi("rec2", 2.4, 0.8) ] },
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
    await call("scene_save", { path: "projects/maths/curriculum-v3/p01/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/p01.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p01v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
