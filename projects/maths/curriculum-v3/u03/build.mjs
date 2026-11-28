// u03 (v3): Partial derivatives and the gradient. make_lesson topic "Partial derivatives and the gradient", audience "university". MCP tool calls only.
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
const dir = join(root, "projects/maths/curriculum-v3/u03");
const final = process.argv[2] === "final";
const m = await connect();
const log = [];
const call = async (name, args = {}) => { const r = await m.call(name, args); log.push({ name, args, r: typeof r === "string" ? r.slice(0, 600) : r }); return r; };
const short = (r) => (typeof r === "string" ? r : JSON.stringify(r)).slice(0, 1800);
await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Partial derivatives and the gradient", audience: "university" } });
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
const eqv = (r) => /equivalent|true/i.test(JSON.stringify(r)) && !/not equivalent|differ|false/i.test(JSON.stringify(r));
await chk("f_x = 2x", { op: "derivative", expr: "x^2+2*y^2", var: "x" }, (r) => has(r, "2") && has(r, "x") && !has(r, "y"));
await chk("f_y = 4y", { op: "derivative", expr: "x^2+2*y^2", var: "y" }, (r) => has(r, "4") && has(r, "y") && !has(r, "x"));
await chk("f_x(1,1) = 2", { op: "evaluate", expr: "2*x", vars: { x: 1 } }, (r) => Math.abs(num(r) - 2) < 1e-9);
await chk("f_y(1,1) = 4", { op: "evaluate", expr: "4*y", vars: { y: 1 } }, (r) => Math.abs(num(r) - 4) < 1e-9);
await chk("f(1,1) = 3", { op: "evaluate", expr: "x^2+2*y^2", vars: { x: 1, y: 1 } }, (r) => Math.abs(num(r) - 3) < 1e-9);
await chk("moving point stays on f=3", { op: "equivalent", expr: "(sqrt(3)*cos(th))^2+2*(sqrt(3/2)*sin(th))^2", other: "3" }, eqv);
await chk("tangent (-2,1): 2(-2)+4(1) = 0", { op: "evaluate", expr: "2*(-2)+4*1" }, (r) => Math.abs(num(r)) < 1e-9);
await chk("grad . tangent = 0 all along the contour", { op: "equivalent", expr: "2*(sqrt(3)*cos(th))*(-sqrt(3)*sin(th)) + 4*(sqrt(3/2)*sin(th))*(sqrt(3/2)*cos(th))", other: "0" }, eqv);
await chk("|grad f(P)| = sqrt(20)", { op: "evaluate", expr: "sqrt(2^2+4^2)" }, (r) => Math.abs(num(r) - Math.sqrt(20)) < 1e-9);

await call("scene_new", { title: "Partial derivatives and the gradient", aspect: "16:9" });
await call("scene_settings", { audience: "university" });
await call("var_add", { name: "th", value: 0.9553 });
const HEX = { fx: "#58c4dd", fy: "#83e377", g: "#ffd166", t: "#ff8a65", cont: "#8a93a3", muted: "#c9ced6" };
const RX = 1010;
await call("layout_axes", { id: "ax", x_range: [-3.6, 3.6, 1], y_range: [-3.3, 3.3, 1], rect: [20, 30, 700, 640], tick_format: "int" });
await call("graph_contour", { id: "ct", axes: "ax", f: "x^2+2*y^2", levels: [1, 3, 6, 9], labels: false, style: { color: HEX.cont, width: 3 } });
await call("graph_implicit", { id: "cP", axes: "ax", eq: "x^2+2*y^2 = 3", style: { color: "#ffffff", width: 4 } });
const PX = "1.7321*cos(th)", PY = "1.2247*sin(th)";
await call("shape_point", { id: "P", space: "ax", at: [PX, PY], radius: 10, style: { color: "#ffffff" } });
await call("shape_arrow", { id: "gm", space: "ax", from: [PX, PY], to: ["2.598*cos(th)", "2.4495*sin(th)"], style: { color: HEX.g, width: 8 } });
await call("shape_segment", { id: "tan", space: "ax", from: ["1.7321*cos(th)+2.598*sin(th)", "1.2247*sin(th)-1.837*cos(th)"], to: ["1.7321*cos(th)-2.598*sin(th)", "1.2247*sin(th)+1.837*cos(th)"], style: { color: HEX.t, width: 4, dash: [10, 8] } });
const K = 0.25;
await call("shape_arrow", { id: "ax1", space: "ax", from: [1, 1], to: [1 + K * 2, 1], style: { color: HEX.fx, width: 7 } });
await call("shape_arrow", { id: "ay1", space: "ax", from: [1, 1], to: [1, 1 + K * 4], style: { color: HEX.fy, width: 7 } });
await call("text_math", { id: "Pl", tex: "P", at: [495, 290], size: 40 });
const gl = [];
const pts = [[3, 2.4], [3, 4.0], [3, 5.5], [6, 0.5], [6, 2.0], [6, 3.9], [6, 5.2], [9, 0.3], [9, 2.5], [9, 3.7], [9, 5.9], [1, 0.8], [1, 3.9], [3, 0.2], [3, 3.2]];
const KK = 0.2;
for (let i = 0; i < pts.length; i++) {
  const [cc, s] = pts[i];
  const x = Math.sqrt(cc) * Math.cos(s), y = Math.sqrt(cc / 2) * Math.sin(s);
  await call("shape_arrow", { id: `ga${i}`, space: "ax", from: [x, y], to: [x + KK * 2 * x, y + KK * 4 * y], style: { color: HEX.g, width: 5 } });
  await call("shape_point", { id: `gp${i}`, space: "ax", at: [x, y], radius: 5, style: { color: "#ffffff" } });
  gl.push(`gp${i}`, `ga${i}`);
}
await call("text_math", { id: "ttl", tex: "\\text{Partial derivatives \\& the gradient}", at: [RX, 60], size: 36 });
await call("text_math", { id: "fdef", tex: "f(x,y)=x^2+2y^2", at: [RX, 180], size: 52 });
await call("text_math", { id: "p1", tex: `\\color{${HEX.fx}}{\\frac{\\partial f}{\\partial x}}=2x`, at: [RX, 330], size: 56 });
await call("text_math", { id: "p2", tex: `\\color{${HEX.fy}}{\\frac{\\partial f}{\\partial y}}=4y`, at: [RX, 470], size: 56 });
await call("text_math", { id: "pv1", tex: `\\color{${HEX.fx}}{\\frac{\\partial f}{\\partial x}}(P)=2`, at: [RX, 330], size: 52 });
await call("text_math", { id: "pv2", tex: `\\color{${HEX.fy}}{\\frac{\\partial f}{\\partial y}}(P)=4`, at: [RX, 460], size: 52 });
await call("text_math", { id: "gr", tex: `\\color{${HEX.g}}{\\nabla f}(P)=(\\color{${HEX.fx}}{2},\\ \\color{${HEX.fy}}{4})`, at: [RX, 590], size: 52 });
await call("text_math", { id: "dot", tex: `\\color{${HEX.g}}{\\nabla f}\\cdot\\color{${HEX.t}}{\\mathbf{t}}=2(-2)+4(1)=0`, at: [RX, 360], size: 40 });
await call("text_math", { id: "perp", tex: `\\color{${HEX.g}}{\\nabla f}\\perp\\text{contour}`, at: [RX, 500], size: 56 });
await call("text_math", { id: "recap", tex: `\\nabla f=\\left(\\frac{\\partial f}{\\partial x},\\ \\frac{\\partial f}{\\partial y}\\right)`, at: [RX, 360], size: 50 });
await call("text_math", { id: "recap2", tex: "\\text{points uphill,}\\ \\perp\\ \\text{contours}", at: [RX, 500], size: 40, color: "good" });

