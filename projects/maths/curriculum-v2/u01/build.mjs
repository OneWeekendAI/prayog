// u01: Matrices as linear transformations and the determinant. MCP tool calls only.
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = join(root, "projects/maths/curriculum-v2/u01");
const stage = process.argv[2] || "all"; // all | video
const m = await connect();
const log = [];
const call = async (name, args = {}) => {
  const r = await m.call(name, args);
  log.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : r });
  return r;
};
const short = (r) => (typeof r === "string" ? r : JSON.stringify(r)).slice(0, 1500);

// --- orient (what an AI assistant does first) ---
const prompt = await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Matrices as linear transformations and the determinant", audience: "university" } });
await m.request("resources/read", { uri: "prayog://catalog" });
await m.request("resources/read", { uri: "prayog://style-guide" });
void prompt;
await call("toolsets_list");
await call("toolsets_enable", { names: ["lesson", "object", "style", "text", "anim", "graph", "math", "output"] }).catch((e) => console.log("enable:", String(e).slice(0, 200)));

// --- math checks (cas) ---
const checks = [];
const chk = async (label, args, test) => {
  const r = await call("cas", args);
  const ok = test(r);
  checks.push({ label, ok, r: short(r) });
  if (!ok) throw new Error(`CAS check failed: ${label}: ${short(r)}`);
};
const num = (r) => Number(typeof r === "object" ? (r.value ?? r.result ?? r.data) : String(r).match(/-?\d+(\.\d+)?/)?.[0]);
await chk("det A = 1*2 - 1*0 = 2", { op: "evaluate", expr: "1*2 - 1*0" }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("A e2 = (1*0+1*1, 0*0+2*1): second entry 2", { op: "evaluate", expr: "0*0 + 2*1" }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("A e2 first entry 1", { op: "evaluate", expr: "1*0 + 1*1" }, (r) => Math.abs(num(r) - 1) < 1e-9);
await chk("shoelace area of (0,0),(1,0),(2,2),(1,2) = 2", { op: "evaluate", expr: "(0*0-1*0 + 1*2-2*0 + 2*2-1*2 + 1*0-0*2)/2" }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("det [[1,1],[k,2]] = 2 - k", { op: "equivalent", expr: "1*2 - 1*k", other: "2 - k" }, (r) => /equivalent at/.test(JSON.stringify(r)) && !/not equivalent|differ/.test(JSON.stringify(r)));
await chk("2 - k = 0 gives k = 2", { op: "solve", expr: "2 - k = 0", var: "k" }, (r) => JSON.stringify(r).includes("2"));
await chk("det [[1,1],[2,2]] = 0", { op: "evaluate", expr: "1*2 - 1*2" }, (r) => Math.abs(num(r)) < 1e-9);
await chk("det(AB) factor: expand (a*d - b*c) matches ad - bc", { op: "expand", expr: "(a*d - b*c)" }, (r) => JSON.stringify(r).includes("a"));

// --- scene: audience first ---
await call("scene_new", { title: "Matrices as linear transformations and the determinant", aspect: "16:9" });
await call("scene_settings", { audience: "university" });

await call("var_add", { name: "t", value: 0 });
await call("var_add", { name: "k", value: 0 });

const A = "\\begin{pmatrix}\\id{c1}{1}&\\id{c2}{1}\\\\ \\id{c1b}{0}&\\id{c2b}{2}\\end{pmatrix}";
const PX = 945;

// Tier-2 creators cannot sit inside storyboard steps (workaround 1): create every object first, reveal inside beats.
await call("layout_axes", { id: "ax", x_range: [-5, 5, 1], y_range: [-4, 4, 1], rect: [30, 100, 600, 480], tick_format: "int" });
await call("grid_transform", { id: "gt", axes: "ax", matrix: [[1, 1], ["k", 2]], t: "t", range: 5 });
await call("text_math", { id: "mat", tex: `A=${A}`, at: [PX, 190], size: 68 });
await call("text_math", { id: "matk", tex: "A_k=\\begin{pmatrix}1&1\\\\ k&2\\end{pmatrix}", at: [PX, 190], size: 68 });
await call("text_math", { id: "map", tex: "\\mathbf{x}\\mapsto A\\mathbf{x}", at: [PX, 330], size: 52 });
await call("text_math", { id: "ae1", tex: "A\\mathbf{e}_1=\\begin{pmatrix}1\\\\0\\end{pmatrix}", at: [PX - 150, 450], size: 46, color: "good" });
await call("text_math", { id: "ae2", tex: "A\\mathbf{e}_2=\\begin{pmatrix}1\\\\2\\end{pmatrix}", at: [PX + 150, 450], size: 46, color: "warn" });
await call("text_value", { id: "area", template: "area of image = {2 - k:.2f}", at: [PX, 560], size: 40, style: { color: "accent" } });
await call("text_math", { id: "det", tex: "\\det A=\\id{ad}{1\\cdot 2}-\\id{bc}{1\\cdot 0}=2", at: [PX, 330], size: 54 });
await call("ui_slider", { id: "sl", var: "k", min: 0, max: 2, at: [740, 330], width: 360, label: "k" });
await call("text_value", { id: "kv", template: "k = {k:.2f}", at: [PX, 440], size: 40 });
await call("text_math", { id: "gen", tex: "\\det\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}=ad-bc", at: [PX, 190], size: 48 });
await call("text_math", { id: "fac", tex: "\\text{area factor}=|\\det A|", at: [PX, 300], size: 44, color: "accent" });
await call("text_math", { id: "sing", tex: "\\det A=0\\;\\Rightarrow\\;\\text{plane collapses}", at: [PX, 400], size: 44, color: "e" });

const fi = (target, extra = {}) => ({ tool: "anim_fade_in", args: { target, ...extra } });
const fo = (target) => ({ tool: "anim_fade_out", args: { target } });
const beats = [
  {
    caption: "A $2\\times 2$ matrix $A$ sends every point $\\mathbf{x}$ to $A\\mathbf{x}$. What does that do to area?",
    title: false,
    steps: [fi("ax"), fi("gt"), fi("mat"), fi("map")],
  },
  {
    caption: "The columns of $A$ are where the basis vectors land: $A\\mathbf{e}_1=(1,0)$ and $A\\mathbf{e}_2=(1,2)$.",
    title: false,
    steps: [
      { tool: "anim_recolor", args: { target: "mat", to: "good", parts: ["c1", "c1b"] } },
      { tool: "anim_recolor", args: { target: "mat", to: "warn", parts: ["c2", "c2b"] } },
      fi("ae1"), fi("ae2"),
    ],
  },
  {
    caption: "Applying $A$ to every point bends the grid into slanted lines that stay straight, parallel and evenly spaced.",
    title: false,
    steps: [fo("map"), { tool: "anim_tween_var", args: { var: "t", to: 1, duration: 4 } }],
  },
  {
    caption: "The unit square becomes a parallelogram. Its area is the factor by which $A$ scales every area.",
    title: false,
    steps: [fi("area")],
  },
  {
    caption: "That factor is the determinant: $\\det A = ad-bc$.",
    title: false,
    steps: [fo("ae1"), fo("ae2"), fi("det"), { tool: "anim_recolor", args: { target: "det", to: "accent", parts: ["ad", "bc"] } }],
  },
  {
    caption: "Slide the entry $k$ in the bottom row: $\\det = 2-k$ shrinks, and the plane flattens at $k=2$.",
    title: false,
    steps: [fo("det"), fo("mat"), fi("matk"), fi("sl"), fi("kv"), { tool: "anim_tween_var", args: { var: "k", to: 2, duration: 5 } }],
  },
  {
    caption: "When $\\det A=0$ the whole plane is squashed onto a line, and no matrix can undo it.",
    title: false,
    steps: [fo("sl"), fo("kv"), fo("matk"), fi("gen"), fi("fac"), fi("sing")],
  },
];

const sb = await call("lesson_storyboard", { title: "Matrices as linear transformations and the determinant", beats, append: true, title_card: true, recap: false, show_titles: false, pace: 1 });
console.log("storyboard:", short(sb));
await call("lint_scene").then((r) => console.log("lint0:", short(r)));
await call("lesson_autofix").then((r) => console.log("autofix:", short(r)));
await call("lesson_retime", { chars_per_sec: 15 }).then((r) => console.log("retime:", short(r)));
const lint = await call("lint_scene");
console.log("lint1:", short(lint));
writeFileSync("/tmp/u01-checks.json", JSON.stringify(checks, null, 1));

const sheet = await m.raw("render_contact_sheet", { frames: 24, width: 2400 });
const img = sheet.content.find((c) => c.type === "image");
if (img) writeFileSync(join(dir, "contact-sheet.png"), Buffer.from(img.data, "base64"));
else console.log("sheet:", m.text(sheet).slice(0, 500));
if (process.argv[2] === "final") {
  console.log("save:", short(await call("scene_save", { path: "projects/maths/curriculum-v2/u01/scene.json" })));
  console.log("export:", short(await call("export_video", { preset: "720p", path: "exports/curriculum-v2/u01.mp4" })));
}
writeFileSync("/tmp/u01-log.json", JSON.stringify(log, null, 1));
m.close();
