// s07: Conditional probability and Bayes (tree diagram, disease test), only lemma-mcp tool calls.
//   node projects/curriculum/s07/build.mjs [--sheet-only]
import { copyFileSync, writeFileSync, existsSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/s07");
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const HEX = { sick: "#ef5350", ok: "#81c784", pos: "#ffd166", a: "#58c4dd", muted: "#c9ced6" };

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });

  // ---------------- CAS checks
  const cas = (args) => call("cas", args);
  const isTrue = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const ev = async (expr, vars = {}) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b) => Math.abs(a - b) < 1e-9;
  assert.ok(near(await ev("0.01*0.9"), 0.009));
  assert.ok(near(await ev("0.01*0.1"), 0.001));
  assert.ok(near(await ev("0.99*0.1"), 0.099));
  assert.ok(near(await ev("0.99*0.9"), 0.891));
  assert.ok(near(await ev("0.009+0.099"), 0.108));
  assert.ok(near(await ev("0.009/(0.009+0.099)"), 1 / 12));
  assert.ok(near(await ev("0.009/0.108*100"), 100 / 12));            // 8.33 %
  // natural frequencies: 1000 people -> 10 sick, 990 healthy; 9 and 99 positives
  assert.equal(await ev("1000*0.01"), 10);
  assert.equal(await ev("10*0.9"), 9);
  assert.equal(await ev("990*0.1"), 99);
  assert.ok(near(await ev("9/(9+99)"), 1 / 12));
  // the two branches of the tree each sum to 1
  assert.ok(near(await ev("0.9+0.1"), 1)); assert.ok(near(await ev("0.01+0.99"), 1));
  // Bayes with symbols: P(S)P(+|S) / (P(S)P(+|S)+P(H)P(+|H)) equals the product form
  assert.ok(isTrue(await cas({ op: "equivalent", expr: "(s*t)/(s*t+(1-s)*f)", other: "1/(1+(1-s)*f/(s*t))" })));
  assert.ok(near(await ev("(s*t)/(s*t+(1-s)*f)", { s: 0.01, t: 0.9, f: 0.1 }), 1 / 12));
  const r12 = String(await cas({ op: "simplify", expr: "0.009/0.108" }));
  log(`CAS ok: P(S and +)=0.009, P(+)=0.108, P(S|+)=1/12=8.33%; simplify -> ${r12}`);

  // ---------------- scene
  await call("scene_new", {});
  await call("scene_settings", { title: "Conditional probability and Bayes" });
  const tm = (id, tex, at, size = 40, color) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}) });
  const seg = (id, a, b, color = HEX.muted) => call("shape_segment", { id, from: a, to: b, style: { color, width: 3 } });

  // intro
  await tm("q", `P(\\text{sick} \\mid \\text{positive}) = \\,?`, [640, 150], 62, HEX.pos);
  await tm("f1", `\\color{${HEX.sick}}{1\\%} \\text{ of people are sick}`, [640, 300], 44);
  await tm("f2", `\\text{The test finds } \\color{${HEX.ok}}{90\\%} \\text{ of the sick}`, [640, 395], 44);
  await tm("f3", `\\text{and wrongly flags } \\color{${HEX.pos}}{10\\%} \\text{ of the healthy}`, [640, 490], 44);

  // tree
  const R = [130, 340], S = [440, 195], H = [440, 485];
  const L = { sp: [790, 120], sn: [790, 270], hp: [790, 410], hn: [790, 560] };
  await call("shape_point", { id: "root", at: R, radius: 8, style: { color: HEX.muted } }).catch(async () => call("shape_circle", { id: "root", center: R, radius: 8, style: { color: HEX.muted, fill: HEX.muted, fill_opacity: 1 } }));
  await tm("nS", `\\color{${HEX.sick}}{\\text{Sick}}`, S, 40);
  await tm("nH", `\\color{${HEX.ok}}{\\text{Healthy}}`, H, 40);
  await tm("nSp", `\\text{pos}`, L.sp, 38);
  await tm("nSn", `\\text{neg}`, L.sn, 38);
  await tm("nHp", `\\text{pos}`, L.hp, 38);
  await tm("nHn", `\\text{neg}`, L.hn, 38);
  await seg("eS", [R[0] + 12, R[1] - 8], [S[0] - 50, S[1] + 14]);
  await seg("eH", [R[0] + 12, R[1] + 8], [H[0] - 80, H[1] - 14]);
  await seg("eSp", [S[0] + 50, S[1] - 14], [L.sp[0] - 50, L.sp[1] + 14]);
  await seg("eSn", [S[0] + 50, S[1] + 14], [L.sn[0] - 50, L.sn[1] - 14]);
  await seg("eHp", [H[0] + 80, H[1] - 14], [L.hp[0] - 50, L.hp[1] + 14]);
  await seg("eHn", [H[0] + 80, H[1] + 14], [L.hn[0] - 50, L.hn[1] - 14]);
  await tm("pS", `0.01`, [235, 235], 34, HEX.sick);
  await tm("pH", `0.99`, [235, 450], 34, HEX.ok);
  await tm("pSp", `0.9`, [625, 130], 34, HEX.muted);
  await tm("pSn", `0.1`, [600, 272], 34, HEX.muted);
  await tm("pHp", `0.1`, [625, 400], 34, HEX.muted);
  await tm("pHn", `0.9`, [600, 568], 34, HEX.muted);
  // joint probabilities (multiply along the path)
  await tm("jSp", `0.01\\times 0.9 = \\color{${HEX.sick}}{0.009}`, [1060, 120], 36);
  await tm("jSn", `0.01\\times 0.1 = 0.001`, [1060, 270], 36, HEX.muted);
  await tm("jHp", `0.99\\times 0.1 = \\color{${HEX.pos}}{0.099}`, [1060, 410], 36);
  await tm("jHn", `0.99\\times 0.9 = 0.891`, [1060, 560], 36, HEX.muted);

  // Bayes
  await tm("b1", `P(\\text{sick}\\mid +) = \\frac{\\color{${HEX.sick}}{0.009}}{\\color{${HEX.sick}}{0.009} + \\color{${HEX.pos}}{0.099}}`, [640, 200], 58);
  await tm("b2", `= \\frac{0.009}{0.108} = \\frac{1}{12} \\approx \\color{${HEX.pos}}{8.3\\%}`, [640, 360], 58);
  await tm("b3", `P(A\\mid B) = \\frac{P(A \\text{ and } B)}{P(B)}`, [640, 520], 48, HEX.a);

  // ---------------- beats
  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 0.6) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "A test for a disease comes back positive. How likely is it that you are really sick?", [
    wr("q", 0.2, 1.6), fi("f1", 2.0), fi("f2", 3.0), fi("f3", 4.0),
  ], { min_duration: 6 });
  await beat("B2", "Draw a tree. First branch: sick with probability $\\frac{1}{100}$, healthy with $\\frac{99}{100}$.", [
    fo("q", 0), fo("f1", 0), fo("f2", 0), fo("f3", 0),
    fi("root", 0.6), dr("eS", 0.8), dr("eH", 0.8), fi("nS", 1.2), fi("nH", 1.2), fi("pS", 1.4), fi("pH", 1.4),
  ], { min_duration: 5.5 });
  await beat("B3", "Second branch: the test is positive or negative. The sick test positive 90% of the time, the healthy 10%.", [
    dr("eSp", 0.2), dr("eSn", 0.2), dr("eHp", 0.8), dr("eHn", 0.8),
    fi("nSp", 0.6), fi("nSn", 0.6), fi("nHp", 1.2), fi("nHn", 1.2),
    fi("pSp", 0.8), fi("pSn", 0.8), fi("pHp", 1.4), fi("pHn", 1.4),
  ], { min_duration: 6.5 });
  await beat("B4", "Multiply along each path. Two paths end in a positive test: 0.009 (sick) and 0.099 (healthy).", [
    fi("jSp", 0.2, 0.7), fi("jSn", 0.8, 0.7), fi("jHp", 1.4, 0.7), fi("jHn", 2.0, 0.7),
    { tool: "anim_pulse", args: { target: "jSp" }, at: 3.0 }, { tool: "anim_pulse", args: { target: "jHp" }, at: 3.4 },
  ], { min_duration: 6.5 });
  await beat("B5", "Given a positive test, the chance of being sick is the sick-positive share of all positives.", [
    fo("root", 0), ...["eS", "eH", "eSp", "eSn", "eHp", "eHn", "nS", "nH", "nSp", "nSn", "nHp", "nHn", "pS", "pH", "pSp", "pSn", "pHp", "pHn", "jSn", "jHn", "jSp", "jHp"].map((i) => fo(i, 0)),
    wr("b1", 0.8, 2.2),
  ], { min_duration: 6.5 });
  await beat("B6", "$\\frac{0.009}{0.108} = \\frac{1}{12}$, about 8%. Most positives are false alarms.", [
    wr("b2", 0.2, 2.2), { tool: "anim_pulse", args: { target: "b2" }, at: 2.8 },
  ], { min_duration: 6 });
  await beat("B7", "This is conditional probability: $P(A \\mid B) = \\frac{P(A \\cap B)}{P(B)}$. That is Bayes' idea.", [
    wr("b3", 0.2, 2),
  ], { min_duration: 6 });

  // ---------------- quality loop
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
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s clean=${l2.data?.clean}`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval_s07" });
    const copy = join(root, "web/src/scenes/eval_s07.json");
    if (existsSync(copy)) { copyFileSync(copy, join(here, "scene.json")); unlinkSync(copy); }
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s07.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/s07-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