const fi = (target, duration) => ({ tool: "anim_fade_in", args: { target, ...(duration !== undefined && { duration }) } });
const fo = (target) => ({ tool: "anim_fade_out", args: { target } });
const wr = (target) => ({ tool: "anim_write", args: { target } });
const tw = (to, duration, at) => ({ tool: "anim_tween_var", args: { var: "th", to, duration }, ...(at !== undefined && { at }) });
const pulse = (target) => ({ tool: "anim_pulse", args: { target } });
const pre = await call("lint_scene");
const later = new Set(["p1", "p2", "pv1", "pv2", "gr", "dot", "perp", "recap", "recap2", "ax1", "ay1", "Pl", "tan", ...gl]);
const base = [...new Set((pre.data?.issues ?? []).filter((i) => i.code === "never_revealed").flatMap((i) => i.ids))].filter((i) => !later.has(i));
console.log("base ids:", base.length);
const f0 = base.map((target) => ({ tool: "anim_fade_in", args: { target, duration: 0 }, at: 0 }));
const beats = [
  { caption: "Contours join points of equal height. Standing at $P$, which way is uphill?", title: false, steps: [...f0, tw(2.3, 3, 0.5), tw(0.9553, 3, 3.5)] },
  { caption: "A partial derivative moves one variable and holds the other fixed.", title: false, steps: [wr("p1"), fi("Pl"), fi("ax1"), wr("p2"), fi("ay1")] },
  { caption: "At $P$: slope $2$ along $x$, slope $4$ along $y$. Together they give the gradient.", title: false, steps: [fo("p1"), fo("p2"), wr("pv1"), wr("pv2"), pulse("gm"), wr("gr")] },
  { caption: "Slide $P$ round the contour: the gradient arrow stays perpendicular to it.", title: false, steps: [fo("Pl"), fo("pv1"), fo("pv2"), fo("gr"), fo("ax1"), fo("ay1"), fi("tan"), tw(4.2, 5, 1), tw(0.9553, 3, 6)] },
  { caption: "Gradient arrows at many points: always across the contours, never along them.", title: false, steps: [...gl.map((n) => fi(n)), tw(4.0, 3.5, 3), tw(0.9553, 2.5, 6.5), pulse("gm")] },
  { caption: "Check: the dot product with the tangent $\\mathbf{t}=(-2,1)$ is zero.", title: false, steps: [wr("dot"), wr("perp")] },
  { caption: "The gradient collects the partial derivatives and points straight uphill.", title: false, steps: [fo("dot"), fo("perp"), wr("recap"), wr("recap2"), tw(3.4, 4, 1), tw(0.9553, 3, 5)] },
];
console.log("storyboard:", short(await call("lesson_storyboard", { title: "Partial derivatives and the gradient", beats, append: true, title_card: false, recap: false, show_titles: false, pace: 1 })));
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
  console.log("save:", short(await call("scene_save", { path: "projects/maths/curriculum-v3/u03/scene.json" })));
  console.log("export:", short(await call("export_video", { preset: "720p", path: "exports/curriculum-v3/u03.mp4" })));
}
writeFileSync("/tmp/u03v3-log.json", JSON.stringify({ checks, log }, null, 1));
m.close();
