// v2 s10: Binomial theorem and Pascal's triangle (secondary school). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/s10");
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
const HEX = { c: "#ffd166", a: "#58c4dd", b: "#ff8a65", sum: "#81c784" };
const choose = (n, k) => (k === 0 || k === n ? 1 : choose(n - 1, k - 1) + choose(n - 1, k));
const row = (n) => Array.from({ length: n + 1 }, (_, k) => choose(n, k));
const expand = (n) => row(n).map((co, k) => {
  const pa = n - k, pb = k;
  const mono = (pa ? (pa === 1 ? "a" : `a^{${pa}}`) : "") + (pb ? (pb === 1 ? "b" : `b^{${pb}}`) : "");
  const cs = co === 1 ? "" : `\\color{${HEX.c}}{${co}}`;
  return (k ? "+" : "") + cs + mono;
}).join("");
const caExpr = (n) => row(n).map((co, k) => `${co}*a^${n - k}*b^${k}`).join("+");
try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Binomial theorem and Pascal's triangle", audience: "secondary school" } });
  writeFileSync(join(here, "_prompt.txt"), JSON.stringify(pr, null, 1));
  for (const [uri, f] of [["prayog://catalog", "_catalog.txt"], ["prayog://style-guide", "_style-guide.txt"]]) {
    const r = await c.request("resources/read", { uri });
    writeFileSync(join(here, f), r.contents.map((x) => x.text).join("\n"));
  }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "recipes"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "secondary" });

  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  for (const n of [2, 3, 4, 5]) {
    const e = await cas({ op: "expand", expr: `(a+b)^${n}` });
    const q = await cas({ op: "equivalent", expr: e.replace(/^.*?"(?=[^"]*$)/, "") && `(a+b)^${n}`, other: caExpr(n) });
    checks.push({ n, expand: e.slice(0, 200), eq: q.slice(0, 80) });
    if (!/equivalent|true/i.test(q) || /not|false/i.test(q.slice(0, 20))) throw new Error(`n=${n} ${q}`);
    const s = await cas({ op: "evaluate", expr: row(n).join("+") });
    if (!s.includes(String(2 ** n))) throw new Error(`row sum n=${n} ${s}`);
    checks.push({ n, rowsum: s.slice(0, 80) });
  }
  const neg = await cas({ op: "equivalent", expr: "(a+b)^4", other: "a^4+4*a^3*b+5*a^2*b^2+4*a*b^3+b^4" });
  checks.push({ negative: neg.slice(0, 80) });
  if (/^"?equivalent|true/i.test(neg)) throw new Error("negative control passed");
  const s33 = await cas({ op: "evaluate", expr: "3+3" }); if (!s33.includes("6")) throw new Error("3+3");
  const s4 = await cas({ op: "evaluate", expr: "(a+b)^4", vars: { a: 1, b: 1 } }); if (!s4.includes("16")) throw new Error("(1+1)^4");
  log("cas ok", checks.length);

  const tm = (id, tex, at, size = 40, color) => call("text_math", { id, tex, at, size, ...(color ? { color } : {}) });
  const N = 6, dx = 135, dy = 88, y0 = 70;
  const pos = (n, k) => [640 + (k - n / 2) * dx, y0 + n * dy];
  const tri = [];
  for (let n = 0; n <= N; n++) for (let k = 0; k <= n; k++) {
    tri.push([n, k]);
    await tm(`p${n}_${k}`, String(choose(n, k)), pos(n, k), 72, n === 3 && k === 1 ? HEX.c : undefined);
  }
  // row sums at right, rule at left
  for (let n = 0; n <= N; n++) await tm(`s${n}`, `= ${2 ** n}`, [1150, y0 + n * dy], 52, HEX.sum);
  await tm("sumhead", "2^n", [1150, 24], 40, HEX.sum);
  await tm("rule", `\\color{${HEX.c}}{3+3=6}`, [160, 300], 56);
  for (let n = 2; n <= 4; n++) await tm(`e${n}`, `(a+b)^{${n}} = ${expand(n)}`, [640, 130 + (n - 2) * 135], 54);
  await tm("e5", `(a+b)^{5} = ${expand(5)}`, [640, 200], 50);
  await tm("row5", `\\text{row 5:}\\quad \\color{${HEX.c}}{1\\;\\;5\\;\\;10\\;\\;10\\;\\;5\\;\\;1}`, [640, 370], 60);
  await tm("note", `\\color{${HEX.a}}{a}\\text{ powers go down, }\\color{${HEX.b}}{b}\\text{ powers go up}`, [640, 560], 52);
  await tm("end", `\\text{row } n \\;\\to\\; (a+b)^n`, [640, 360], 80, HEX.sum);

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  const triIds = tri.map(([n, k]) => `p${n}_${k}`);
  const rowIds = (n) => Array.from({ length: n + 1 }, (_, k) => `p${n}_${k}`);

  await beat("B1", "Pascal's triangle starts with a 1 at the top. Every row begins and ends with 1.",
    Array.from({ length: N + 1 }, (_, n) => rowIds(n).map((id) => fi(id, 0.3 + n * 0.55, 0.5))).flat(), { min_duration: 6 });
  await beat("B2", "Each number is the sum of the two above it: $3+3=6$.", [wr("rule", 0.2, 1.2)], { min_duration: 5 });
  await beat("B3", "Each row adds up to $2^n$: $1, 2, 4, 8, 16, 32, 64$.",
    [fi("sumhead", 0, 0.5), ...Array.from({ length: N + 1 }, (_, n) => fi(`s${n}`, 0.3 + n * 0.35, 0.5))], { min_duration: 5 });
  await beat("B4", "Now expand brackets: $(a+b)^2$, $(a+b)^3$ and $(a+b)^4$. Look at the coefficients.", [
    ...triIds.map((i) => fo(i, 0)), ...Array.from({ length: N + 1 }, (_, n) => fo(`s${n}`, 0)), fo("sumhead", 0), fo("rule", 0),
    wr("e2", 0.7, 1.5), wr("e3", 2.4, 1.8), wr("e4", 4.4, 2.0),
  ], { min_duration: 8 });
  await beat("B5", "They are exactly rows 2, 3 and 4 of the triangle: $1,4,6,4,1$ for $(a+b)^4$.", [], { min_duration: 4 });
  await beat("B6", "In each term the power of $a$ goes down and the power of $b$ goes up.", [wr("note", 0, 1.5)], { min_duration: 5 });
  await beat("B7", "So $(a+b)^5$ uses row 5: $1, 5, 10, 10, 5, 1$.", [
    fo("e2", 0), fo("e3", 0), fo("e4", 0), fo("note", 0), wr("e5", 0.7, 2.2), wr("row5", 3.0, 1.8),
  ], { min_duration: 8 });
  await beat("B8", "Recap: row $n$ of Pascal's triangle gives the coefficients of $(a+b)^n$.", [fo("e5", 0), fo("row5", 0), wr("end", 0.6, 1.8)], { min_duration: 6 });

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
    await call("scene_save", { path: "projects/maths/curriculum-v2/s10/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/s10.mp4" });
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
