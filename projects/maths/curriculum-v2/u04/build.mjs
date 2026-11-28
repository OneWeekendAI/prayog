// u04 (v2): Proof by induction. MCP tool calls only.
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = join(root, "projects/maths/curriculum-v2/u04");
const final = process.argv[2] === "final";
const m = await connect();
const log = [];
const call = async (name, args = {}) => {
  const r = await m.call(name, args);
  log.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : r });
  return r;
};
const short = (r) => (typeof r === "string" ? r : JSON.stringify(r)).slice(0, 1800);

await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Proof by induction: dominoes and the sum of the first n odd numbers", audience: "university" } });
await m.request("resources/read", { uri: "prayog://catalog" });
await m.request("resources/read", { uri: "prayog://style-guide" });
await call("toolsets_list");
await call("toolsets_enable", { names: ["lesson", "object", "style", "text", "anim", "math", "output", "shape", "layout"] }).catch((e) => console.log("enable:", String(e).slice(0, 200)));

// --- CAS checks ---
const checks = [];
const chk = async (label, args, test) => {
  const r = await call("cas", args);
  const ok = test(r);
  checks.push({ label, ok, r: short(r) });
  console.log(ok ? "ok" : "FAIL", label, short(r).slice(0, 160));
  if (!ok) throw new Error(`CAS check failed: ${label}`);
};
const num = (r) => Number(typeof r === "object" ? (r.value ?? r.result ?? r.data) : String(r).match(/-?\d+(\.\d+)?/)?.[0]);
const has = (r, ...xs) => xs.every((x) => JSON.stringify(r).includes(x));
const eqv = (r) => /equivalent|true/i.test(JSON.stringify(r)) && !/not equivalent|differ|false/i.test(JSON.stringify(r));
await chk("1 = 1^2", { op: "evaluate", expr: "1-1^2" }, (r) => Math.abs(num(r)) < 1e-9);
await chk("1+3 = 2^2", { op: "evaluate", expr: "1+3" }, (r) => num(r) === 4);
await chk("1+3+5 = 3^2", { op: "evaluate", expr: "1+3+5" }, (r) => num(r) === 9);
await chk("1+3+5+7 = 4^2", { op: "evaluate", expr: "1+3+5+7" }, (r) => num(r) === 16);
await chk("1+3+5+7+9 = 5^2", { op: "evaluate", expr: "1+3+5+7+9" }, (r) => num(r) === 25);
await chk("L layer 5 has 5^2-4^2 = 9 cells", { op: "evaluate", expr: "5^2-4^2" }, (r) => num(r) === 9);
await chk("(k+1)th odd number = 2(k+1)-1 = 2k+1", { op: "equivalent", expr: "2*(k+1)-1", other: "2*k+1" }, eqv);
await chk("expand (k+1)^2 = k^2+2k+1", { op: "expand", expr: "(k+1)^2" }, (r) => has(r, "k^2") && has(r, "2") && has(r, "1"));
await chk("k^2+(2k+1) = (k+1)^2", { op: "equivalent", expr: "k^2+(2*k+1)", other: "(k+1)^2" }, eqv);
await chk("layer size n^2-(n-1)^2 = 2n-1", { op: "equivalent", expr: "n^2-(n-1)^2", other: "2*n-1" }, eqv);
await chk("k^2+(2k+1) matches k^2+2k+1", { op: "equivalent", expr: "k^2+(2*k+1)", other: "k^2+2*k+1" }, eqv);

// --- scene ---
await call("scene_new", { title: "Proof by induction", aspect: "16:9" });
await call("scene_settings", { audience: "university" });

