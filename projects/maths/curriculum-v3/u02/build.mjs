// u02 (v3): Eigenvectors and eigenvalues. MCP tool calls only. make_lesson topic "Eigenvectors and eigenvalues", audience "university".
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
const dir = join(root, "projects/maths/curriculum-v3/u02");
const final = process.argv[2] === "final";
const m = await connect();
const log = [];
const call = async (name, args = {}) => { const r = await m.call(name, args); log.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : r }); return r; };
const short = (r) => (typeof r === "string" ? r : JSON.stringify(r)).slice(0, 1800);
await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Eigenvectors and eigenvalues", audience: "university" } });
await m.request("resources/read", { uri: "prayog://catalog" });
await m.request("resources/read", { uri: "prayog://style-guide" });
await call("toolsets_list");
await call("toolsets_enable", { names: ["lesson", "object", "style", "text", "anim", "graph", "math", "output", "shape", "layout"] }).catch((e) => console.log("enable:", String(e).slice(0, 200)));

const checks = [];
const chk = async (label, args, test) => {
  const r = await call("cas", args); const ok = test(r);
  checks.push({ label, ok, r: short(r) }); console.log(ok ? "ok" : "FAIL", label, short(r).slice(0, 160));
  if (!ok) throw new Error(`CAS check failed: ${label}`);
};
const num = (r) => Number(typeof r === "object" ? (r.value ?? r.result ?? r.data) : String(r).match(/-?\d+(\.\d+)?/)?.[0]);
const has = (r, ...xs) => xs.every((x) => JSON.stringify(r).includes(x));
await chk("A v1 x entry 3", { op: "evaluate", expr: "3*1 + 1*0" }, (r) => Math.abs(num(r) - 3) < 1e-9);
await chk("A v2 (1,-1) x entry 2", { op: "evaluate", expr: "3*1 + 1*(-1)" }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("A v2 y entry -2", { op: "evaluate", expr: "0*1 + 2*(-1)" }, (r) => Math.abs(num(r) + 2) < 1e-9);
await chk("A(0,1) x entry 1: off its line", { op: "evaluate", expr: "3*0 + 1*1" }, (r) => Math.abs(num(r) - 1) < 1e-9);
await chk("arrow tip (1-t)v+tAv: x = x + t(2x+y)", { op: "equivalent", expr: "(1-t)*x + t*(3*x+y)", other: "x + t*(2*x+y)" }, (r) => /equivalent/.test(JSON.stringify(r)) && !/not equivalent|differ/.test(JSON.stringify(r)));
await chk("arrow tip y = y + t*y", { op: "equivalent", expr: "(1-t)*y + t*(2*y)", other: "y + t*y" }, (r) => /equivalent/.test(JSON.stringify(r)) && !/not equivalent|differ/.test(JSON.stringify(r)));
await chk("det(A-lI) = l^2-5l+6", { op: "expand", expr: "(3-l)*(2-l)", }, (r) => has(r, "l^2") && has(r, "5") && has(r, "6"));
await chk("roots 2 and 3", { op: "solve", expr: "(3-l)*(2-l) = 0", var: "l" }, (r) => has(r, "2") && has(r, "3"));
await chk("trace 5", { op: "evaluate", expr: "3+2" }, (r) => Math.abs(num(r) - 5) < 1e-9);
await chk("det 6", { op: "evaluate", expr: "3*2 - 1*0" }, (r) => Math.abs(num(r) - 6) < 1e-9);

await call("scene_new", { title: "Eigenvectors and eigenvalues", aspect: "16:9" });
await call("scene_settings", { audience: "university" });
await call("var_add", { name: "t", value: 0 });
const HEX = { v1: "#58c4dd", v2: "#83e377", w: "#9aa4b2", lam: "#ffd166" };
const RX = 960;
await call("layout_axes", { id: "ax", x_range: [-4.5, 4.5, 1], y_range: [-4.5, 4.5, 1], rect: [30, 40, 640, 590], tick_format: "int" });
await call("grid_transform", { id: "gt", axes: "ax", matrix: [[3, 1], [0, 2]], t: "t", range: 2 });
await call("shape_segment", { id: "L1", space: "ax", from: [-4.4, 0], to: [4.4, 0], style: { color: HEX.v1, width: 2, dash: [10, 8] } });
await call("shape_segment", { id: "L2", space: "ax", from: [-4.4, 4.4], to: [4.4, -4.4], style: { color: HEX.v2, width: 2, dash: [10, 8] } });
const R = 1.25, N = 16;
for (let k = 0; k < N; k++) {
  const a = (2 * Math.PI * k) / N;
  const x = +(R * Math.cos(a)).toFixed(4), y = +(R * Math.sin(a)).toFixed(4);
  const eig1 = k === 0 || k === 8, eig2 = k === 14 || k === 6;
  const color = eig1 ? HEX.v1 : eig2 ? HEX.v2 : HEX.w;
  await call("shape_arrow", { id: `ar${k}`, space: "ax", from: [0, 0], to: [`${x}+t*(${(2 * x + y).toFixed(4)})`, `${y}+t*(${y})`], style: { color, width: eig1 || eig2 ? 6 : 3 } });
}
await call("text_math", { id: "ttl", tex: "\\text{Eigenvectors and eigenvalues}", at: [RX, 70], size: 40 });
await call("text_math", { id: "mat", tex: "A=\\begin{pmatrix}3&1\\\\0&2\\end{pmatrix}", at: [RX, 190], size: 62 });
await call("text_math", { id: "e1", tex: `\\color{${HEX.v1}}{A\\mathbf{v}_1}=\\color{${HEX.lam}}{3}\\,\\color{${HEX.v1}}{\\mathbf{v}_1}`, at: [RX, 330], size: 54 });
await call("text_math", { id: "e2", tex: `\\color{${HEX.v2}}{A\\mathbf{v}_2}=\\color{${HEX.lam}}{2}\\,\\color{${HEX.v2}}{\\mathbf{v}_2}`, at: [RX, 430], size: 54 });
await call("text_math", { id: "def", tex: `A\\mathbf{v}=\\color{${HEX.lam}}{\\lambda}\\,\\mathbf{v}`, at: [RX, 330], size: 62 });
await call("text_math", { id: "cp", tex: "\\det(A-\\lambda I)=(3-\\lambda)(2-\\lambda)=0", at: [RX, 330], size: 33 });
await call("text_math", { id: "cp2", tex: `\\lambda=\\color{${HEX.lam}}{3}\\ \\text{or}\\ \\color{${HEX.lam}}{2}`, at: [RX, 440], size: 56 });

const fi = (target) => ({ tool: "anim_fade_in", args: { target } });
const fo = (target) => ({ tool: "anim_fade_out", args: { target } });
const wr = (target) => ({ tool: "anim_write", args: { target } });
const tw = (to, duration) => ({ tool: "anim_tween_var", args: { var: "t", to, duration } });
const pulse = (target) => ({ tool: "anim_pulse", args: { target } });
const pre = await call("lint_scene");
const later = new Set(["e1","e2","def","cp","cp2","mat"]);
const base = [...new Set((pre.data?.issues ?? []).filter((i) => i.code === "never_revealed").flatMap((i) => i.ids))].filter((i) => !later.has(i));
console.log("base ids:", base.length);
const f0 = base.map((target) => ({ tool: "anim_fade_in", args: { target, duration: 0 }, at: 0 }));
const beats = [
  { caption: "A matrix $A$ moves every vector. Sixteen arrows, all about to be transformed.", title: false, steps: [...f0, wr("mat"), { tool: "anim_wait", args: { duration: 1 } }] },
  { caption: "Apply $A$: most arrows are knocked off the line they started on.", title: false, steps: [tw(1, 5)] },
  { caption: "But two directions stay on their own line and are only stretched.", title: false, steps: [pulse("ar0"), pulse("ar6"), pulse("ar8"), pulse("ar14")] },
  { caption: "Blue is stretched by 3, green by 2.", title: false, steps: [wr("e1"), wr("e2")] },
  { caption: "Replay: watch the blue and green arrows slide along their dashed lines.", title: false, steps: [tw(0, 2.5), tw(1, 3.5)] },
  { caption: "These are eigenvectors: $A\\mathbf{v}=\\lambda\\mathbf{v}$, and $\\lambda$ is the eigenvalue.", title: false, steps: [fo("e1"), fo("e2"), wr("def")] },
  { caption: "Find $\\lambda$ from $\\det(A-\\lambda I)=0$: here $3$ and $2$.", title: false, steps: [fo("def"), wr("cp"), wr("cp2")] },
  { caption: "Eigenvectors are the directions $A$ does not turn.", title: false, steps: [tw(0, 2), tw(1, 3)] },
];
console.log("storyboard:", short(await call("lesson_storyboard", { title: "Eigenvectors and eigenvalues", beats, append: true, title_card: false, recap: false, show_titles: false, pace: 1 })));
for (let i = 0; i < 2; i++) {
  console.log("lint:", short(await call("lint_scene")));
  console.log("autofix:", short(await call("lesson_autofix")));
  console.log("retime:", short(await call("lesson_retime", { chars_per_sec: 15 })));
}
const lint = await call("lint_scene");
console.log("lintF:", short(lint));
const sheet = await m.raw("render_contact_sheet", { frames: 24, width: 2400 });
const img = sheet.content.find((c) => c.type === "image");
if (img) writeFileSync(join(dir, "contact-sheet.png"), Buffer.from(img.data, "base64")); else console.log("sheet:", m.text(sheet).slice(0, 500));
if (final) {
  writeFileSync(join(dir, "lint.json"), JSON.stringify(lint, null, 1));
  console.log("save:", short(await call("scene_save", { path: "projects/maths/curriculum-v3/u02/scene.json" })));
  console.log("export:", short(await call("export_video", { preset: "720p", path: "exports/curriculum-v3/u02.mp4" })));
}
writeFileSync("/tmp/u02v3-log.json", JSON.stringify({ checks, log }, null, 1));
m.close();
