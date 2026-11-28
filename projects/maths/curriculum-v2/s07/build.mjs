// v2 s07: Conditional probability and Bayes (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s07");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1500) });
  return r;
};
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Conditional probability and Bayes", audience: "secondary school" } });
  writeFileSync(join(here, "_prompt.txt"), JSON.stringify(pr, null, 1));
  for (const [uri, f] of [["prayog://catalog", "_catalog.txt"], ["prayog://style-guide", "_style-guide.txt"]]) {
    const r = await c.request("resources/read", { uri });
    writeFileSync(join(here, f), r.contents.map((x) => x.text).join("\n"));
  }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "linear"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  // ---------------- CAS
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const eqv = async (e, o) => { const r = await cas({ op: "equivalent", expr: e, other: o }); const ok = /true|equivalent/i.test(r) && !/not equiv|false/i.test(r); checks.push({ e, o, ok, r: r.slice(0, 120) }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const num = async (expr, y, vars = {}) => {
    const s = await cas({ op: "evaluate", expr, vars });
    let v; try { const j = JSON.parse(s); v = Number(j.value ?? j.data?.value ?? j.result); } catch { v = NaN; }
    if (Number.isNaN(v)) v = Number(s.match(/-?\d+(\.\d+)?(e-?\d+)?/i)?.[0]);
    checks.push({ expr, v, y });
    if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`);
  };
  await num("1/100*9/10", 0.009);
  await num("99/100*1/10", 0.099);
  await num("1/100*1/10", 0.001);
  await num("99/100*9/10", 0.891);
  await num("0.009+0.099", 0.108);
  await num("0.009+0.001+0.099+0.891", 1);
  await num("0.009/(0.009+0.099)", 1 / 12);
  await num("1/12*100", 100 / 12);
  await num("(1/100*9/10)/(1/100*9/10+99/100*1/10)", 1 / 12);
  await eqv("(p*s)/(p*s+(1-p)*f)", "1/(1+(1-p)*f/(p*s))");
  const ex = await cas({ op: "expand", expr: "(1/100)*(9/10)+(99/100)*(1/10)" }); checks.push({ op: "expand", s: ex.slice(0, 160) });
  const so = await cas({ op: "solve", expr: "x/(x+0.099) = 1/12", var: "x", lo: 0, hi: 1 }); checks.push({ op: "solve", s: String(so).slice(0, 160) });
  const k = await cas({ op: "constants", expr: "0.009/(0.009+0.099)" }).catch((e) => String(e)); checks.push({ op: "constants", s: String(k).slice(0, 120) });
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Conditional probability and Bayes",
    audience: "secondary",
    recap: false,
    show_titles: false,
    beats: [{
      caption: "A medical test says positive. How likely is it that you are really ill?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `P(\\text{ill}\\mid\\text{positive}) = \\;?`, at: [640, 320], size: 90 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- tree
  const tr = await call("diagram_tree", {
    id: "tree",
    root_label: "All",
    at: [140, 110], width: 380, height: 500,
    label_size: 40,
    leaf_products: true,
    branches: [
      { label: "Ill", prob: "1/100", children: [{ label: "Positive", prob: "9/10" }, { label: "Negative", prob: "1/10" }] },
      { label: "Healthy", prob: "99/100", children: [{ label: "Positive", prob: "1/10" }, { label: "Negative", prob: "9/10" }] },
    ],
  });
  log("tree data", JSON.stringify(tr.data ?? tr).slice(0, 1800));
  const flat = (x) => Array.isArray(x) ? x.flatMap(flat) : (x && typeof x === "object") ? Object.values(x).flatMap(flat) : [x];
  const levels = (tr.data?.levels ?? []).map((l) => flat(l).filter((s) => typeof s === "string"));
  const paths = tr.data?.paths ?? {};
  log("levels", JSON.stringify(levels).slice(0, 800));
  log("paths", JSON.stringify(paths).slice(0, 800));
  const pathIds = (key) => { const p = paths[key] ?? {}; return [...flat(p.nodes ?? []), ...flat(p.edges ?? [])].filter((s) => typeof s === "string"); };

  const RX = 1110;
  await call("text_math", { id: "e1", tex: `\\color{#58c4dd}{\\frac1{100}\\cdot\\frac9{10}} = 0.009`, at: [RX, 190], size: 46 });
  await call("text_math", { id: "e2", tex: `\\color{#ffb74d}{\\frac{99}{100}\\cdot\\frac1{10}} = 0.099`, at: [RX, 330], size: 46 });
  await call("text_math", { id: "bay", tex: `P(\\text{ill}\\mid +) = \\frac{0.009}{0.009+0.099}`, at: [RX, 190], size: 38 });
  await call("text_math", { id: "ans", tex: `= \\frac1{12}\\approx 8\\%`, at: [RX, 330], size: 64, color: "accent" });
  await call("text_math", { id: "gen", tex: `P(A\\mid B)=\\frac{P(A\\text{ and }B)}{P(B)}`, at: [640, 300], size: 80 });
  await call("text_math", { id: "gen2", tex: `P(A\\mid B)=\\frac{P(B\\mid A)\\,P(A)}{P(B)}`, at: [640, 480], size: 80, color: "accent" });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const rc = (target, to, at = 0, duration = 0.6) => ({ tool: "anim_recolor", args: { target, to, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Say $1$ in $100$ people is ill. The test spots $9$ in $10$ ill people, but also flags $1$ in $10$ healthy ones.", [
    fo("q", 0, 0.4), fi("tree", 0.2, 1.0),
  ], { min_duration: 8 });
  await beat("B3", "Ill and positive: multiply along the branches, $\\frac1{100}\\cdot\\frac9{10}=0.009$.", [
    ...pathIds("1_1").map((id) => rc(id, "a", 0.2)), wr("e1", 0.6, 1.4),
  ], { min_duration: 6 });
  await beat("B4", "Healthy but positive: $\\frac{99}{100}\\cdot\\frac1{10}=0.099$. Far more people!", [
    ...pathIds("2_1").map((id) => rc(id, "c", 0.2)), wr("e2", 0.6, 1.4),
  ], { min_duration: 6 });
  await beat("B5", "Among positives, the ill share is $\\frac{0.009}{0.009+0.099}=\\frac1{12}$, only about $8\\%$.", [
    fo("e1", 0, 0.4), fo("e2", 0, 0.4), wr("bay", 0.6, 1.6), wr("ans", 2.6, 1.2),
  ], { min_duration: 8 });
  await beat("B6", "In general, $P(A\\mid B)$ is the chance of $A$ once we know $B$. Bayes flips it around.", [
    ...["tree", "bay", "ans"].map((id) => fo(id, 0)), wr("gen", 0.6, 1.6), wr("gen2", 3.0, 1.8),
  ], { min_duration: 8 });

  // ---------------- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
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
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/s07/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s07.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done", l2.data?.clean);
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
