import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { connect } from "../../taylor/mcp.mjs";
const here = dirname(fileURLToPath(import.meta.url));
const REL = "projects/maths/curriculum-v3/h07";
const c = await connect();
const log = [];
const call = async (n, a) => { const r = await c.call(n, a); log.push({ n, a: JSON.stringify(a).slice(0, 200) }); return r; };
const raw = async (n, a) => { const r = await c.raw(n, a); log.push({ n, a: JSON.stringify(a).slice(0, 200) }); return c.text(r); };
await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output", "linear"] });

// ---- CAS checks (cas has no `complex` op in this build: evaluate/expand with i) ----
const cas = [];
const ev = async (expr, vars) => parseFloat(await raw("cas", { op: "evaluate", expr, ...(vars ? { vars } : {}) }));
const chk = (name, ok, got) => { cas.push({ name, ok, got }); if (!ok) throw new Error("CAS fail " + name + " " + got); };
chk("i^2=-1", Math.abs(await ev("i^2") + 1) < 1e-9);
chk("|2+i|^2=5", Math.abs((await ev("abs(2+i)")) ** 2 - 5) < 1e-9);
chk("arg(2+i)=26.57deg", Math.abs((await ev("atan2(1,2)*180/pi")) - 26.565) < 1e-2);
chk("(2+i)i expand = i^2+2i", (await raw("cas", { op: "expand", expr: "(2+i)*i" })).replace(/\s/g, "") === "i^2+2*i");
chk("(2+i)i-(-1+2i)=0", Math.abs(await ev("abs((2+i)*i-(-1+2*i))")) < 1e-9);
chk("|(2+i)i|=sqrt5", Math.abs(await ev("abs((2+i)*i)") - Math.sqrt(5)) < 1e-9);
chk("|z e^{i5pi/6}|=sqrt5", Math.abs(await ev("abs((2+i)*exp(i*5*pi/6))") - Math.sqrt(5)) < 1e-9);
chk("e^{i pi}+1=0", Math.abs(await ev("abs(exp(i*pi)+1)")) < 1e-12);
chk("|e^{i t}|=1 at t=1.3", Math.abs(await ev("abs(exp(i*t))", { t: 1.3 }) - 1) < 1e-12);
chk("e^{ia}e^{ib}=e^{i(a+b)} 35+50deg", Math.abs(await ev("abs(exp(i*35*pi/180)*exp(i*50*pi/180)-exp(i*85*pi/180))")) < 1e-12);
chk("cos^2+sin^2=1", Math.abs(await ev("cos(t)^2+sin(t)^2", { t: 0.7 }) - 1) < 1e-12);
chk("sqrt(2^2+1^2)=sqrt5", Math.abs(await ev("sqrt(2^2+1^2)-sqrt(5)")) < 1e-12);

// ---- build ----
await call("scene_new", { audience: "higher" });
await call("scene_settings", { audience: "higher" });
const S = (tool, args, at = 0) => ({ tool, args, at });
const fo = (ids, at = 0) => ids.map((t) => S("anim_fade_out", { target: t, duration: 0.5 }, at));
const AXR = [20, 20, 650, 650];
const RX = 975;
const m = (id, tex, y, size = 48, extra = {}) => S("text_math", { id, tex, at: [RX, y], size, ...extra });
const wr = (t, d = 1.2, at = 0) => S("anim_write", { target: t, duration: d }, at);
const al = 35 * Math.PI / 180, be = 50 * Math.PI / 180;
const rot = (v) => [`2*cos(${v})-sin(${v})`, `2*sin(${v})+cos(${v})`];
const AX1 = { x_range: [-2.5, 2.5, 1], y_range: [-2.5, 2.5, 1], rect: AXR, tick_format: "int", tick_label_size: 26 };
const circ = (id) => S("graph_parametric", { id, on: "ax", x: "sqrt(5)*cos(s)", y: "sqrt(5)*sin(s)", s_range: [0, 6.2832], style: { color: "muted", dash: true, width: 2, opacity: 0.7 } });

