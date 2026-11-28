// v2 s07: Conditional probability and Bayes (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s07");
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
  await num("1000*1/100", 10);
  await num("10*9/10", 9);
  await num("990*1/10", 99);
  await num("9+99", 108);
  await num("9/(9+99)", 1/12);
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

  // ---------------- question
  await call("lesson_storyboard", {
    title: "Conditional probability and Bayes",
    audience: "secondary",
    recap: false,
    show_titles: false,
    title_card: false,
    beats: [{
      caption: "A test says positive. Are you really ill?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `P(\\text{ill}\\mid\\text{positive}) = \\,?`, at: [640, 300], size: 96 } },
        { tool: "anim_write", args: { target: "q", duration: 0.8 }, at: 0.1 },
      ],
    }],
  });

  // ---------------- 1000 people as dots with their own colours
  const GX = 440, GY = 340, SP = 21;
  const cellX = (col) => GX - 19.5 * SP + col * SP;
  const cellY = (row) => GY - 12 * SP + row * SP;
  const R = 7;
  const region = async (id, r0, r1, c0, c1) => call("shape_dot_grid", { id, rows: r1 - r0 + 1, cols: c1 - c0 + 1, at: [cellX((c0 + c1) / 2), cellY((r0 + r1) / 2)], spacing: SP, radius: R, style: { color: "muted", opacity: 0.5 } });
  const greys = [];
  const gr = async (id, ...a) => { await region(id, ...a); greys.push(id); };
  await gr("w0", 0, 5, 10, 39); await gr("w1", 6, 11, 10, 39); await gr("w2", 12, 17, 10, 39); await gr("w3", 18, 23, 10, 39); await gr("w4", 24, 24, 10, 39);
  await gr("w5", 11, 24, 0, 0); await gr("w7", 10, 10, 0, 0); await gr("w6", 11, 24, 1, 9);
  await call("shape_dot_grid", { id: "fill", rows: 11, cols: 10, at: [cellX(4.5), cellY(5)], spacing: SP, radius: R, style: { color: "muted", opacity: 0.5 } });
  const pts = async (grp, color, cells) => {
    const ids = [];
    for (const [r, cc] of cells) { const id = `${grp}_${r}_${cc}`; await call("shape_point", { id, at: [cellX(cc), cellY(r)], radius: R, style: { color, fill: color } }); ids.push(id); }
    await call("group_create", { id: grp, ids });
  };
  await pts("gIP", "a", Array.from({ length: 9 }, (_, r) => [r, 0]));
  await pts("gIN", "bad", [[9, 0]]);
  const hp = []; for (let cc = 1; cc <= 9; cc++) for (let r = 0; r <= 10; r++) hp.push([r, cc]);
  await pts("gHP", "c", hp);
  await call("group_create", { id: "crowd", ids: greys });
  // right-hand piles (targets for the move)
  await call("text_math", { id: "n1000", tex: `1000\\text{ people}`, at: [1070, 150], size: 54 });
  await call("text_math", { id: "n10", tex: `10\\text{ ill}`, at: [1070, 150], size: 54 });
  await call("text_math", { id: "l9", tex: `\\color{a}{9}\\text{ ill}`, at: [945, 610], size: 42 });
  await call("text_math", { id: "l99", tex: `\\color{c}{99}\\text{ healthy}`, at: [1120, 610], size: 42 });
  await call("text_math", { id: "frac", tex: `\\frac{9}{9+99}=\\frac1{12}\\approx 8\\%`, at: [1085, 130], size: 50, color: "accent" });

  // ---------------- tree
  const tr = await call("diagram_tree", {
    id: "tree", root_label: "All",
    at: [80, 70], width: 380, height: 540, label_size: 52, leaf_products: true,
    branches: [
      { label: "Ill", prob: "1/100", children: [{ label: "Positive", prob: "9/10" }, { label: "Negative", prob: "1/10" }] },
      { label: "Healthy", prob: "99/100", children: [{ label: "Positive", prob: "1/10" }, { label: "Negative", prob: "9/10" }] },
    ],
  });
  const flat = (x) => Array.isArray(x) ? x.flatMap(flat) : (x && typeof x === "object") ? Object.values(x).flatMap(flat) : [x];
  const paths = tr.data?.paths ?? {};
  log("paths", JSON.stringify(paths).slice(0, 600));
  const pathIds = (key) => { const p = paths[key] ?? {}; return [...flat(p.nodes ?? []), ...flat(p.edges ?? [])].filter((s) => typeof s === "string"); };
  const RX = 1080;
  await call("text_math", { id: "e1", tex: `\\color{#58c4dd}{\\frac1{100}\\cdot\\frac9{10}} = 0.009`, at: [1105, 200], size: 42 });
  await call("text_math", { id: "e2", tex: `\\color{#ffb74d}{\\frac{99}{100}\\cdot\\frac1{10}} = 0.099`, at: [1105, 380], size: 42 });
  await call("text_math", { id: "bay", tex: `P(\\text{ill}\\mid +) = \\frac{0.009}{0.009+0.099}`, at: [1100, 230], size: 34 });
  await call("text_math", { id: "ans", tex: `\\frac1{12}\\approx 8\\%`, at: [1105, 430], size: 60, color: "accent" });
  await call("text_math", { id: "gen", tex: `P(A\\mid B)=\\frac{P(A\\text{ and }B)}{P(B)}`, at: [640, 250], size: 84 });
  await call("text_math", { id: "gen2", tex: `P(A\\mid B)=\\frac{P(B\\mid A)\\,P(A)}{P(B)}`, at: [640, 460], size: 84, color: "accent" });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const rc = (target, to, at = 0, duration = 0.6) => ({ tool: "anim_recolor", args: { target, to, duration }, at });
  const pu = (target, at = 0, duration = 0.8) => ({ tool: "anim_pulse", args: { target, duration }, at });
  const hl = (target, at = 0, duration = 1) => ({ tool: "anim_highlight", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Picture $1000$ people. About $1$ in $100$ is ill.", [
    fo("q", 0.4, 0.5), fi("crowd", 0, 0.8), fi("fill", 0, 0.8), wr("n1000", 0.3, 0.8),
  ], { min_duration: 4 });
  await beat("B3", "That is only $10$ ill people.", [
    fi("gIP", 0, 0.5), fi("gIN", 0, 0.5), fo("n1000", 0, 0.3), wr("n10", 0.3, 0.7), pu("gIP", 1.0), pu("gIN", 1.0),
  ], { min_duration: 3 });
  await beat("B4", "The test catches $9$ of the $10$: positive.", [
    hl("gIP", 0, 1.0), pu("gIP", 0.5),
  ], { min_duration: 3 });
  await beat("B5", "It also flags $1$ in $10$ healthy people: $99$ false alarms!", [
    fi("gHP", 0, 0.8), fo("fill", 0.6, 0.3), pu("gHP", 0.9),
  ], { min_duration: 4 });
  await beat("B6", "Only positives matter. Pull them out of the crowd.", [
    fo("n10", 0, 0.4),
    { tool: "anim_move", args: { target: "gIP", to: [945, 400], duration: 1.8 }, at: 0.3 },
    { tool: "anim_move", args: { target: "gHP", to: [1120, 400], duration: 1.8 }, at: 0.3 },
    { tool: "anim_scale", args: { target: "gIP", factor: 1.3, duration: 1.8 }, at: 0.3 },
    { tool: "anim_scale", args: { target: "gHP", factor: 1.3, duration: 1.8 }, at: 0.3 },
    wr("l9", 2.2, 0.6), wr("l99", 2.4, 0.6),
  ], { min_duration: 5 });
  await beat("B6b", "Among positives, only $9$ of $108$ are ill: about $\\frac1{12}$.", [
    wr("frac", 0, 1.4), pu("frac", 1.5), pu("gIP", 0.4),
  ], { min_duration: 5 });
  await beat("B7", "The same story as a tree: multiply along the branches.", [
    ...["crowd", "fill", "gIP", "gIN", "gHP", "l9", "l99", "frac"].map((id) => fo(id, 0, 0.5)), fi("tree", 0.6, 1.0),
  ], { min_duration: 5 });
  await beat("B8", "Ill and positive: $\\frac1{100}\\cdot\\frac9{10}=0.009$.", [
    ...pathIds("1_1").map((id) => rc(id, "a", 0.2)), wr("e1", 0.6, 1.4),
  ], { min_duration: 5 });
  await beat("B9", "Healthy but positive: $\\frac{99}{100}\\cdot\\frac1{10}=0.099$. Far more!", [
    ...pathIds("2_1").map((id) => rc(id, "c", 0.2)), wr("e2", 0.6, 1.4),
  ], { min_duration: 5 });
  await beat("B10", "Ill share of positives: $\\frac{0.009}{0.108}=\\frac1{12}$, the same $8\\%$.", [
    fo("e1", 0, 0.4), fo("e2", 0, 0.4), wr("bay", 0.3, 1.4), wr("ans", 1.9, 1.0),
  ], { min_duration: 7 });
  await beat("B11", "In general, $P(A\\mid B)$ is the chance of $A$ once we know $B$. Bayes flips it around.", [
    ...["tree", "bay", "ans"].map((id) => fo(id, 0, 0.4)), wr("gen", 0.1, 1.4), wr("gen2", 2.6, 1.6),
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
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2.data ?? l2, null, 1));
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/s07/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s07.mp4" });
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
