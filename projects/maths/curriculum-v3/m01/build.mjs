// m01 (v3): Negative numbers: adding and subtracting. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v3/m01/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/m01");
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v3"), { recursive: true });
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const out = { cas: 0 };

try {
  // orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Negative numbers: adding and subtracting", audience: "middle school" } });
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
  assert.equal(await ev("2-5"), -3);
  assert.equal(await ev("2+(-5)"), -3);
  assert.equal(await ev("3-(-2)"), 5);
  assert.equal(await ev("3+2"), 5);
  assert.equal(await ev("-4-(-6)"), 2);
  assert.equal(await ev("-4+6"), 2);
  await eqv("2-5", "2+(-5)");
  await eqv("3-(-2)", "3+2");
  await eqv("a-b", "a+(-b)");
  await eqv("a-(-b)", "a+b");
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "x+5=2", var: "x" }));
  assert.ok(/-3/.test(sol), sol);
  out.cas++;
  const ex = JSON.stringify(await call("cas", { op: "expand", expr: "a-(b-c)" }));
  log("expand a-(b-c):", ex);
  log(`cas checks: ${out.cas}`);

  // ---------- scene
  await call("scene_new", { title: "Negative numbers: adding and subtracting", audience: "middle" });
  await call("scene_settings", { audience: "middle" });
  const POS = "#58c4dd", NEG = "#ff8a65", GOOD = "#81c784";

  const NL = "nl", NLY = 330;
  await call("layout_number_line", { id: NL, range: [-6, 6, 1], at: [640, NLY], length: 1200, tick_label_size: 60 });
  const pt = (id, v, color) => call("shape_point", { id, at: [v, 0], space: NL, radius: 28, style: { color } });
  await pt("p2", 2, POS);
  await pt("pm3", -3, NEG);
  await pt("pm4", -4, NEG);
  await pt("p2b", 2, POS);
  await call("number_line_jump", { id: "j1", line: NL, from: 2, to: -3, label: "$-5$", style: { color: NEG, width: 6 }, height: 190, label_size: 80 });
  await call("number_line_jump", { id: "j2", line: NL, from: 2, to: -3, label: "$+(-5)$", side: "below", style: { color: POS, width: 6 }, height: 120, label_size: 80 });
  await call("number_line_jump", { id: "j4", line: NL, from: -4, to: 2, label: "$+6$", style: { color: GOOD, width: 6 }, height: 190, label_size: 80 });
  const EY = 610;
  const eq = (id, tex, size = 120, y = EY) => call("text_math", { id, tex, at: [640, y], size });
  await eq("e1", `2 - 5 = -3`);
  await eq("e2", `2 \\id{s}{- 5} = 2 \\id{p}{+ (-5)} = -3`, 100);
  await eq("e3", `3 \\id{s}{- (-2)} = 3 \\id{p}{+ 2} = 5`, 110);
  await eq("e4", `-4 \\id{s}{- (-6)} = -4 \\id{p}{+ 6} = 2`, 100);
  await eq("e5", `-4 + 6 = 2`, 130, 610);
  await call("text_math", { id: "r1", tex: `a - b = a + (-b)`, at: [640, 190], size: 130 });
  await call("text_math", { id: "r2", tex: `a - (-b) = a + b`, at: [640, 350], size: 130 });
  await call("text_math", { id: "r3", tex: `\\color{#ff8a65}{\\text{subtract}} \\to \\text{hop left} \\qquad \\color{#81c784}{\\text{subtract a negative}} \\to \\text{hop right}`, at: [640, 510], size: 46 });

  // counters
  const counter = async (id, x, y, pos, R) => {
    await call("shape_circle", { id, center: [x, y], radius: R, style: { color: pos ? POS : NEG, fill: pos ? POS : NEG, fill_opacity: 0.35, width: 5 } });
    await call("text_math", { id: id + "s", tex: pos ? "+" : "-", at: [x, y], size: 96 });
  };
  const CY1 = 200, CY2 = 410, R5 = 100, R8 = 72;
  // 3 - (-2): row of 5 slots
  const s5 = (i) => 640 + (i - 2) * 230;
  for (let i = 0; i < 3; i++) await counter("a" + i, s5(i), CY1, true, R5);
  for (let i = 3; i < 5; i++) { await counter("a" + i, s5(i), CY1, true, R5); await counter("an" + i, s5(i), CY2, false, R5); }
  // -4 - (-6): 8 slots
  const s8 = (i) => 640 + (i - 3.5) * 150;
  for (let i = 0; i < 4; i++) await counter("b" + i, s8(i), CY1, false, R8);
  for (let i = 4; i < 6; i++) { await counter("b" + i, s8(i), CY1, true, R8); await counter("bn" + i, s8(i), CY2, false, R8); }
  await call("text_math", { id: "zp", tex: `\\text{zero pair: } (+1) + (-1) = 0`, at: [640, 560], size: 64 });
  await call("text_math", { id: "zp2", tex: `\\text{zero pair: } (+1) + (-1) = 0`, at: [640, 560], size: 64 });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at, duration = 1.4) => ({ tool: "anim_draw", args: { target, duration }, at });
  const wr = (target, at, duration = 0.9) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const pl = (target, at, duration = 0.7) => ({ tool: "anim_pulse", args: { target, duration }, at });
  const hl = (target, parts, at, color) => ({ tool: "anim_highlight", args: { target, parts, color, duration: 1.0 }, at });
  const mv = (target, to, at, duration = 1.0) => ({ tool: "anim_move", args: { target, to, duration }, at });
  const both = (ids, f) => ids.flatMap((i) => f(i));
  const cf = (id, at) => [fi(id, at), fi(id + "s", at)];
  const co = (id, at) => [fo(id, at), fo(id + "s", at)];

  const a = [0, 1, 2], pa = [3, 4], pb = [4, 5];
  const sb = await call("lesson_storyboard", {
    title: "Negative numbers: adding and subtracting",
    audience: "middle",
    append: true, title_card: false, recap: false,
    beats: [
      { title: "Subtracting moves left", caption: "Start at $2$ and subtract $5$: hop five steps left, past zero, to $-3$.",
        steps: [fi(NL, 0, 0.4), fi("p2", 0, 0.4), wr("e1", 0.2, 0.8), dr("j1", 0.8, 1.6), fi("j1_label", 1.4), fi("pm3", 2.5)] },
      { title: "Subtract = add the opposite", caption: "Subtracting $5$ lands in the same place as adding $-5$.",
        steps: [fo("j1", 0), fo("j1_label", 0), fo("e1", 0), dr("j2", 0.3, 1.6), fi("j2_label", 0.9), wr("e2", 0.3), hl("e2", ["s"], 2.4, NEG), hl("e2", ["p"], 3.5, POS)] },
      { title: "Zero pairs", caption: "Counters: a $+$ and a $-$ cancel to $0$. Start with $3$, take away $-2$.",
        steps: [fo("j2", 0), fo("j2_label", 0), fo("e2", 0), fo(NL, 0), fo("p2", 0), fo("pm3", 0),
          ...a.flatMap((i) => cf("a" + i, 0.1 + i * 0.25)),
          ...pa.flatMap((i, k) => [...cf("a" + i, 1.8 + k * 0.3), ...cf("an" + i, 1.8 + k * 0.3)]),
          fi("zp", 2.8)] },
      { title: "Take away the negatives", caption: "Remove the two $-$ counters. What is left is $5$, so $3-(-2)=3+2$.",
        steps: [fo("zp", 0), ...pa.flatMap((i) => co("an" + i, 0.6)), wr("e3", 1.6), hl("e3", ["s"], 3.4, NEG), hl("e3", ["p"], 4.5, POS)] },
      { title: "Once more with negatives", caption: "$-4-(-6)$: start with four $-$ counters, and add two zero pairs so there are six $-$ to remove.",
        steps: [...a.flatMap((i) => co("a" + i, 0)), ...pa.flatMap((i) => co("a" + i, 0)), fo("e3", 0),
          ...[0, 1, 2, 3].flatMap((i) => cf("b" + i, 0.1 + i * 0.25)),
          ...pb.flatMap((i, k) => [...cf("b" + i, 1.6 + k * 0.3), ...cf("bn" + i, 1.6 + k * 0.3)]),
          fi("zp2", 2.6)] },
      { title: "Remove six negatives", caption: "Take away all six $-$ counters. Two $+$ remain: $-4-(-6)=2$.",
        steps: [fo("zp2", 0), ...[0, 1, 2, 3].flatMap((i) => co("b" + i, 0.6)), ...pb.flatMap((i) => co("bn" + i, 0.6)),
          mv("b4", [560, CY1], 1.4), mv("b4s", [560, CY1], 1.4), mv("b5", [720, CY1], 1.4), mv("b5s", [720, CY1], 1.4),
          wr("e4", 2.6), hl("e4", ["s"], 4.2, NEG), hl("e4", ["p"], 5.3, POS)] },
      { title: "Check on the line", caption: "Same answer on the number line: from $-4$, hop $6$ to the right and land on $2$.",
        steps: [fo("b4", 0), fo("b4s", 0), fo("b5", 0), fo("b5s", 0), fo("e4", 0), fi(NL, 0, 0.5), fi("pm4", 0, 0.5), wr("e5", 0.2, 0.8), dr("j4", 0.6, 1.8), fi("j4_label", 1.2), fi("p2b", 2.4)] },
      { title: "The rules", caption: "To subtract, add the opposite. Subtracting a negative adds.",
        steps: [fo("j4", 0), fo("j4_label", 0), fo("e5", 0), fo(NL, 0), fo("pm4", 0), fo("p2b", 0), wr("r1", 0, 0.8), wr("r2", 1.2, 0.8), wr("r3", 2.6, 0.8)] },
    ],
  });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 300)}`);

  // ---------- quality loop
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
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2.data ?? l2, null, 1));
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/m01/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/m01.mp4" });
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
  writeFileSync("/tmp/m01v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
