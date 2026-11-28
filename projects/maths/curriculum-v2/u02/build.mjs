// u02 (v2): Eigenvectors and eigenvalues. MCP tool calls only.
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = join(root, "projects/maths/curriculum-v2/u02");
const final = process.argv[2] === "final";
const m = await connect();
const log = [];
const call = async (name, args = {}) => {
  const r = await m.call(name, args);
  log.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : r });
  return r;
};
const short = (r) => (typeof r === "string" ? r : JSON.stringify(r)).slice(0, 1800);

await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Eigenvectors and eigenvalues", audience: "university" } });
await m.request("resources/read", { uri: "prayog://catalog" });
await m.request("resources/read", { uri: "prayog://style-guide" });
await call("toolsets_list");
await call("toolsets_enable", { names: ["lesson", "object", "style", "text", "anim", "graph", "math", "output", "shape", "layout"] }).catch((e) => console.log("enable:", String(e).slice(0, 200)));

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
await chk("A v1 = (3*1+1*0, 0*1+2*0) = 3 v1: x entry 3", { op: "evaluate", expr: "3*1 + 1*0" }, (r) => Math.abs(num(r) - 3) < 1e-9);
await chk("A v2, v2=(1,-1): x entry 3-1 = 2", { op: "evaluate", expr: "3*1 + 1*(-1)" }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("A v2 y entry 2*(-1) = -2", { op: "evaluate", expr: "0*1 + 2*(-1)" }, (r) => Math.abs(num(r) + 2) < 1e-9);
await chk("A w, w=(0,1): x entry 1 (off the y-axis)", { op: "evaluate", expr: "3*0 + 1*1" }, (r) => Math.abs(num(r) - 1) < 1e-9);
await chk("det(A - l I) expands to l^2 - 5 l + 6", { op: "expand", expr: "(3-l)*(2-l)" }, (r) => has(r, "l^2") && has(r, "5") && has(r, "6"));
await chk("char poly roots 2 and 3", { op: "solve", expr: "(3-l)*(2-l) = 0", var: "l" }, (r) => has(r, "2") && has(r, "3"));
await chk("trace 3+2 = 5", { op: "evaluate", expr: "3+2" }, (r) => Math.abs(num(r) - 5) < 1e-9);
await chk("det 3*2-1*0 = 6", { op: "evaluate", expr: "3*2 - 1*0" }, (r) => Math.abs(num(r) - 6) < 1e-9);
await chk("v1(t) = (1+2t, 0) at t=1 is (3,0)", { op: "evaluate", expr: "1+2*t", vars: { t: 1 } }, (r) => Math.abs(num(r) - 3) < 1e-9);
await chk("v2(t) x=1+t equals (1+2t)*1+t*(-1)", { op: "equivalent", expr: "(1+2*t)*1 + t*(-1)", other: "1+t" }, (r) => /equivalent/.test(JSON.stringify(r)) && !/not equivalent|differ/.test(JSON.stringify(r)));

// --- scene ---
await call("scene_new", { title: "Eigenvectors and eigenvalues", aspect: "16:9" });
await call("scene_settings", { audience: "university" });
await call("var_add", { name: "t", value: 0 });

const HEX = { v1: "#58c4dd", v2: "#83e377", w: "#ff8a65", lam: "#ffd166" };
const RX = 930;
await call("layout_axes", { id: "ax", x_range: [-4.5, 4.5, 1], y_range: [-4.5, 4.5, 1], rect: [50, 95, 540, 540], tick_format: "int" });
await call("grid_transform", { id: "gt", axes: "ax", matrix: [[3, 1], [0, 2]], t: "t", range: 2 });
await call("shape_segment", { id: "L1", space: "ax", from: [-4.3, 0], to: [4.3, 0], style: { color: HEX.v1, width: 2, dash: [10, 8] } });
await call("shape_segment", { id: "L2", space: "ax", from: [-4.3, 4.3], to: [4.3, -4.3], style: { color: HEX.v2, width: 2, dash: [10, 8] } });
await call("shape_segment", { id: "L3", space: "ax", from: [0, -4.3], to: [0, 4.3], style: { color: HEX.w, width: 2, dash: [10, 8] } });
await call("shape_arrow", { id: "a1", space: "ax", from: [0, 0], to: ["1+2*t", 0], style: { color: HEX.v1, width: 6 } });
await call("shape_arrow", { id: "a2", space: "ax", from: [0, 0], to: ["1+t", "-(1+t)"], style: { color: HEX.v2, width: 6 } });
await call("shape_arrow", { id: "a3", space: "ax", from: [0, 0], to: ["t", "1+t"], style: { color: HEX.w, width: 6 } });

await call("text_math", { id: "q", tex: "A=\\begin{pmatrix}3&1\\\\0&2\\end{pmatrix}\\qquad \\mathbf{x}\\mapsto A\\mathbf{x}", at: [640, 330], size: 64 });
await call("text_math", { id: "mat", tex: "A=\\begin{pmatrix}3&1\\\\0&2\\end{pmatrix}", at: [RX, 170], size: 58 });
await call("text_math", { id: "e1", tex: `\\color{${HEX.v1}}{A\\mathbf{v}_1}=\\color{${HEX.lam}}{3}\\,\\color{${HEX.v1}}{\\mathbf{v}_1}`, at: [RX, 300], size: 54 });
await call("text_math", { id: "e2", tex: `\\color{${HEX.v2}}{A\\mathbf{v}_2}=\\color{${HEX.lam}}{2}\\,\\color{${HEX.v2}}{\\mathbf{v}_2}`, at: [RX, 400], size: 54 });
await call("text_math", { id: "e3", tex: `\\color{${HEX.w}}{A\\mathbf{w}}\\neq\\lambda\\,\\color{${HEX.w}}{\\mathbf{w}}`, at: [RX, 500], size: 54 });
await call("text_math", { id: "def", tex: `A\\mathbf{v}=\\color{${HEX.lam}}{\\lambda}\\,\\mathbf{v}\\quad(\\mathbf{v}\\neq\\mathbf{0})`, at: [RX, 300], size: 54 });
await call("text_math", { id: "cp", tex: "\\det(A-\\lambda I)=(3-\\lambda)(2-\\lambda)=0", at: [RX, 400], size: 42 });
await call("text_math", { id: "cp2", tex: `\\lambda=\\color{${HEX.lam}}{3},\\ \\color{${HEX.lam}}{2}`, at: [RX, 500], size: 54 });
await call("text_math", { id: "r1", tex: "\\text{eigenvector: }A\\mathbf{v}=\\lambda\\mathbf{v}\\;\\Rightarrow\\;\\mathbf{v}\\text{ stays on its span}", at: [640, 260], size: 44, color: "good" });
await call("text_math", { id: "r2", tex: "\\det(A-\\lambda I)=0\\;\\Rightarrow\\;\\text{eigenvalues }\\lambda", at: [640, 430], size: 52 });

const fi = (target) => ({ tool: "anim_fade_in", args: { target } });
const fo = (target) => ({ tool: "anim_fade_out", args: { target } });
const wr = (target) => ({ tool: "anim_write", args: { target } });
const all = ["ax", "gt", "L1", "L2", "L3", "a1", "a2", "a3", "mat", "def", "cp", "cp2"];
const beats = [
  { caption: "A matrix $A$ turns vectors. Are there special ones it only stretches?", title: false, steps: [wr("q")] },
  { caption: "Three vectors sit on the plane, each with the line it spans, shown dashed.", title: false,
    steps: [fo("q"), fi("ax"), fi("gt"), fi("L1"), fi("L2"), fi("L3"), fi("a1"), fi("a2"), fi("a3"), wr("mat")] },
  { caption: "Now apply $A$ to every point and watch what happens to each vector.", title: false,
    steps: [{ tool: "anim_tween_var", args: { var: "t", to: 1, duration: 4 } }] },
  { caption: "The blue and green vectors stay on their lines and are only stretched. The orange one is turned off its line.", title: false,
    steps: [wr("e1"), wr("e2"), wr("e3")] },
  { caption: "Such a vector is an eigenvector: $A\\mathbf{v}=\\lambda\\mathbf{v}$. The stretch factor $\\lambda$ is its eigenvalue.", title: false,
    steps: [fo("e1"), fo("e2"), fo("e3"), wr("def")] },
  { caption: "To find $\\lambda$, solve $\\det(A-\\lambda I)=0$. Here that gives $3$ and $2$.", title: false,
    steps: [wr("cp"), wr("cp2")] },
  { caption: "Eigenvectors are the directions a matrix does not turn, and eigenvalues say how much it stretches them.", title: false,
    steps: [...all.map(fo), { ...wr("r1"), at: 1.0 }, { ...wr("r2"), at: 3.0 }] },
];
console.log("storyboard:", short(await call("lesson_storyboard", { title: "Eigenvectors and eigenvalues", beats, append: true, title_card: true, recap: false, show_titles: false, pace: 1 })));
console.log("lint0:", short(await call("lint_scene")));
console.log("autofix:", short(await call("lesson_autofix")));
console.log("retime:", short(await call("lesson_retime", { chars_per_sec: 15 })));
console.log("lint1:", short(await call("lint_scene")));
console.log("summary:", short(await call("scene_summary")).slice(0, 400));

const sheet = await m.raw("render_contact_sheet", { frames: 24, width: 2400 });
const img = sheet.content.find((c) => c.type === "image");
if (img) writeFileSync(join(dir, "contact-sheet.png"), Buffer.from(img.data, "base64"));
else console.log("sheet:", m.text(sheet).slice(0, 500));
if (final) {
  console.log("save:", short(await call("scene_save", { path: "projects/maths/curriculum-v2/u02/scene.json" })));
  console.log("export:", short(await call("export_video", { preset: "720p", path: "exports/curriculum-v2/u02.mp4" })));
}
writeFileSync("/tmp/u02v2-log.json", JSON.stringify({ checks, log }, null, 1));
m.close();
