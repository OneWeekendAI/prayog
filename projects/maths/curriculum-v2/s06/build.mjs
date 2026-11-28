// v2 s06: Arithmetic and geometric series (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s06");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1000) : JSON.stringify(r).slice(0, 1000) });
  return r;
};
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Arithmetic and geometric series", audience: "secondary school" } });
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
  await num("1+2+3+4+5", 15);
  await num("5*6/2", 15);
  await num("5*6", 30);
  await eqv("n*(n+1)/2 - (n-1)*n/2", "n");
  await eqv("n*(n+1)/2 + n*(n+1)/2", "n*(n+1)");
  await eqv("(1-r)*(1+r+r^2+r^3)", "1-r^4");
  await eqv("a/(1-r)", "a*(1/(1-r))");
  await num("1/2+1/4+1/8+1/16", 15 / 16);
  await num("1-1/2^4", 15 / 16);
  await num("1/2+1/4", 3 / 4); await num("1/2+1/4+1/8", 7 / 8);
  await num("0.5/(1-0.5)", 1);
  await num("1-1/2^30", 1 - 2 ** -30);
  const ex = await cas({ op: "expand", expr: "n*(n+1)" }); checks.push({ op: "expand", s: ex.slice(0, 160) });
  const so = await cas({ op: "solve", expr: "n*(n+1)/2 = 15", var: "n", lo: 0, hi: 10 }); checks.push({ op: "solve", s: String(so).slice(0, 160) });
  const k = await cas({ op: "constants", expr: "1/2+1/4+1/8+1/16" }).catch((e) => String(e)); checks.push({ op: "constants", s: String(k).slice(0, 120) });
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Adding up series",
    audience: "secondary",
    recap: false,
    show_titles: false,
    beats: [{
      caption: "How do we add up a long list of numbers quickly? Start with $1+2+3+\\cdots+n$.",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `1+2+3+\\cdots+n = \\;?`, at: [640, 300], size: 100 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- staircase objects
  const X0 = 110, Y0 = 95, CS = 80, N = 5;
  const cell = (cx, ry) => [X0 + cx * CS + 2, Y0 + ry * CS + 2];
  const rowA = [], rowB = [];
  for (let r = 0; r < N; r++) {
    const ids = [];
    for (let cx = 0; cx <= r; cx++) {
      const id = `a${r}_${cx}`; ids.push(id);
      await call("shape_rect", { id, at: cell(cx, r), width: CS - 4, height: CS - 4, anchor: "vertex:0", style: { color: "a", fill: "a", fill_opacity: 0.8, width: 2 } });
    }
    await call("group_create", { id: `rowA${r}`, ids }); rowA.push(`rowA${r}`);
  }
  const bids = [];
  for (let r = 0; r < N; r++) {
    for (let cx = r + 1; cx <= N; cx++) {
      const id = `b${r}_${cx}`; bids.push(id);
      await call("shape_rect", { id, at: cell(cx, r), width: CS - 4, height: CS - 4, anchor: "vertex:0", style: { color: "accent", fill: "accent", fill_opacity: 0.8, width: 2 } });
    }
  }
  await call("group_create", { id: "stairB", ids: bids });
  const W = (N + 1) * CS, Hh = N * CS;
  await call("shape_brace", { id: "brTop", from: [X0, Y0 - 6], to: [X0 + W, Y0 - 6], side: "left", depth: 14, style: { color: "primary", width: 3 } });
  await call("shape_brace", { id: "brLeft", from: [X0 - 6, Y0 + Hh], to: [X0 - 6, Y0], side: "left", depth: 14, style: { color: "primary", width: 3 } });
  await call("text_math", { id: "tTop", tex: `n+1`, at: [X0 + W / 2, Y0 - 50], size: 44 });
  await call("text_math", { id: "tLeft", tex: `n`, at: [X0 - 50, Y0 + Hh / 2], size: 44 });
  const RX = 925;
  await call("text_math", { id: "r1", tex: `\\color{#58c4dd}{1+2+3+4+5}`, at: [RX, 150], size: 64 });
  await call("text_math", { id: "r1b", tex: `\\color{#58c4dd}{S} = \\color{#58c4dd}{1+2+\\cdots+n}`, at: [RX, 250], size: 54 });
  await call("text_math", { id: "r2", tex: `\\color{#58c4dd}{S}+\\color{#ffd166}{S} = n(n+1)`, at: [RX, 300], size: 60 });
  await call("text_math", { id: "r3", tex: `S = \\frac{n(n+1)}{2}`, at: [RX, 440], size: 80, color: "accent" });
  await call("text_math", { id: "r4", tex: `n=5:\\; \\frac{5\\cdot 6}{2} = 15`, at: [RX, 585], size: 44 });

  // ---------------- halving objects
  await call("layout_number_line", { id: "nl", range: [0, 1, 0.25], at: [640, 370], length: 1100 });
  const stops = [0, 0.5, 0.75, 0.875, 0.9375];
  const jcol = ["a", "b", "c", "d"], jlab = ["$\\frac12$", "$\\frac14$", "$\\frac18$", "$\\frac1{16}$"];
  for (let i = 0; i < 4; i++) {
    await call("number_line_jump", { id: `j${i}`, line: "nl", from: stops[i], to: stops[i + 1], label: jlab[i], height: i === 0 ? 130 : i === 1 ? 100 : i === 2 ? 75 : 55, style: { color: jcol[i], width: 6 }, label_size: i === 3 ? 40 : 50 });
  }
  await call("shape_point", { id: "one", space: "nl", at: [1, 0], radius: 12, style: { color: "accent", fill: "accent" } });
  await call("text_math", { id: "g1", tex: `\\color{#58c4dd}{\\frac12}+\\color{#81c784}{\\frac14}+\\color{#ffb74d}{\\frac18}+\\color{#ba68c8}{\\frac1{16}}+\\cdots`, at: [640, 115], size: 80 });
  await call("text_math", { id: "g2", tex: `\\cdots = 1`, at: [640, 115], size: 80, color: "accent" });
  await call("text_math", { id: "ps", tex: `S_1=\\frac12,\\;\\; S_2=\\frac34,\\;\\; S_3=\\frac78,\\;\\; S_4=\\frac{15}{16}`, at: [640, 485], size: 50 });
  await call("text_math", { id: "psn", tex: `S_n = 1-\\frac{1}{2^n}\\;\\to\\; 1`, at: [640, 580], size: 50, color: "accent" });
  await call("text_equation", { id: "fin", tex: true, at: [640, 290], size: 70, line_height: 150, lines: [
    `\\color{#58c4dd}{1+2+\\cdots+n} = \\frac{n(n+1)}{2}`,
    `\\color{#81c784}{\\frac12+\\frac14+\\frac18+\\cdots} = 1`,
    `a+ar+ar^2+\\cdots = \\frac{a}{1-r}\\quad(|r|<1)`,
  ] });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "Stack the numbers as a staircase: row $k$ has $k$ squares. Here $n=5$.", [
    fo("q", 0), ...rowA.map((g, i) => fi(g, 0.5 + 0.55 * i, 0.5)), wr("r1", 1.0, 1.4), wr("r1b", 3.6, 1.4),
  ], { min_duration: 7 });
  await beat("B3", "Add an upside-down copy. Together the two staircases fill a rectangle $n$ by $n+1$.", [
    fo("r1", 0), fi("stairB", 0.4, 1.0), dr("brTop", 1.6, 0.8), dr("brLeft", 1.6, 0.8), fi("tTop", 2.2), fi("tLeft", 2.2),
  ], { min_duration: 6 });
  await beat("B4", "Two staircases make $n(n+1)$ squares, so one is $\\frac{n(n+1)}{2}$. Check: $\\frac{5\\cdot 6}{2}=15$.", [
    fo("r1b", 0, 0.4), wr("r2", 0.6, 1.2), wr("r3", 2.6, 1.4), wr("r4", 5.0, 1.4),
  ], { min_duration: 9 });
  await beat("B5", "Now halve each time: $\\frac12+\\frac14+\\frac18+\\cdots$. Each hop covers half the distance left to $1$.", [
    ...["r2", "r3", "r4", "tTop", "tLeft", "brTop", "brLeft", "stairB", ...rowA].map((id) => fo(id, 0)),
    dr("nl", 0.3, 0.8), fi("one", 1.0, 0.4), wr("g1", 0.6, 1.6),
    ...[0, 1, 2, 3].flatMap((i) => [dr(`j${i}`, 2.2 + 0.9 * i, 0.7), fi(`j${i}_label`, 2.6 + 0.9 * i, 0.4)]),
  ], { min_duration: 8 });
  await beat("B6", "The partial sums $\\frac12,\\frac34,\\frac78,\\frac{15}{16}$ creep up on $1$. The infinite sum is exactly $1$.", [
    wr("ps", 0.3, 2.0), wr("psn", 3.0, 1.4), fo("g1", 4.5, 0.5), wr("g2", 5.0, 1.0),
  ], { min_duration: 9 });
  await beat("B7", "Arithmetic: $\\frac{n(n+1)}{2}$. Geometric with $|r|<1$: $\\frac{a}{1-r}$.", [
    ...["nl", "one", "g2", "ps", "psn", "j0", "j1", "j2", "j3", "j0_label", "j1_label", "j2_label", "j3_label"].map((id) => fo(id, 0)), wr("fin", 0.3, 3.5),
  ], { min_duration: 6 });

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
    await call("scene_save", { path: "projects/maths/curriculum-v2/s06/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s06.mp4" });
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
