// m02 (v2): Ratio and percentages: bar model, 30% of 80. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m02/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m02");
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v2"), { recursive: true });
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const out = { cas: 0 };
const HEX = { whole: "#58c4dd", part: "#ffd166", good: "#81c784", muted: "#c9ced6" };
const N = 10, SEG = 112, X0 = 640 - (N * SEG) / 2, Y0 = 250, H = 120;

try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Ratio and percentages: 30% of 80", audience: "middle school" } });
  log("prompt chars", JSON.stringify(pr).length);
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "recipes", "lesson", "output"] });

  // ---------- CAS
  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  const eqv = async (a, b) => {
    out.cas++;
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b }));
    assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`);
  };
  await eqv("30/100", "3/10");
  assert.equal(await ev("80/10"), 8);
  assert.equal(await ev("3*8"), 24);
  assert.equal(await ev("30/100*80"), 24);
  assert.equal(await ev("24/80*100"), 30);
  await eqv("30/100*80", "3*(80/10)");
  await eqv("24/80", "3/10");
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "x=30/100*80", var: "x" }));
  assert.ok(/24/.test(sol), sol);
  out.cas++;
  const sol2 = JSON.stringify(await call("cas", { op: "solve", expr: "24=p/100*80", var: "p" }));
  assert.ok(/30/.test(sol2), sol2);
  log(`cas checks: ${out.cas}`);

  // ---------- scene (audience first)
  await call("scene_new", { title: "Ratio and percentages: 30% of 80", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  await call("text_math", { id: "pc", tex: `\\color{${HEX.part}}{30\\%} = \\frac{30}{100} = \\frac{3}{10}`, at: [640, 300], size: 96 });
  for (let i = 0; i < N; i++) {
    await call("shape_rect", { id: `s${i}`, at: [X0 + i * SEG, Y0], width: SEG, height: H, anchor: "vertex:0", style: { color: HEX.whole, width: 3 } });
    await call("text_math", { id: `n${i}`, tex: "8", at: [X0 + i * SEG + SEG / 2, Y0 + H / 2 + 14], size: 52, color: HEX.muted });
  }
  for (let i = 0; i < 3; i++) {
    await call("shape_rect", { id: `f${i}`, at: [X0 + i * SEG, Y0], width: SEG, height: H, anchor: "vertex:0", style: { color: HEX.part, width: 3, fill: HEX.part, fill_opacity: 0.45 } });
  }
  await call("shape_brace", { id: "bTop", from: [X0, Y0 - 14], to: [X0 + N * SEG, Y0 - 14], side: "left", depth: 18, style: { color: HEX.whole, width: 3 } });
  await call("text_math", { id: "whole", tex: `\\color{${HEX.whole}}{\\text{whole} = 80}`, at: [640, 175], size: 56 });
  await call("text_math", { id: "div", tex: `80 \\div 10 = \\color{${HEX.muted}}{8}`, at: [640, 110], size: 56 });
  // percent scale under the bar, same width as the bar
  await call("layout_number_line", { id: "PL", range: [0, 100, 10], at: [640, 510], length: N * SEG, tick_label_size: 30 });
  await call("text_math", { id: "pl_lab", tex: `\\color{${HEX.part}}{\\text{percent}}`, at: [640, 585], size: 36 });
  await call("shape_point", { id: "p30pt", at: [30, 0], space: "PL", radius: 14, style: { color: HEX.part } });
  await call("shape_brace", { id: "bLow", from: [X0, Y0 + H + 14], to: [X0 + 3 * SEG, Y0 + H + 14], side: "right", depth: 18, style: { color: HEX.part, width: 3 } });
  await call("text_math", { id: "p30", tex: `\\color{${HEX.part}}{3 \\text{ parts} = 30\\%}`, at: [X0 + 150, Y0 + H + 80], size: 44 });
  await call("text_math", { id: "calc", tex: `\\color{${HEX.part}}{3} \\times 8 = \\id{ans}{24}`, at: [900, Y0 + H + 80], size: 56 });
  await call("text_math", { id: "fin", tex: `\\color{${HEX.part}}{30\\%} \\text{ of } 80 = \\color{${HEX.good}}{24}`, at: [640, 530], size: 80 });
  await call("text_math", { id: "chk", tex: `\\frac{24}{80} = \\frac{3}{10} = \\color{${HEX.part}}{30\\%}`, at: [640, 530], size: 80 });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0) => ({ tool: "anim_fade_out", args: { target, duration: 0.5 }, at });
  const dr = (target, at, duration = 0.5) => ({ tool: "anim_draw", args: { target, duration }, at });
  const wr = (target, at, duration = 1.4) => ({ tool: "anim_write", args: { target, duration }, at });
  const segs = [...Array(N).keys()];

  const sb = await call("lesson_storyboard", {
    title: "Percent of a number: $30\\%$ of $80$",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "What percent means", caption: "Percent means out of $100$. So $30\\%$ means $30$ out of every $100$, or $3$ out of every $10$.",
        steps: [wr("pc", 0.2, 2)] },
      { title: "Bar model for the whole", caption: "Draw a bar for the whole, $80$, and cut it into $10$ equal parts.",
        steps: [fo("pc", 0), ...segs.map((i) => dr(`s${i}`, 0.5 + i * 0.12, 0.4)), dr("bTop", 1.8, 0.6), fi("whole", 2.2)] },
      { title: "Size of one part", caption: "Each part is $80 \\div 10 = 8$.",
        steps: [fi("div", 0, 0.6), ...segs.map((i) => fi(`n${i}`, 0.5 + i * 0.1, 0.4)), fi("PL", 1.2), fi("pl_lab", 1.6)] },
      { title: "Shade 30%", caption: "$30\\%$ is $3$ of the $10$ parts, so shade $3$ parts.",
        steps: [fo("div", 0), fo("whole", 0), fo("bTop", 0), ...[0, 1, 2].map((i) => fi(`f${i}`, 0.3 + i * 0.4, 0.5)),
          fi("p30pt", 1.5), dr("bLow", 1.6, 0.6), fi("p30", 2.0)] },
      { title: "Multiply", caption: "$3$ parts of $8$ make $24$. So $30\\%$ of $80$ is $24$.",
        steps: [wr("calc", 0, 1.2), fo("p30", 2.6), fo("bLow", 2.6), fo("calc", 2.6), fo("PL", 2.6), fo("pl_lab", 2.6), fo("p30pt", 2.6), wr("fin", 3.0, 1.4)] },
      { title: "Check it", caption: "Check: $24$ out of $80$ is $3$ out of $10$, the same ratio as $30\\%$.",
        steps: [fo("fin", 0), wr("chk", 0.6, 1.6)] },
    ],
  });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 300)}`);
  await call("anim_highlight", { id: "hl_ans", target: "calc", parts: ["ans"], color: HEX.good, duration: 1, start: "after:calc" });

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
  const rt = await call("lesson_retime", { chars_per_sec: 12 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const fx2 = await call("lesson_autofix", {});
  log(`autofix2: ${fx2.summary ?? ""}`);
  const l2 = await lintLog("after autofix2");
  out.clean = !!l2.data?.clean;
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/m02/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m02.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    out.exported = true;
  }
  writeFileSync(join(here, "out.json"), JSON.stringify(out));
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m02v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
