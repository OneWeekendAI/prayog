// p03 v3: equivalent fractions and comparing, primary. Only MCP tool calls.
//   node projects/maths/curriculum-v3/p03/build.mjs [--sheet-only] [--no-video]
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
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Equivalent fractions and comparing", length: "45 seconds", audience: "primary school" } });
  for (const u of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri: u });
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "primary", title: "Equivalent fractions and comparing" });

  await call("lesson_storyboard", {
    title: "Equivalent fractions", audience: "primary", recap: false, show_titles: true,
    beats: [{ id: "b0", title: "Equivalent fractions", caption: "Different-looking fractions can be the same amount.", steps: [] }],
  });

  // CAS
  const eq = async (a, b) => {
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); casCount++;
    assert.ok(/^equivalent/i.test(r), `${a} ~ ${b}: ${r}`);
    log(`cas equivalent ${a} ~ ${b}: ${r}`);
  };
  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr })); casCount++;
    assert.equal(v, want, `${expr} = ${v}`);
    log(`cas: ${expr} = ${v}`);
  };
  await eq("1/2", "2/4"); await eq("2/4", "3/6"); await eq("1/2", "3/6");
  await eq("1/2*2/2", "2/4"); await eq("2/3*2/2", "4/6");
  await eq("2/3", "8/12"); await eq("3/4", "9/12");
  await ev("12*2/3", 8); await ev("12*3/4", 9); await ev("9-8", 1);
  await eq("3/4-2/3", "1/12");

  // part 1: three bars, same amount
  const X0 = 50, W = 960, H = 92, MID = X0 + W / 2;
  const bar = async (pfx, n, k, y, color) => {
    const ids = [], cw = W / n;
    for (let i = 0; i < n; i++) {
      const id = `${pfx}${i}`; ids.push(id);
      await call("shape_rect", { id, at: [X0 + (i + 0.5) * cw, y], width: cw, height: H, style: { color: "primary", width: 4, fill: color, fill_opacity: i < k ? 0.8 : 0 } });
    }
    await call("group_create", { id: pfx + "s", ids: ids.slice(0, k) });
    await call("group_create", { id: pfx + "e", ids: ids.slice(k) });
    await call("group_create", { id: pfx, ids: [pfx + "s", pfx + "e"] });
  };
  const lab = (id, tex, y, color = "primary", size = 42, x = 1140) => call("text_math", { id, tex, at: [x, y], size, color });
  await bar("a", 2, 1, 175, "a"); await lab("la", "\\frac{1}{2}", 175);
  await bar("b", 4, 2, 290, "accent"); await lab("lb", "\\frac{2}{4}", 290);
  await bar("c", 6, 3, 405, "d"); await lab("lc", "\\frac{3}{6}", 405);
  await call("shape_segment", { id: "mid", from: [MID, 120], to: [MID, 460], style: { color: "warn", width: 5, dash: "dashed" } });
  await call("text_math", { id: "chain", tex: "\\frac{1}{2} = \\frac{2}{4} = \\frac{3}{6}", at: [640, 590], size: 60, color: "accent" });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const pu = (target, at = 0, factor = 1.12) => ({ tool: "anim_pulse", args: { target, factor }, at });
  const hl = (target, at = 0, duration = 1.2, color) => ({ tool: "anim_highlight", args: { target, duration, ...(color ? { color } : {}) }, at });

  await call("lesson_storyboard", {
    title: "Equivalent fractions", append: true, audience: "primary", recap: false, show_titles: true,
    beats: [
      { id: "b1", title: false, caption: "A bar cut into $2$ equal parts. One part is coloured: $\\frac{1}{2}$.", steps: [fi("a", 0, 0.4), fi("la", 0.8), pu("as", 1.8)] },
      { id: "b2", title: false, caption: "Cut the same bar into $4$ parts. Colour $2$: $\\frac{2}{4}$.", steps: [fi("b", 0.3), fi("lb", 1.0), pu("bs", 1.8)] },
      { id: "b3", title: false, caption: "Cut it into $6$ parts, colour $3$: $\\frac{3}{6}$.", steps: [fi("c", 0.3), fi("lc", 1.0), pu("cs", 1.8)] },
      { id: "b4", title: false, caption: "Look: every bar is coloured up to the same line!", steps: [fi("mid", 0.2, 0.6), hl("as", 0.9, 1.0), hl("bs", 1.2, 1.0), hl("cs", 1.5, 1.0)] },
      { id: "b5", title: false, caption: "$\\frac{1}{2} = \\frac{2}{4} = \\frac{3}{6}$. Different names, same amount.", steps: [wr("chain", 0.3, 1.6)] },
    ],
  });

    // part 2: compare on 12-square grids
  const CELL = 110;
  await call("grid_of_squares", { id: "g1", rows: 3, cols: 4, cell: CELL, at: [330, 235], style: { color: "primary", width: 3 }, highlight: { row: 0, col: 0, rows: 2, cols: 4 }, highlight_color: "a" });
  await call("grid_of_squares", { id: "g2", rows: 3, cols: 4, cell: CELL, at: [950, 235], style: { color: "primary", width: 3 }, highlight: { row: 0, col: 0, rows: 3, cols: 3 }, highlight_color: "accent" });
  await lab("l23", "\\frac{2}{3}", 585, "a", 76, 330);
  await lab("l34", "\\frac{3}{4}", 585, "accent", 76, 950);
  await lab("e1", "\\frac{2}{3} = \\frac{8}{12}", 585, "a", 68, 330);
  await lab("e2", "\\frac{3}{4} = \\frac{9}{12}", 585, "accent", 68, 950);
  await call("balance_scale", { id: "sc", left: [8], right: [9], at: [640, 250] });
  await lab("w8", "\\frac{8}{12}", 150, "a", 80, 300);
  await lab("w9", "\\frac{9}{12}", 150, "accent", 80, 980);
  await call("text_math", { id: "cmp", tex: "\\frac{2}{3} < \\frac{3}{4}", at: [640, 135], size: 70, color: "accent" });

  await call("lesson_storyboard", {
    title: "Which is bigger?", append: true, audience: "primary", recap: false, show_titles: true,
    beats: [
      { id: "p1", title: "Which is bigger?", caption: "Which is bigger: $\\frac{2}{3}$ or $\\frac{3}{4}$? Cut both wholes into $12$ equal squares.", steps: [...["a","b","c","la","lb","lc","chain","mid"].map((t) => fo(t, 0, 0.4)), fi("g1", 0.6), fi("g2", 0.5), fi("l23", 1.2), fi("l34", 1.5)] },
      { id: "p2", title: false, caption: "$\\frac{2}{3}$ is $2$ full rows: $8$ of the $12$ squares.", steps: [fo("l23", 0, 0.3), fi("g1_hl", 0.2, 0.8), pu("g1_hl", 1.1), fi("e1", 1.2)] },
      { id: "p3", title: false, caption: "$\\frac{3}{4}$ is $3$ full columns: $9$ of the $12$ squares.", steps: [fo("l34", 0, 0.3), fi("g2_hl", 0.2, 0.8), pu("g2_hl", 1.1), fi("e2", 1.2)] },
      { id: "p4", title: false, caption: "Put them on a scale: $9$ squares weigh more than $8$.", steps: [...["g1", "g2", "g1_hl", "g2_hl", "e1", "e2"].map((t) => fo(t, 0, 0.5)), fi("sc", 0.8, 0.8), fi("w8", 1.2), fi("w9", 1.6), pu("w9", 2.4, 1.15)] },
      { id: "p5", title: false, caption: "So $\\frac{3}{4}$ is bigger. Equal pieces make fractions easy to compare!", steps: [wr("cmp", 0.3, 1.4), pu("cmp", 2.0, 1.1)] },
    ],
  });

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
  let l2 = await lintLog("after retime");
  // function machine: same amount (added after retime so its timing is not disturbed)
  const T1 = (await call("scene_summary", {})).data.duration;
  await call("text_math", { id: "rule_big", tex: "\\times 2 \\text{ on top and on the bottom}", at: [640, 105], size: 56, color: "accent" });
  await call("function_box", { id: "fm", rule: "\\frac{\\times 2}{\\times 2}", inputs: ["\\frac{2}{3}"], outputs: ["\\frac{4}{6}"], at: [640, 280], hold: 0.8, style: { color: "accent", width: 5 } });
  const s2 = await call("scene_summary", {}); const T2 = s2.data.duration; log(`machine ends ${T2}`);
  await call("timeline_beat", { id: "bm", caption: "Multiply top and bottom by the same number. Watch $\\frac{2}{3}$ go in and $\\frac{4}{6}$ come out!", steps: ["sc", "cmp", "w8", "w9"].map((t) => fo(t, 0, 0.5)).concat([fi("rule_big", 0.3, 0.6), fi("fm_machine", 0, 0.5), fi("fm_in_arrow", 0, 0.5), fi("fm_out_arrow", 0, 0.5)]), start: T1, min_duration: T2 - T1 });

  // final check: the two bars shade the same length
  const BX = 250, BW = 780, BH = 70;
  const mini = async (pfx, n, k, y, color) => {
    const ids = [], cw = BW / n;
    for (let i = 0; i < n; i++) {
      const id = `${pfx}${i}`; ids.push(id);
      await call("shape_rect", { id, at: [BX + (i + 0.5) * cw, y], width: cw, height: BH, style: { color: "primary", width: 4, fill: color, fill_opacity: i < k ? 0.8 : 0 } });
    }
    await call("group_create", { id: pfx, ids });
  };
  await mini("m", 3, 2, 440, "a"); await mini("n", 6, 4, 540, "accent");
  await lab("lm", "\\frac{2}{3}", 485, "a", 44, 130); await lab("ln", "\\frac{4}{6}", 585, "accent", 44, 130);
  await call("shape_segment", { id: "mid2", from: [BX + BW * 2 / 3, 385], to: [BX + BW * 2 / 3, 590], style: { color: "warn", width: 5, dash: "dashed" } });
  await call("timeline_beat", { id: "bc", caption: "Check: $\\frac{2}{3}$ and $\\frac{4}{6}$ are coloured to the same line. Same amount!", steps: [...["m", "n", "lm", "ln"].map((t, i) => fi(t, 0.2 + i * 0.4, 0.5)), fi("mid2", 1.8, 0.5), hl("m", 2.4, 1.0), hl("n", 2.8, 1.0)], start: "after:bm" });
  log(`after beats: ${(await call("scene_summary", {})).data.duration}`);

  l2 = await lintLog("after machine");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, issues: l2.data?.issues ?? [], cas: casCount, duration: sum.data?.duration }));

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/p03/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/p03.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p03v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
