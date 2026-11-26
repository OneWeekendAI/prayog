// u04: Proof by induction (dominoes, sum of first n odd numbers = n^2), built only through lemma-mcp tool calls.
// node projects/curriculum/u04/build.mjs [--sheet-only | --no-video]
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/curriculum/u04");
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
const HEX = { dom: "#58c4dd", fall: "#83e377", hi: "#ffd166", warn: "#ff8a65", muted: "#c9ced6", good: "#83e377" };

try {
  // ============================================================ 0. orient
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Proof by induction: dominoes, sum of first n odd numbers = n^2", length: "45s", audience: "first-year university" } });
  log(`make_lesson prompt: ${JSON.stringify(pr).length} chars`);
  const cat = await c.request("resources/read", { uri: "lemma://catalog" });
  const sg = await c.request("resources/read", { uri: "lemma://style-guide" });
  log(`catalog ${cat.contents[0].text.length} chars, style guide ${sg.contents[0].text.length} chars`);
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ============================================================ 1. CAS checks
  const cas = (a) => call("cas", a);
  const yes = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  assert.ok(yes(await cas({ op: "equivalent", expr: "k^2+(2*k+1)", other: "(k+1)^2" })), "k^2+2k+1 = (k+1)^2");
  assert.ok(yes(await cas({ op: "equivalent", expr: "(k+1)^2-k^2", other: "2*k+1" })), "(k+1)^2-k^2 = 2k+1");
  assert.equal(await ev("1"), await ev("1^2"), "base case");
  const odd = (n) => Array.from({ length: n }, (_, i) => 2 * i + 1).join("+");
  for (const n of [1, 2, 3, 4, 5, 6, 10]) assert.equal(await ev(odd(n)), n * n, `sum of first ${n} odds`);
  assert.equal(await ev("2*n-1", { n: 4 }), 7);
  assert.ok(yes(await cas({ op: "equivalent", expr: "2*(k+1)-1", other: "2*k+1" })), "(k+1)th odd = 2k+1");
  log("CAS: k^2+(2k+1)=(k+1)^2, (k+1)^2-k^2=2k+1, 2(k+1)-1=2k+1, base 1=1^2, sums of first n odds = n^2 for n=1..6,10");

  // ============================================================ 2. title + question
  await call("lesson_storyboard", {
    title: "Proof by induction",
    recap: false,
    beats: [{
      title: "The claim",
      caption: "Claim: the sum of the first n odd numbers is n squared. How do we prove it for every n?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `1 + 3 + 5 + \\cdots + (2n-1) = n^2`, at: [640, 330], size: 64 } },
        { tool: "anim_write", args: { target: "q", duration: 1.6 }, at: 0.3 },
      ],
    }],
  });

  // ============================================================ 3. objects
  const XS = [190, 340, 490, 640, 790, 940], BASE = 440, W = 40, H = 120;
  for (let i = 0; i < XS.length; i++) {
    await call("shape_rect", { id: `d${i}`, at: [XS[i], BASE], anchor: "bottom", width: W, height: H, style: { color: HEX.dom, fill: HEX.dom, fill_opacity: 0.85, width: 3 } });
    await call("text_math", { id: `n${i}`, tex: `${i + 1}`, at: [XS[i], BASE + 45], size: 36, color: HEX.muted });
  }
  await call("text_math", { id: "dots", tex: `\\cdots`, at: [1090, BASE - 40], size: 56, color: HEX.muted });
  await call("text_math", { id: "hd", tex: `\\text{Domino } k \\text{ falls} \\;\\Leftrightarrow\\; P(k) \\text{ is true}`, at: [640, 110], size: 44 });
  await call("text_math", { id: "r1", tex: `\\color{${HEX.hi}}{\\text{1. Base case: domino 1 falls}}`, at: [640, 560], size: 42 });
  await call("text_math", { id: "r2", tex: `\\color{${HEX.warn}}{\\text{2. Step: if domino } k \\text{ falls, so does domino } k+1}`, at: [640, 630], size: 42 });
  await call("text_math", { id: "concl", tex: `\\color{${HEX.good}}{\\text{Both hold} \\;\\Rightarrow\\; \\text{every domino falls}}`, at: [640, 110], size: 46 });

  await call("text_math", { id: "pb", tex: `\\color{${HEX.hi}}{\\text{Base } (n=1):}\\quad 1 = 1^2`, at: [640, 140], size: 48 });
  await call("text_math", { id: "ih", tex: `\\text{Assume } 1 + 3 + \\cdots + (2k-1) = k^2`, at: [640, 270], size: 48 });
  await call("text_math", { id: "st", tex: `1 + 3 + \\cdots + (2k-1) + \\id{nx}{(2k+1)} = k^2 + \\id{nx2}{(2k+1)}`, at: [640, 400], size: 48 });
  await call("text_math", { id: "st2", tex: `= (k+1)^2`, at: [640, 520], size: 54 });
  await call("text_math", { id: "why", tex: `\\color{${HEX.good}}{\\text{so } P(k) \\Rightarrow P(k+1)}`, at: [640, 620], size: 44 });
  await call("text_math", { id: "recap", tex: `1 + 3 + 5 + \\cdots + (2n-1) = n^2`, at: [640, 270], size: 60 });
  await call("text_math", { id: "recap2", tex: `\\text{true for every } n \\ge 1 \\text{: base case + inductive step}`, at: [640, 420], size: 44, color: HEX.good });

  // ============================================================ 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const fall = (i, at) => ({ tool: "anim_rotate", args: { target: `d${i}`, angle: -78, about: [XS[i] + W / 2, BASE], duration: 0.5 }, at });
  const rec = (i, at) => ({ tool: "anim_recolor", args: { target: `d${i}`, to: HEX.fall, duration: 0.4 }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const doms = XS.map((_, i) => i);

  await beat("B2", "Think of an infinite row of dominoes, one for each n. Domino n falls when P(n) is proved.", [
    fo("q", 0),
    ...doms.flatMap((i) => [fi(`d${i}`, 0.5 + i * 0.2, 0.4), fi(`n${i}`, 0.5 + i * 0.2, 0.4)]),
    fi("dots", 1.8), wr("hd", 2.0, 1.6),
  ], { min_duration: 5.5 });
  await beat("B3", "First, push domino 1: the base case.", [
    wr("r1", 0.2, 1.4), fall(0, 1.8), rec(0, 1.8),
  ], { min_duration: 4.5 });
  await beat("B4", "Second, each falling domino knocks over the next. Together, they all fall.", [
    wr("r2", 0.2, 2.0),
    ...doms.slice(1).flatMap((i) => [fall(i, 2.6 + (i - 1) * 0.45), rec(i, 2.6 + (i - 1) * 0.45)]),
    fo("hd", 2.4), wr("concl", 5.2, 1.6),
  ], { min_duration: 9 });
  await beat("B5", "Now apply it. Base case: n = 1, and 1 equals 1 squared.", [
    ...doms.flatMap((i) => [fo(`d${i}`, 0), fo(`n${i}`, 0)]), fo("dots", 0), fo("r1", 0), fo("r2", 0), fo("concl", 0),
    wr("pb", 0.6, 1.4),
  ], { min_duration: 5 });
  await beat("B6", "Inductive step: assume the sum of the first k odd numbers is k squared, then add the next odd number 2k + 1.", [
    wr("ih", 0.2, 2.0), wr("st", 3.0, 2.4),
    { tool: "anim_highlight", args: { target: "st", parts: ["nx", "nx2"], color: HEX.warn, duration: 1.2 }, at: 5.6 },
  ], { min_duration: 8.5 });
  await beat("B7", "Since k squared plus 2k plus 1 is (k + 1) squared, P(k) implies P(k + 1).", [
    wr("st2", 0.2, 1.4), wr("why", 2.0, 1.4),
  ], { min_duration: 5 });
  const everything = ["pb", "ih", "st", "st2", "why"];
  await beat("B8", "By induction the formula holds for every n.", [
    ...everything.map((n) => fo(n, 0)),
    wr("recap", 0.6, 2.0), wr("recap2", 3.0, 1.8),
  ], { min_duration: 6 });

  // ============================================================ 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx2 = await call("lesson_autofix", {});
  log(`autofix: ${fx2.summary ?? ""} ${JSON.stringify(fx2.data ?? {}).slice(0, 600)}`);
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
    await call("scene_save", { name: "u04" });
    copyFileSync(join(root, "web/src/scenes/u04.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/u04.json"));
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/u04.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s in ${vid.elapsed_s}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/u04-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
