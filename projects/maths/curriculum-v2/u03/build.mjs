// u03 (v2): Partial derivatives and the gradient. MCP tool calls only.
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = join(root, "projects/maths/curriculum-v2/u03");
const final = process.argv[2] === "final";
const m = await connect();
const log = [];
const call = async (name, args = {}) => {
  const r = await m.call(name, args);
  log.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : r });
  return r;
};
const short = (r) => (typeof r === "string" ? r : JSON.stringify(r)).slice(0, 1800);

await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Partial derivatives and the gradient", audience: "university" } });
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
const eqv = (r) => /equivalent|true/i.test(JSON.stringify(r)) && !/not equivalent|differ|false/i.test(JSON.stringify(r));
await chk("f_x = 2x", { op: "derivative", expr: "x^2+2*y^2", var: "x" }, (r) => has(r, "2") && has(r, "x") && !has(r, "y"));
await chk("f_y = 4y", { op: "derivative", expr: "x^2+2*y^2", var: "y" }, (r) => has(r, "4") && has(r, "y") && !has(r, "x"));
await chk("f_x(1,1) = 2", { op: "evaluate", expr: "2*x", vars: { x: 1 } }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("f_y(1,1) = 4", { op: "evaluate", expr: "4*y", vars: { y: 1 } }, (r) => Math.abs(num(r) - 4) < 1e-9);
await chk("f(1,1) = 3", { op: "evaluate", expr: "x^2+2*y^2", vars: { x: 1, y: 1 } }, (r) => Math.abs(num(r) - 3) < 1e-9);
await chk("contour f=3 at x=1: y^2=1 gives y=1,-1", { op: "solve", expr: "1+2*y^2 = 3", var: "y" }, (r) => has(r, "1") && has(r, "-1"));
await chk("tangent (-2,1): 2(-2)+4(1) = 0", { op: "evaluate", expr: "2*(-2)+4*1" }, (r) => Math.abs(num(r)) < 1e-9);
await chk("expand f(1+h,1) - f(1,1) = 2h + h^2", { op: "expand", expr: "(1+h)^2+2*1^2 - 3" }, (r) => has(r, "2") && has(r, "h^2"));
await chk("grad . tangent = 0 on every contour", { op: "equivalent", expr: "2*(sqrt(c)*cos(s))*(-sqrt(c)*sin(s)) + 4*(sqrt(c/2)*sin(s))*(sqrt(c/2)*cos(s))", other: "0" }, eqv);
await chk("|grad f(P)| = sqrt(20)", { op: "evaluate", expr: "sqrt(2^2+4^2)" }, (r) => Math.abs(num(r) - Math.sqrt(20)) < 1e-9);

// --- scene ---
await call("scene_new", { title: "Partial derivatives and the gradient", aspect: "16:9" });
await call("scene_settings", { audience: "university" });

const HEX = { fx: "#58c4dd", fy: "#83e377", g: "#ffd166", t: "#ff8a65", cont: "#8a93a3", muted: "#c9ced6" };
const RX = 940;
// equal scale: 70 px per unit in both directions
await call("layout_axes", { id: "ax", x_range: [-4, 4, 1], y_range: [-3.5, 3.5, 1], rect: [40, 118, 600, 525], tick_format: "int" });
await call("graph_contour", { id: "ct", axes: "ax", f: "x^2+2*y^2", levels: [1, 3, 6, 9], labels: false, style: { color: HEX.cont, width: 3 } });
await call("graph_implicit", { id: "cP", axes: "ax", eq: "x^2+2*y^2 = 3", style: { color: "#ffffff", width: 4 } });
await call("text_math", { id: "clab", tex: "\\text{contours } f=1,\\ 3,\\ 6,\\ 9", at: [340, 80], size: 32, color: HEX.muted });
await call("shape_point", { id: "P", space: "ax", at: [1, 1], radius: 9, style: { color: "#ffffff" } });
await call("text_math", { id: "Pl", tex: "P", at: [385, 340], size: 38 });
const K = 0.2;
await call("shape_arrow", { id: "ax1", space: "ax", from: [1, 1], to: [1 + K * 2, 1], style: { color: HEX.fx, width: 6 } });
await call("shape_arrow", { id: "ay1", space: "ax", from: [1, 1], to: [1, 1 + K * 4], style: { color: HEX.fy, width: 6 } });
await call("shape_arrow", { id: "g1", space: "ax", from: [1, 1], to: [1 + K * 2, 1 + K * 4], style: { color: HEX.g, width: 7 } });
const gl = [];
const pts = [[3, 2.4], [3, 4.0], [3, 5.5], [6, 0.5], [6, 2.0], [6, 3.9], [6, 5.2], [9, 0.3], [9, 2.5], [9, 3.7], [9, 5.9], [1, 0.8], [1, 3.9]];
for (let i = 0; i < pts.length; i++) {
  const [cc, s] = pts[i];
  const x = Math.sqrt(cc) * Math.cos(s), y = Math.sqrt(cc / 2) * Math.sin(s);
  await call("shape_arrow", { id: `ga${i}`, space: "ax", from: [x, y], to: [x + K * 2 * x, y + K * 4 * y], style: { color: HEX.g, width: 5 } });
  await call("shape_point", { id: `gp${i}`, space: "ax", at: [x, y], radius: 5, style: { color: "#ffffff" } });
  gl.push(`gp${i}`, `ga${i}`);
}
await call("shape_segment", { id: "tan", space: "ax", from: [2.6, 0.2], to: [-0.6, 1.8], style: { color: HEX.t, width: 4, dash: [10, 8] } });
await call("shape_right_angle", { id: "ra", space: "ax", at: [1, 1], dir1: [2, 4], dir2: [-2, 1], size: 22, style: { color: "#ffffff", width: 3 } });

await call("text_math", { id: "q", tex: "f(x,y)=x^2+2y^2", at: [640, 330], size: 72 });
await call("text_math", { id: "fdef", tex: "f(x,y)=x^2+2y^2", at: [RX, 130], size: 54 });
await call("text_math", { id: "p1", tex: `\\color{${HEX.fx}}{\\frac{\\partial f}{\\partial x}}=2x`, at: [RX, 270], size: 56 });
await call("text_math", { id: "p2", tex: `\\color{${HEX.fy}}{\\frac{\\partial f}{\\partial y}}=4y`, at: [RX, 400], size: 56 });
await call("text_math", { id: "pv1", tex: `\\color{${HEX.fx}}{\\frac{\\partial f}{\\partial x}}(P)=2`, at: [RX, 270], size: 56 });
await call("text_math", { id: "pv2", tex: `\\color{${HEX.fy}}{\\frac{\\partial f}{\\partial y}}(P)=4`, at: [RX, 400], size: 56 });
await call("text_math", { id: "gr", tex: `\\color{${HEX.g}}{\\nabla f}(P)=(\\color{${HEX.fx}}{2},\\ \\color{${HEX.fy}}{4})`, at: [RX, 540], size: 56 });
await call("text_math", { id: "dot", tex: `\\color{${HEX.g}}{\\nabla f}\\cdot\\color{${HEX.t}}{\\mathbf{t}}=2(-2)+4(1)=0`, at: [RX, 300], size: 46 });
await call("text_math", { id: "perp", tex: `\\color{${HEX.g}}{\\nabla f}\\perp\\text{contour}`, at: [RX, 450], size: 60 });
await call("text_math", { id: "recap", tex: `\\nabla f=\\left(\\frac{\\partial f}{\\partial x},\\ \\frac{\\partial f}{\\partial y}\\right)`, at: [RX, 300], size: 54 });
await call("text_math", { id: "recap2", tex: "\\text{points uphill,}\\ \\perp\\ \\text{contours}", at: [RX, 450], size: 46, color: "good" });

const fi = (target, at) => ({ tool: "anim_fade_in", args: { target }, ...(at !== undefined && { at }) });
const fo = (target, at) => ({ tool: "anim_fade_out", args: { target }, ...(at !== undefined && { at }) });
const wr = (target, at) => ({ tool: "anim_write", args: { target }, ...(at !== undefined && { at }) });
const dr = (target, at) => ({ tool: "anim_draw", args: { target }, ...(at !== undefined && { at }) });
const beats = [
  { caption: "A surface $z=f(x,y)$ has a contour map. Which way is uphill?", title: false, steps: [wr("q")] },
  { caption: "Slice the surface at constant heights: the level curves form a contour map.", title: false,
    steps: [fo("q"), fi("ax"), dr("ct"), fi("clab"), wr("fdef")] },
  { caption: "A partial derivative changes one variable and holds the other fixed.", title: false, steps: [wr("p1"), wr("p2", 1.5)] },
  { caption: "At $P$ the slopes are $2$ along $x$ and $4$ along $y$. Together they make the gradient.", title: false,
    steps: [fi("P"), fi("Pl"), fi("cP"), fo("p1"), fo("p2"), wr("pv1", 1.0), wr("pv2", 1.0), fi("ax1", 1.8), fi("ay1", 2.4), fi("g1", 3.2), wr("gr", 3.4)] },
  { caption: "Draw the gradient at many points: every arrow stands perpendicular to its contour.", title: false,
    steps: [fo("ax1"), fo("ay1"), fo("pv1"), fo("pv2"), fo("gr"), fi("tan", 0.8), fi("ra", 1.2), ...gl.map((n, i) => fi(n, 1.6 + Math.floor(i / 2) * 0.2))] },
  { caption: "Check: the dot product with the tangent direction $\\mathbf{t}=(-2,1)$ is zero.", title: false, steps: [wr("dot"), wr("perp", 2.5)] },
  { caption: "The gradient collects the partial derivatives and points straight uphill, across the contours.", title: false,
    steps: [fo("dot"), fo("perp"), fo("tan"), fo("ra"), wr("recap", 1.0), wr("recap2", 3.0)] },
];
console.log("storyboard:", short(await call("lesson_storyboard", { title: "Partial derivatives and the gradient", beats, append: true, title_card: true, recap: false, show_titles: false, pace: 1 })));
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
  console.log("save:", short(await call("scene_save", { path: "projects/maths/curriculum-v2/u03/scene.json" })));
  console.log("export:", short(await call("export_video", { preset: "720p", path: "exports/curriculum-v2/u03.mp4" })));
}
writeFileSync("/tmp/u03v2-log.json", JSON.stringify({ checks, log }, null, 1));
m.close();