const HEX = { dom: "#58c4dd", fall: "#83e377", hi: "#ffd166", warn: "#ff8a65", muted: "#c9ced6", good: "#83e377" };
const LAY = ["#58c4dd", "#83e377", "#ffd166", "#ff8a65", "#c792ea"];
// dominoes
const XS = [130, 320, 510, 700, 890, 1080], BASE = 420, W = 44, H = 170;
for (let i = 0; i < XS.length; i++) {
  await call("shape_rect", { id: `d${i}`, at: [XS[i], BASE], anchor: "bottom", width: W, height: H, style: { color: HEX.dom, fill: HEX.dom, fill_opacity: 0.85, width: 3 } });
  await call("text_math", { id: `n${i}`, tex: `${i + 1}`, at: [XS[i], BASE + 45], size: 38, color: HEX.muted });
}
await call("text_math", { id: "dots", tex: "\\cdots", at: [1205, BASE - 60], size: 64, color: HEX.muted });
await call("text_math", { id: "claim", tex: "1+3+5+\\cdots+(2n-1)=n^2", at: [640, 120], size: 68 });
await call("text_math", { id: "hd", tex: "\\text{Domino } k \\text{ falls} \\;\\Leftrightarrow\\; P(k) \\text{ is true}", at: [640, 120], size: 52 });
await call("text_math", { id: "r1", tex: `\\color{${HEX.hi}}{\\text{1. Base case: domino 1 falls}}`, at: [640, 530], size: 46 });
await call("text_math", { id: "r2", tex: `\\color{${HEX.warn}}{\\text{2. Step: if domino } k \\text{ falls, so does domino } k+1}`, at: [640, 595], size: 46 });
await call("text_math", { id: "concl", tex: `\\color{${HEX.good}}{\\text{Both hold} \\;\\Rightarrow\\; \\text{every domino falls}}`, at: [640, 120], size: 52 });

// L-shaped layers: 5x5 grid
const CELL = 100, GX = 60, GY = 105;
const cells = [];
for (let r = 0; r < 5; r++) for (let c = 0; c < 5; c++) {
  const j = Math.max(r, c); // layer index 0..4
  const id = `c${r}${c}`;
  await call("shape_rect", { id, at: [GX + c * CELL, GY + r * CELL], anchor: "vertex:0", width: CELL, height: CELL, style: { color: "#0d0f14", fill: LAY[j], fill_opacity: 0.92, width: 4 } });
  cells.push({ id, j });
}
await call("shape_rect", { id: "blk", at: [GX, GY], anchor: "vertex:0", width: 4 * CELL, height: 4 * CELL, style: { color: "#0d0f14", fill: LAY[0], fill_opacity: 0.95, width: 4 } });
await call("text_math", { id: "blkl", tex: "k^2", at: [GX + 2 * CELL, GY + 2 * CELL], size: 110, color: "#0d0f14" });
const col = (j, t) => `\\color{${LAY[j]}}{${t}}`;
const sums = [[1], [1, 3], [1, 3, 5], [1, 3, 5, 7], [1, 3, 5, 7, 9]];
const EX = 925;
for (let j = 0; j < 5; j++) {
  const lhs = sums[j].map((v, i) => col(i, v)).join("+");
  await call("text_math", { id: `e${j}`, tex: `${lhs}=${j + 1}^2`, at: [EX, 160 + j * 100], size: 50 });
}
// inductive step
await call("text_math", { id: "ih", tex: `\\text{Assume } ${col(0, "1+3+\\cdots+(2k-1)=k^2")}`, at: [EX, 160], size: 40 });
await call("text_math", { id: "s1", tex: `${col(0, "k^2")}+${col(4, "(2k+1)")}`, at: [EX, 270], size: 58 });
await call("text_math", { id: "s2", tex: `=k^2+2k+1`, at: [EX, 380], size: 58 });
await call("text_math", { id: "s3", tex: `=(k+1)^2`, at: [EX, 490], size: 62 });
await call("text_math", { id: "why", tex: `\\color{${HEX.good}}{P(k)\\Rightarrow P(k+1)}`, at: [EX, 590], size: 52 });
await call("text_math", { id: "recap", tex: `1+3+5+\\cdots+(2n-1)=n^2`, at: [EX, 250], size: 46 });
await call("text_math", { id: "recap2", tex: `\\color{${HEX.good}}{\\text{base case + step: true for every } n\\ge 1}`, at: [EX, 400], size: 36 });