const beats = [
  { caption: "What if numbers lived in a plane, and multiplying meant turning?",
    steps: [
      S("layout_axes", { id: "ax", ...AX1 }),
      S("var_add", { name: "ph0", value: 0 }),
      circ("circ"),
      S("shape_vector", { id: "z", components: [2, 1], space: "ax", style: { color: "accent", width: 7 } }),
      S("shape_vector", { id: "sp", components: rot("ph0"), space: "ax", style: { color: "warn", width: 6 } }),
      m("q1", "z=a+b\\,i", 200, 90, { color: "accent" }),
      ...["ax", "circ", "z", "sp", "q1"].map((t) => S("anim_fade_in", { target: t, duration: 0 }, 0)),
      m("q2", "i^2=-1", 350, 90), wr("q2", 1.0, 1.6),
      m("q3", "\\text{multiply}=\\text{turn}", 500, 56, { color: "warn" }), wr("q3", 1.2, 2.8),
      S("anim_tween_var", { var: "ph0", to: 2 * Math.PI, duration: 3.2 }, 1.0),
    ] },
  { caption: "A complex number $a+bi$ is a point in the plane: $a$ across, $b$ up.",
    steps: [
      ...fo(["sp", "q1", "q2", "q3", "circ"]),
      S("text_add", { id: "re", text: "Re", at: [1.5, -0.45], space: "ax", size: 32 }),
      S("text_add", { id: "im", text: "Im", at: [0.4, 2.3], space: "ax", size: 32 }),
      S("anim_fade_in", { target: "re" }, 0.4), S("anim_fade_in", { target: "im" }, 0.4),
      S("shape_segment", { id: "pj1", from: [2, 0], to: [2, 1], space: "ax", style: { color: "good", dash: true, width: 4 } }),
      S("shape_segment", { id: "pj2", from: [0, 1], to: [2, 1], space: "ax", style: { color: "a", dash: true, width: 4 } }),
      S("anim_draw", { target: "pj2", duration: 1 }, 0.8), S("anim_draw", { target: "pj1", duration: 1 }, 1.8),
      S("anim_pulse", { target: "z", duration: 1 }, 3.0),
      S("text_add", { id: "zl", text: "$z=2+i$", at: [0.6, 1.55], space: "ax", size: 38, style: { color: "accent" } }),
      S("anim_fade_in", { target: "zl" }, 1.0),
      m("f1", "z=\\color{a}{2}+\\color{good}{1}\\,i", 230, 84, { color: "accent" }), wr("f1", 1.4, 0.8),
      m("f1a", "\\color{a}{2}\\text{ across}", 370, 60), wr("f1a", 1.0, 1.0),
      m("f1b", "\\color{good}{1}\\text{ up}", 480, 60), wr("f1b", 1.0, 2.0),
    ] },
  { caption: "Length $|z|=\\sqrt5$ and angle $\\arg z\\approx26.6^\\circ$ describe the same point.",
    steps: [
      ...fo(["f1", "f1a", "f1b", "re", "pj1", "pj2"], 0),
      S("shape_segment", { id: "rl", from: [0, 0], to: [2, 1], space: "ax", style: { color: "warn", width: 8 } }),
      S("anim_draw", { target: "rl", duration: 1.8 }, 0.2),
      S("text_add", { id: "ln", text: "$\\sqrt5$", at: [1.55, 0.42], space: "ax", size: 40, style: { color: "warn" } }),
      S("anim_fade_in", { target: "ln" }, 1.2),
      m("f3", "|z|=\\sqrt{2^2+1^2}=\\sqrt5", 250, 54, { color: "warn" }), wr("f3", 1.6, 0.4),
      S("shape_angle_mark", { id: "am", at: [0, 0], from_angle: 0, to_angle: 26.565, radius: 110, space: "ax", style: { color: "d", width: 6 } }),
      S("anim_draw", { target: "am", duration: 1.6 }, 2.2),
      S("text_add", { id: "an", text: "$26.6^\\circ$", at: [0.95, 0.2], space: "ax", size: 34, style: { color: "d" } }),
      S("anim_fade_in", { target: "an" }, 3.2),
      m("f4", "\\arg z=\\arctan\\tfrac12\\approx26.6^\\circ", 430, 48, { color: "d" }), wr("f4", 1.6, 2.4),
      S("anim_pulse", { target: "z", duration: 1 }, 4.2),
    ] },
  { caption: "Multiply by $i$: the whole arrow turns $90^\\circ$, since $(2+i)\\,i=-1+2i$.",
    steps: [
      ...fo(["f3", "f4", "am", "rl", "zl", "ln", "an"]),
      S("var_add", { name: "phi", value: 0 }),
      circ("circ2"),
      S("anim_draw", { target: "circ2", duration: 0.8 }, 0.7),
      S("shape_vector", { id: "w", components: rot("phi"), space: "ax", style: { color: "warn", width: 7 } }),
      S("anim_draw", { target: "w", duration: 0.5 }, 0.6),
      m("g1", "z\\cdot i=2i+i^2=-1+2i", 230, 52, { color: "warn" }), wr("g1", 1.6, 0.8),
      S("anim_tween_var", { var: "phi", to: Math.PI / 2, duration: 2.5 }, 1.4),
      S("text_add", { id: "wl", text: "$iz$", at: [-1.5, 2.2], space: "ax", size: 40, style: { color: "warn" } }),
      S("anim_fade_in", { target: "wl" }, 3.9),
      m("g2", "|iz|=|z|=\\sqrt5", 370, 56), wr("g2", 1.2, 3.2),
      ...fo(["g1"], 4.0),
      m("g3", "\\arg(iz)=\\arg z+90^\\circ", 490, 52), wr("g3", 1.2, 4.4),
      S("anim_pulse", { target: "w", duration: 1 }, 5.0),
    ] },
  { caption: "Any $\\cos\\theta+i\\sin\\theta$ turns an arrow by $\\theta$ and keeps its length.",
    steps: [
      ...fo(["g2", "g3", "wl"]),
      m("h1", "w=\\cos\\theta+i\\sin\\theta", 230, 56), wr("h1", 1.5, 0.5),
      S("anim_tween_var", { var: "phi", to: 5 * Math.PI / 6, duration: 2.5 }, 0.6),
      m("h2", "\\arg(zw)=\\arg z+\\theta", 370, 54), wr("h2", 1.2, 2.0),
      S("text_value", { id: "turn", template: "turned {phi*180/pi:.0f}°", at: [RX, 520], size: 64, style: { color: "warn" } }),
      S("anim_fade_in", { target: "turn" }, 0.6),
      S("anim_pulse", { target: "turn", duration: 1 }, 3.2),
    ] },
  { caption: "On the unit circle the point at angle $\\theta$ is $e^{i\\theta}=\\cos\\theta+i\\sin\\theta$.",
    steps: [
      S("var_add", { name: "th", value: 0 }),
      S("layout_axes", { id: "ax2", x_range: [-1.5, 1.5, 0.5], y_range: [-1.5, 1.5, 0.5], rect: [50, 25, 640, 640], tick_format: "decimal", tick_label_size: 24 }),
      S("anim_fade_in", { target: "ax2", duration: 0.5 }, 0),
      ...fo(["h1", "h2", "turn", "ax", "re", "im", "z", "circ2", "w"], 0.2),
      S("graph_parametric", { id: "uc", on: "ax2", x: "cos(s)", y: "sin(s)", s_range: [0, 6.2832], style: { color: "d", width: 3, opacity: 0.6 } }),
      S("anim_draw", { target: "uc", duration: 0.8 }, 0.2),
      S("graph_parametric", { id: "tr", on: "ax2", x: "cos(s)", y: "sin(s)", s_range: [0, "th"], style: { color: "accent", width: 7 } }),
      S("shape_segment", { id: "cl", from: [0, 0], to: ["cos(th)", 0], space: "ax2", style: { color: "a", width: 9 } }),
      S("shape_segment", { id: "hd", from: ["cos(th)", "sin(th)"], to: [0, "sin(th)"], space: "ax2", style: { color: "warn", dash: true, width: 3 } }),
      S("shape_segment", { id: "vd", from: ["cos(th)", "sin(th)"], to: ["cos(th)", 0], space: "ax2", style: { color: "a", dash: true, width: 3 } }),
      S("shape_segment", { id: "sy", from: [0, 0], to: [0, "sin(th)"], space: "ax2", style: { color: "warn", width: 9 } }),
      S("shape_vector", { id: "ev", components: ["cos(th)", "sin(th)"], space: "ax2", style: { color: "accent", width: 7 } }),
      S("shape_point", { id: "ep", at: ["cos(th)", "sin(th)"], space: "ax2", radius: 10, style: { color: "accent" } }),
      ...["tr", "cl", "hd", "vd", "sy", "ev", "ep"].map((t) => S("anim_fade_in", { target: t, duration: 0.3 }, 0.8)),
      m("e1", "\\id{e}{e^{i\\theta}}=\\id{c}{\\cos\\theta}+i\\,\\id{s}{\\sin\\theta}", 200, 54, { node_colors: { e: "accent", c: "a", s: "warn" } }), wr("e1", 1.8, 1.2),
      S("text_value", { id: "rd", template: "cos θ = {cos(th):.2f}", at: [RX, 360], size: 52, style: { color: "a" } }),
      S("text_value", { id: "rd3", template: "sin θ = {sin(th):.2f}", at: [RX, 460], size: 52, style: { color: "warn" } }),
      S("text_value", { id: "rd2", template: "θ = {th:.2f} rad", at: [RX, 570], size: 52, style: { color: "accent" } }),
      ...["rd", "rd3", "rd2"].map((t) => S("anim_fade_in", { target: t }, 1.6)),
      S("anim_tween_var", { var: "th", to: 1.0, duration: 2.5 }, 1.8),
    ] },
  { caption: "Turn all the way to $\\theta=\\pi$: the point lands on $-1$, so $e^{i\\pi}+1=0$.",
    steps: [
      S("anim_tween_var", { var: "th", to: Math.PI, duration: 3.5 }, 0),
      ...fo(["e1"], 2.8),
      m("e3", "e^{i\\pi}+1=0", 200, 84, { color: "good" }), wr("e3", 1.5, 3.4),
      S("anim_pulse", { target: "ep", duration: 1 }, 3.4),
    ] },
  { caption: "Multiplying adds angles, just as multiplying powers adds exponents.",
    steps: [
      ...fo(["cl", "hd", "vd", "sy", "ev", "ep", "tr", "rd", "rd3", "e3", "rd2"], 0),
      S("shape_vector", { id: "va", components: [Math.cos(al), Math.sin(al)], space: "ax2", style: { color: "a", width: 7 } }),
      S("shape_vector", { id: "vb", components: [Math.cos(be), Math.sin(be)], space: "ax2", style: { color: "warn", width: 7 } }),
      S("shape_vector", { id: "vab", components: [Math.cos(al + be), Math.sin(al + be)], space: "ax2", style: { color: "good", width: 8 } }),
      S("shape_angle_mark", { id: "ma", at: [0, 0], from_angle: 0, to_angle: 35, radius: 90, space: "ax2", style: { color: "a", width: 5 } }),
      S("shape_angle_mark", { id: "mb", at: [0, 0], from_angle: 35, to_angle: 85, radius: 130, space: "ax2", style: { color: "warn", width: 5 } }),
      S("text_add", { id: "la", text: "$e^{i\\alpha}$", at: [1.25, 0.4], space: "ax2", size: 40, style: { color: "a" } }),
      S("text_add", { id: "lb", text: "$e^{i\\beta}$", at: [0.95, 1.05], space: "ax2", size: 40, style: { color: "warn" } }),
      S("text_add", { id: "lab", text: "$e^{i(\\alpha+\\beta)}$", at: [-0.55, 1.25], space: "ax2", size: 40, style: { color: "good" } }),
      S("anim_draw", { target: "va" }, 0.5), S("anim_draw", { target: "vb" }, 1.3), S("anim_draw", { target: "vab" }, 2.3),
      S("anim_draw", { target: "ma" }, 0.9), S("anim_draw", { target: "mb" }, 1.9),
      ...["la", "lb", "lab"].map((t, i) => S("anim_fade_in", { target: t }, 0.9 + i * 0.8)),
      m("k1", "e^{i\\alpha}\\,e^{i\\beta}=e^{i(\\alpha+\\beta)}", 250, 50, { color: "accent" }), wr("k1", 1.8, 0.6),
      m("k2", "\\alpha=35^\\circ,\\ \\beta=50^\\circ\\Rightarrow85^\\circ", 420, 46), wr("k2", 1.5, 2.6),
      S("anim_pulse", { target: "vab", duration: 1 }, 3.8),
    ] },
];
for (const [i, b] of beats.entries()) await call("timeline_beat", { id: "b" + (i + 1), caption: b.caption, steps: b.steps, start: "end" });

const out = {};
out.lint1 = await raw("lint_scene", {});
out.fix = await raw("lesson_autofix", {});
out.retime = await raw("lesson_retime", { wpm: 150 });
out.lint2 = await raw("lint_scene", {});
writeFileSync(join(here, "lint.json"), out.lint2);
console.log(JSON.stringify(out, null, 1).slice(0, 5000));
console.log((await raw("export_contact_sheet", { path: `${REL}/contact-sheet.png`, frames: 24, width: 1600 })).slice(0, 300));
if (process.argv.includes("--final")) {
  console.log((await raw("scene_save", { path: `${REL}/scene.json` })).slice(0, 300));
  console.log((await raw("export_video", { path: "exports/curriculum-v3/h07.mp4", preset: "720p", fps: 30 })).slice(0, 400));
}
writeFileSync(join(here, "cas-log.json"), JSON.stringify(cas, null, 1));
c.close();
