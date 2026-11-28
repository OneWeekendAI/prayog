// v3 s10: Binomial theorem and Pascal's triangle (secondary school). MCP tool calls only.
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/s10");
mkdirSync(here, { recursive: true });
mkdirSync(join(root, "exports/curriculum-v3"), { recursive: true });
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
const H = { acc: "#ffd166", a: "#58c4dd", b: "#ff8a65", g: "#81c784" };
const choose = (n, k) => (k === 0 || k === n ? 1 : choose(n - 1, k - 1) + choose(n - 1, k));
const row = (n) => Array.from({ length: n + 1 }, (_, k) => choose(n, k));
const mono = (n, k) => { const pa = n - k, pb = k; return (pa ? (pa === 1 ? "a" : `a^{${pa}}`) : "") + (pb ? (pb === 1 ? "b" : `b^{${pb}}`) : ""); };
const term = (n, k) => { const co = choose(n, k); return (co === 1 ? "" : `\\color{${H.acc}}{${co}}`) + mono(n, k); };
const rhs = (n, ks = Array.from({ length: n + 1 }, (_, k) => k)) => ks.map((k, i) => (i ? "+" : "") + term(n, k)).join("");
const caExpr = (n) => row(n).map((co, k) => `${co}*a^${n - k}*b^${k}`).join("+");
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Binomial theorem and Pascal's triangle", audience: "secondary school" } });
  writeFileSync(join(here, "_prompt.txt"), JSON.stringify(pr, null, 1));
  for (const [uri, f] of [["prayog://catalog", "_catalog.txt"], ["prayog://style-guide", "_style-guide.txt"]]) {
    const r = await c.request("resources/read", { uri });
    writeFileSync(join(here, f), r.contents.map((x) => x.text).join("\n"));
  }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "recipes", "primitives"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  // ---- CAS checks (every equation step) ----
  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  for (const n of [2, 3, 4, 5]) {
    const q = await cas({ op: "equivalent", expr: `(a+b)^${n}`, other: caExpr(n) });
    checks.push({ n, eq: q.slice(0, 120) });
    if (!/true|equivalent/i.test(q) || /not equivalent|false/i.test(q)) throw new Error(`n=${n} ${q}`);
    const s = await cas({ op: "evaluate", expr: row(n).join("+") });
    checks.push({ n, rowsum: s.slice(0, 80) });
    if (!s.includes(String(2 ** n))) throw new Error(`row sum n=${n} ${s}`);
  }
  for (let n = 1; n <= 5; n++) for (let k = 1; k < n; k++) {
    const s = await cas({ op: "evaluate", expr: `${choose(n - 1, k - 1)}+${choose(n - 1, k)}` });
    if (!s.includes(String(choose(n, k)))) throw new Error(`pascal rule ${n},${k} ${s}`);
  }
  const neg = await cas({ op: "equivalent", expr: "(a+b)^4", other: "a^4+4*a^3*b+5*a^2*b^2+4*a*b^3+b^4" });
  checks.push({ negative: neg.slice(0, 120) });
  if (!/not|false/i.test(neg)) throw new Error("negative control passed");
  const sq = await cas({ op: "equivalent", expr: "(a+b)^2", other: "a^2+a*b+a*b+b^2" });
  if (/not equivalent|false/i.test(sq)) throw new Error("area model " + sq);
  log("cas ok", checks.length);

  // ---- objects ----
  const N = 5, dx = 135, dy = 98, y0 = 64;
  const pos = (n, k) => [640 + (k - n / 2) * dx, y0 + n * dy];
  const cpos = (n, k) => [320 + (k - n / 2) * 104, 84 + n * 92];
  const SC = 0.78;
  const tm = (id, tex, at, size = 40, color) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}) });
  for (let n = 0; n <= N; n++) for (let k = 0; k <= n; k++) await tm(`p${n}_${k}`, String(choose(n, k)), pos(n, k), 72);
  // parent -> child arrows
  const call_arrow = [];
  const par = (n, k) => [[n - 1, k - 1], [n - 1, k]].filter(([m, j]) => m >= 0 && j >= 0 && j <= m);
  for (let n = 1; n <= N; n++) for (let k = 0; k <= n; k++) par(n, k).forEach(([m, j], i) => {
    const P = pos(m, j), C = pos(n, k);
    const L = Math.hypot(C[0] - P[0], C[1] - P[1]), u = [(C[0] - P[0]) / L, (C[1] - P[1]) / L];
    call_arrow.push({ id: `ar${n}_${k}_${i}`, from: [P[0] + u[0] * 42, P[1] + u[1] * 42], to: [C[0] - u[0] * 44, C[1] - u[1] * 44], style: { color: H.acc, width: 5 } });
  });
  for (const a of call_arrow) await call("shape_arrow", a);
  for (let n = 0; n <= N; n++) {
    await tm(`rl${n}`, `\\text{row } ${n}`, [118, y0 + n * dy], 40, "#c9ced6");
    await tm(`s${n}`, `= ${2 ** n}`, [1150, y0 + n * dy], 56, H.g);
  }
  await tm("sumhead", "\\text{sum}", [1150, 20], 36, H.g);
  // area model (a+b)^2 : a = 3 cells, b = 2 cells
  const PX = 940, G = 72;
  const fills = [];
  for (let r = 0; r < 5; r++) for (let q = 0; q < 5; q++) {
    const ra = r < 3, ca = q < 3;
    fills.push({ row: r, col: q, color: ra && ca ? H.a : !ra && !ca ? H.b : H.g, opacity: 0.55 });
  }
  await call("grid_of_squares", { id: "sq", rows: 5, cols: 5, at: [PX, 255], cell: G, fills, style: { color: "#e8eaed", width: 2 } });
  const gx0 = PX - 2.5 * G, gy0 = 255 - 2.5 * G;
  await tm("la_t", "a", [gx0 + 1.5 * G, gy0 - 26], 44, H.a);
  await tm("lb_t", "b", [gx0 + 4 * G, gy0 - 26], 44, H.b);
  await tm("la_l", "a", [gx0 - 28, gy0 + 1.5 * G], 44, H.a);
  await tm("lb_l", "b", [gx0 - 28, gy0 + 4 * G], 44, H.b);
  await tm("c_aa", "a^2", [gx0 + 1.5 * G, gy0 + 1.5 * G], 48, "#0e1116");
  await tm("c_ab1", "ab", [gx0 + 4 * G, gy0 + 1.5 * G], 48, "#0e1116");
  await tm("c_ab2", "ab", [gx0 + 1.5 * G, gy0 + 4 * G], 48, "#0e1116");
  await tm("c_bb", "b^2", [gx0 + 4 * G, gy0 + 4 * G], 48, "#0e1116");
  await tm("q2", `(a+b)^2 = a^2 + \\color{${H.acc}}{2}ab + b^2`, [PX, 500], 50);
  await tm("q2r", `\\color{${H.acc}}{1\\quad2\\quad1}`, [PX, 580], 64);
  // expansions n = 3, 4, 5
  for (const n of [3, 4]) {
    await tm(`rb${n}`, row(n).join("\\quad"), [PX, 130], 76, H.acc);
    await tm(`lh${n}`, `(a+b)^{${n}} =`, [PX, 250], 60);
    await tm(`rh${n}`, rhs(n), [PX, 360], n === 3 ? 52 : 46);
  }
  await tm("note3", `a=b=1:\\quad 1+3+3+1 = 8 = 2^3`, [PX, 500], 40, H.g);
  await tm("note4", `\\color{${H.a}}{a}\\text{ powers fall, }\\color{${H.b}}{b}\\text{ powers rise}`, [PX, 500], 46);
  await tm("note4b", `\\color{${H.a}}{4\\ 3\\ 2\\ 1\\ 0}\\qquad \\color{${H.b}}{0\\ 1\\ 2\\ 3\\ 4}`, [PX, 590], 54);
  await tm("rb5", row(5).join("\\quad"), [PX, 120], 62, H.acc);
  await tm("lh5", `(a+b)^{5} =`, [PX, 225], 58);
  await tm("rh5a", rhs(5, [0, 1, 2]), [PX, 330], 50);
  await tm("rh5b", "+" + rhs(5, [3, 4, 5]), [PX, 420], 50);
  await tm("note5", `\\color{${H.g}}{1+5+10+10+5+1 = 32 = 2^5}`, [PX, 520], 46);
  await tm("endA", `\\text{row } n \\quad\\to\\quad (a+b)^n`, [PX, 200], 66, H.acc);
  await tm("endB", `\\text{entry } k\\quad=\\quad \\color{${H.acc}}{\\text{coefficient of } a^{n-k}b^{k}}`, [PX, 340], 40);
  await tm("endC", `\\text{each entry} = \\text{the two above}`, [PX, 470], 44, H.g);

  // ---- beats ----
  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const rc = (target, to, at = 0, duration = 0.5) => ({ tool: "anim_recolor", args: { target, to, duration }, at });
  const pu = (target, at = 0) => ({ tool: "anim_pulse", args: { target }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const rowIds = (n) => Array.from({ length: n + 1 }, (_, k) => `p${n}_${k}`);
  const allIds = []; for (let n = 0; n <= N; n++) allIds.push(...rowIds(n));
  const feed = (rows, t0, sp) => {
    const st = []; let t = t0;
    for (const n of rows) for (let k = 0; k <= n; k++) {
      const ars = par(n, k).map((_, i) => `ar${n}_${k}_${i}`);
      ars.forEach((a) => st.push(fi(a, t, 0.25)));
      st.push(fi(`p${n}_${k}`, t + 0.25, 0.3), pu(`p${n}_${k}`, t + 0.55));
      ars.forEach((a) => st.push(fo(a, t + 0.7, 0.25)));
      t += sp;
    }
    return st;
  };
  const rl = Array.from({ length: N + 1 }, (_, n) => `rl${n}`);
  await beat("B1", "Start with a 1. Each number is the sum of the two above it: $1+1=2$.",
    [fi("p0_0", 0, 0.3), ...feed([1, 2, 3], 0.5, 0.65), ...rl.slice(0, 4).map((r, i) => fi(r, i === 0 ? 0 : 0.3 + i * 1.3, 0.4))], { min_duration: 7.5 });
  await beat("B2", "Keep going: $3+3=6$ and $4+6=10$. The outside is always 1.",
    [...feed([4, 5], 0.2, 0.5), fi("rl4", 0.4, 0.4), fi("rl5", 3.1, 0.4)], { min_duration: 7 });
  await beat("B3", "Add each row: $1, 2, 4, 8, 16, 32$. Row $n$ adds to $2^n$.",
    [fi("sumhead", 0, 0.4), ...Array.from({ length: N + 1 }, (_, n) => fi(`s${n}`, 0.3 + n * 0.4, 0.4))], { min_duration: 5 });

  const compact = [];
  for (let n = 0; n <= N; n++) for (let k = 0; k <= n; k++) {
    const at = 0.1 + n * 0.08;
    compact.push({ tool: "anim_move", args: { target: `p${n}_${k}`, to: cpos(n, k), duration: 1.3 }, at });
    compact.push({ tool: "anim_scale", args: { target: `p${n}_${k}`, factor: SC, duration: 1.3 }, at });
  }
  const fadeSide = [...rl.map((r) => fo(r, 0, 0.5)), ...Array.from({ length: N + 1 }, (_, n) => fo(`s${n}`, 0, 0.5)), fo("sumhead", 0, 0.5)];
  const cellLabels = ["c_aa", "c_ab1", "c_ab2", "c_bb"];
  await beat("B4", "Now multiply out $(a+b)^2$. A square with side $a+b$ has four pieces.", [
    ...fadeSide, ...compact, fi("sq", 1.6, 0.8), fi("la_t", 2.3, 0.4), fi("lb_t", 2.3, 0.4), fi("la_l", 2.3, 0.4), fi("lb_l", 2.3, 0.4),
    ...cellLabels.map((l, i) => fi(l, 2.8 + i * 0.4, 0.4)),
  ], { min_duration: 6.5 });
  await beat("B5", "Two pieces are $ab$, so $ab$ appears twice. Coefficients $1,2,1$ are row 2.", [
    pu("c_ab1", 0), pu("c_ab2", 0.3), ...rowIds(2).map((id, k) => rc(id, H.acc, 0.4 + k * 0.3)), wr("q2", 0.8, 1.8), fi("q2r", 2.8, 0.5),
  ], { min_duration: 6 });
  await beat("B6", "Try $(a+b)^3$. The coefficients should be row 3: $1,3,3,1$.", [
    ...[...cellLabels, "la_t", "lb_t", "la_l", "lb_l", "sq", "q2", "q2r"].map((x) => fo(x, 0, 0.5)),
    ...rowIds(2).map((id) => rc(id, "#e8eaed", 0, 0.5)),
    ...rowIds(3).map((id, k) => rc(id, H.acc, 0.5 + k * 0.3)), ...rowIds(3).map((id, k) => pu(id, 0.5 + k * 0.3)),
    fi("rb3", 0.8, 0.6), wr("lh3", 1.2, 0.8), wr("rh3", 2.2, 2.2), fi("note3", 5.0, 0.5),
  ], { min_duration: 8 });
  await beat("B7", "Row 4 gives $(a+b)^4$. The power of $a$ falls and the power of $b$ rises.", [
    ...["rb3", "lh3", "rh3", "note3"].map((x) => fo(x, 0, 0.5)),
    ...rowIds(3).map((id) => rc(id, "#e8eaed", 0, 0.5)),
    ...rowIds(4).map((id, k) => rc(id, H.acc, 0.5 + k * 0.3)), ...rowIds(4).map((id, k) => pu(id, 0.5 + k * 0.3)),
    fi("rb4", 0.8, 0.6), wr("lh4", 1.2, 0.8), wr("rh4", 2.2, 2.4), fi("note4", 5.0, 0.5), fi("note4b", 5.8, 0.5),
  ], { min_duration: 8 });
  await beat("B8", "Row 5 gives $(a+b)^5$: $1,5,10,10,5,1$. Set $a=b=1$ and you get the row sum.", [
    ...["rb4", "lh4", "rh4", "note4", "note4b"].map((x) => fo(x, 0, 0.5)),
    ...rowIds(4).map((id) => rc(id, "#e8eaed", 0, 0.5)),
    ...rowIds(5).map((id, k) => rc(id, H.acc, 0.5 + k * 0.25)), ...rowIds(5).map((id, k) => pu(id, 0.5 + k * 0.25)),
    fi("rb5", 0.8, 0.6), wr("lh5", 1.2, 0.8), wr("rh5a", 2.0, 1.8), wr("rh5b", 3.9, 1.8), fi("note5", 6.0, 0.5),
  ], { min_duration: 8.5 });
  await beat("B9", "Recap: row $n$ of Pascal's triangle gives the coefficients of $(a+b)^n$.", [
    ...["rb5", "lh5", "rh5a", "rh5b", "note5"].map((x) => fo(x, 0, 0.5)),
    wr("endA", 0.6, 1.6), fi("endB", 2.4, 0.6), fi("endC", 3.4, 0.6),
    ...rowIds(5).map((id, k) => pu(id, 1.0 + k * 0.2)),
  ], { min_duration: 6 });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 3000) : ""}`);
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
    await call("scene_save", { path: "projects/maths/curriculum-v3/s10/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/s10.mp4" });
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