const fi = (target, at, duration) => ({ tool: "anim_fade_in", args: { target, ...(duration && { duration }) }, ...(at !== undefined && { at }) });
const fo = (target, at) => ({ tool: "anim_fade_out", args: { target }, ...(at !== undefined && { at }) });
const wr = (target, at, duration) => ({ tool: "anim_write", args: { target, ...(duration && { duration }) }, ...(at !== undefined && { at }) });
const fall = (i, at) => ({ tool: "anim_rotate", args: { target: `d${i}`, angle: -78, about: [XS[i] + W / 2, BASE], duration: 0.5 }, at });
const rec = (i, at) => ({ tool: "anim_recolor", args: { target: `d${i}`, to: HEX.fall, duration: 0.4 }, at });
const rc = (target, to, at) => ({ tool: "anim_recolor", args: { target, to, duration: 0.8 }, at });
const doms = XS.map((_, i) => i);
const layer = (j) => cells.filter((c) => c.j === j).map((c) => c.id);

const beats = [
  { caption: "Claim: the first $n$ odd numbers sum to $n^2$. How do we prove it for every $n$?", title: false,
    steps: [wr("claim"), ...doms.flatMap((i) => [fi(`d${i}`, 1.2 + i * 0.15), fi(`n${i}`, 1.2 + i * 0.15)]), fi("dots", 2.4)] },
  { caption: "Picture infinitely many dominoes: domino $n$ falls when $P(n)$ is proved.", title: false, steps: [fo("claim"), wr("hd", 0.6)] },
  { caption: "Step 1, the base case: push domino $1$.", title: false, steps: [wr("r1"), fall(0, 1.5), rec(0, 1.5)] },
  { caption: "Step 2, the inductive step: each falling domino knocks over the next, so all fall.", title: false,
    steps: [wr("r2"), ...doms.slice(1).flatMap((i) => [fall(i, 2.2 + (i - 1) * 0.4), rec(i, 2.2 + (i - 1) * 0.4)]), fo("hd", 2.0), wr("concl", 5.0)] },
  { caption: "Test it: each new L-shaped layer adds the next odd number, and the square grows.", title: false,
    steps: [
      ...doms.flatMap((i) => [fo(`d${i}`, 0), fo(`n${i}`, 0)]), fo("dots", 0), fo("r1", 0), fo("r2", 0), fo("concl", 0),
      ...[0, 1, 2, 3, 4].flatMap((j) => [...layer(j).map((id) => fi(id, 0.8 + j * 1.8, 0.6)), wr(`e${j}`, 0.9 + j * 1.8, 1.2)]),
    ] },
  { caption: "Inductive step: assume $P(k)$, add the next odd number $2k+1$, and get $(k+1)^2$.", title: false,
    steps: [
      ...[0, 1, 2, 3, 4].map((j) => fo(`e${j}`, 0)),
      fi("blk", 0.2, 0.8), fi("blkl", 0.6, 0.8),
      wr("ih", 0.8, 1.8), wr("s1", 3.0, 1.4), wr("s2", 5.0, 1.4), wr("s3", 6.8, 1.4), wr("why", 8.6, 1.2),
    ] },
  { caption: "By induction, the formula holds for every $n$.", title: false,
    steps: [fo("ih"), fo("s1"), fo("s2"), fo("s3"), fo("why"), wr("recap", 0.8, 1.8), wr("recap2", 3.0, 1.8)] },
];
console.log("storyboard:", short(await call("lesson_storyboard", { title: "Proof by induction", beats, append: true, title_card: true, recap: false, show_titles: false, pace: 1 })));
console.log("lint0:", short(await call("lint_scene")));
console.log("autofix:", short(await call("lesson_autofix")));
console.log("retime:", short(await call("lesson_retime", { chars_per_sec: 12 })));
console.log("lint1:", short(await call("lint_scene")));
console.log("autofix2:", short(await call("lesson_autofix")));
console.log("lint2:", short(await call("lint_scene")));
console.log("summary:", short(await call("scene_summary")).slice(0, 400));

const sheet = await m.raw("render_contact_sheet", { frames: 24, width: 2400 });
const img = sheet.content.find((c) => c.type === "image");
if (img) writeFileSync(join(dir, "contact-sheet.png"), Buffer.from(img.data, "base64"));
else console.log("sheet:", m.text(sheet).slice(0, 500));
if (final) {
  console.log("save:", short(await call("scene_save", { path: "projects/maths/curriculum-v2/u04/scene.json" })));
  console.log("export:", short(await call("export_video", { preset: "720p", path: "exports/curriculum-v2/u04.mp4" })));
}
writeFileSync("/tmp/u04v2-log.json", JSON.stringify({ checks, log }, null, 1));
m.close();
