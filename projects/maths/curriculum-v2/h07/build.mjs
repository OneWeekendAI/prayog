import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { connect } from "../../taylor/mcp.mjs";
const here = dirname(fileURLToPath(import.meta.url));
const REL = "projects/maths/curriculum-v2/h07";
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
const AXR = [60, 100, 520, 520];
const RX = 930;
const m = (id, tex, y, size = 48, extra = {}) => S("text_math", { id, tex, at: [RX, y], size, ...extra });
const al = 35 * Math.PI / 180, be = 50 * Math.PI / 180;

const beats = [
  { caption: "A complex number $a+bi$ is a point in the plane: $a$ across, $b$ up.", title: "The Argand plane",
    steps: [
      S("layout_axes", { id: "ax", x_range: [-3, 3, 1], y_range: [-3, 3, 1], rect: AXR, tick_format: "int" }),
      S("anim_draw", { target: "ax", duration: 1.2 }),
      S("text_add", { id: "re", text: "Re", at: [2.55, 0.35], space: "ax", size: 24 }),
      S("text_add", { id: "im", text: "Im", at: [0.4, 2.75], space: "ax", size: 24 }),
      S("anim_fade_in", { target: "re" }, 1), S("anim_fade_in", { target: "im" }, 1),
      S("shape_vector", { id: "z", components: [2, 1], space: "ax", style: { color: "accent", width: 5 } }),
      S("anim_draw", { target: "z", duration: 1.2 }, 1.3),
      S("shape_segment", { id: "pj1", from: [2, 0], to: [2, 1], space: "ax", style: { color: "muted", dash: true, width: 2 } }),
      S("shape_segment", { id: "pj2", from: [0, 1], to: [2, 1], space: "ax", style: { color: "muted", dash: true, width: 2 } }),
      S("anim_draw", { target: "pj1" }, 2.5), S("anim_draw", { target: "pj2" }, 2.5),
      S("text_add", { id: "zl", text: "$z=2+i$", at: [2.0, 1.45], space: "ax", size: 30, style: { color: "accent" } }),
      S("anim_fade_in", { target: "zl" }, 2.6),
      m("f1", "z=a+b\\,i", 230, 60, { color: "accent" }), S("anim_draw", { target: "f1", duration: 1.2 }, 2.0),
      m("f2", "i^2=-1", 340, 60), S("anim_draw", { target: "f2", duration: 1 }, 3.2),
    ] },
  { caption: "Length $|z|=\\sqrt5$ and angle $\\arg z\\approx26.6^\\circ$ describe the same point.", title: "Modulus and argument",
    steps: [
      S("shape_angle_mark", { id: "am", at: [0, 0], from_angle: 0, to_angle: 26.565, radius: 90, space: "ax", style: { color: "warn", width: 4 } }),
      S("anim_draw", { target: "am" }, 0.2),
      m("f3", "|z|=\\sqrt{2^2+1^2}=\\sqrt5\\approx2.24", 480, 44), S("anim_draw", { target: "f3", duration: 1.5 }, 0.5),
      m("f4", "\\arg z=\\arctan\\tfrac12\\approx26.6^\\circ", 580, 44), S("anim_draw", { target: "f4", duration: 1.5 }, 1.8),
    ] },
  { caption: "Multiply by $i$: the whole arrow turns $90^\\circ$, since $(2+i)\\,i=-1+2i$.", title: "Multiplication is rotation",
    steps: [
      ...fo(["f1", "f2", "f3", "f4", "am"]),
      S("var_add", { name: "phi", value: 0 }),
      S("graph_parametric", { id: "circ", on: "ax", x: "sqrt(5)*cos(s)", y: "sqrt(5)*sin(s)", s_range: [0, 6.2832], style: { color: "muted", dash: true, width: 2, opacity: 0.6 } }),
      S("anim_draw", { target: "circ", duration: 1 }, 0.6),
      S("shape_vector", { id: "w", components: ["2*cos(phi)-sin(phi)", "2*sin(phi)+cos(phi)"], space: "ax", style: { color: "warn", width: 5 } }),
      S("anim_draw", { target: "w", duration: 0.6 }, 0.8),
      m("g1", "z\\cdot i=2i+i^2=-1+2i", 250, 52, { color: "warn" }), S("anim_draw", { target: "g1", duration: 1.5 }, 1.2),
      S("anim_tween_var", { var: "phi", to: Math.PI / 2, duration: 2.5 }, 1.6),
      S("text_add", { id: "wl", text: "$iz$", at: [-1.5, 2.55], space: "ax", size: 30, style: { color: "warn" } }),
      S("anim_fade_in", { target: "wl" }, 4.2),
      m("g2", "|iz|=|z|=\\sqrt5", 380, 48), S("anim_draw", { target: "g2", duration: 1.2 }, 3.5),
      m("g3", "\\arg(iz)=\\arg z+90^\\circ", 490, 48), S("anim_draw", { target: "g3", duration: 1.2 }, 4.5),
    ] },
  { caption: "Any $\\cos\\theta+i\\sin\\theta$ turns an arrow by $\\theta$ and keeps its length.", title: "Rotating by any angle",
    steps: [
      ...fo(["g1", "g2", "g3", "wl"]),
      m("h1", "w=\\cos\\theta+i\\sin\\theta", 250, 54), S("anim_draw", { target: "h1", duration: 1.5 }, 0.7),
      S("anim_tween_var", { var: "phi", to: 5 * Math.PI / 6, duration: 2.5 }, 0.8),
      m("h2", "\\arg(zw)=\\arg z+\\theta", 380, 48), S("anim_draw", { target: "h2", duration: 1.2 }, 2.2),
      S("text_value", { id: "turn", template: "turned {phi*180/pi:.0f}°", at: [RX, 520], size: 32, style: { color: "warn" } }),
      S("anim_fade_in", { target: "turn" }, 0.8),
    ] },
  { caption: "On the unit circle the point at angle $\\theta$ is $e^{i\\theta}=\\cos\\theta+i\\sin\\theta$.", title: "Euler's formula",
    steps: [
      ...fo(["h1", "h2", "turn", "ax", "re", "im", "z", "pj1", "pj2", "zl", "circ", "w"]),
      S("var_add", { name: "th", value: 0 }),
      S("layout_axes", { id: "ax2", x_range: [-1.5, 1.5, 0.5], y_range: [-1.5, 1.5, 0.5], rect: AXR, tick_format: "decimal", tick_label_size: 20 }),
      S("anim_draw", { target: "ax2", duration: 1 }, 0.4),
      S("graph_parametric", { id: "uc", on: "ax2", x: "cos(s)", y: "sin(s)", s_range: [0, 6.2832], style: { color: "d", width: 3 } }),
      S("anim_draw", { target: "uc", duration: 1.2 }, 0.8),
      S("shape_segment", { id: "cl", from: [0, 0], to: ["cos(th)", 0], space: "ax2", style: { color: "a", width: 5 } }),
      S("shape_segment", { id: "sl2", from: ["cos(th)", 0], to: ["cos(th)", "sin(th)"], space: "ax2", style: { color: "warn", width: 5 } }),
      S("shape_vector", { id: "ev", components: ["cos(th)", "sin(th)"], space: "ax2", style: { color: "accent", width: 5 } }),
      S("shape_point", { id: "ep", at: ["cos(th)", "sin(th)"], space: "ax2", radius: 8, style: { color: "accent" } }),
      ...["cl", "sl2", "ev", "ep"].map((t) => S("anim_fade_in", { target: t }, 1.6)),
      m("e1", "\\id{e}{e^{i\\theta}}=\\id{c}{\\cos\\theta}+i\\,\\id{s}{\\sin\\theta}", 240, 60, { node_colors: { e: "accent", c: "a", s: "warn" } }),
      S("anim_draw", { target: "e1", duration: 1.8 }, 1.4),
      m("e2", "|e^{i\\theta}|=\\sqrt{\\cos^2\\theta+\\sin^2\\theta}=1", 360, 44), S("anim_draw", { target: "e2", duration: 1.6 }, 3.0),
      S("text_value", { id: "rd", template: "cos θ = {cos(th):.2f}    sin θ = {sin(th):.2f}", at: [RX, 470], size: 30 }),
      S("anim_fade_in", { target: "rd" }, 1.8), S("text_value", { id: "rd2", template: "\u03b8 = {th:.2f} rad", at: [RX, 560], size: 30, style: { color: "accent" } }), S("anim_fade_in", { target: "rd2" }, 1.8),
      S("anim_tween_var", { var: "th", to: 1.0, duration: 2.5 }, 2.0),
    ] },
  { caption: "Turn all the way to $\\theta=\\pi$: the point lands on $-1$, so $e^{i\\pi}+1=0$.", title: "Euler's identity",
    steps: [
      S("anim_tween_var", { var: "th", to: Math.PI, duration: 3.5 }, 0),
      ...fo(["e1", "e2"], 3.0),
      m("e3", "e^{i\\pi}+1=0", 300, 76, { color: "good" }), S("anim_draw", { target: "e3", duration: 1.5 }, 3.6),
    ] },
  { caption: "Multiplying adds angles, just as multiplying powers adds exponents.", title: "Why multiplying rotates",
    steps: [
      ...fo(["cl", "sl2", "ev", "ep", "rd", "e3", "rd2"], 0),
      S("shape_vector", { id: "va", components: [Math.cos(al), Math.sin(al)], space: "ax2", style: { color: "a", width: 5 } }),
      S("shape_vector", { id: "vb", components: [Math.cos(be), Math.sin(be)], space: "ax2", style: { color: "warn", width: 5 } }),
      S("shape_vector", { id: "vab", components: [Math.cos(al + be), Math.sin(al + be)], space: "ax2", style: { color: "good", width: 6 } }),
      S("shape_angle_mark", { id: "ma", at: [0, 0], from_angle: 0, to_angle: 35, radius: 55, space: "ax2", style: { color: "a", width: 3 } }),
      S("shape_angle_mark", { id: "mb", at: [0, 0], from_angle: 35, to_angle: 85, radius: 80, space: "ax2", style: { color: "good", width: 3 } }),
      S("text_add", { id: "la", text: "$e^{i\\alpha}$", at: [1.2, 0.52], space: "ax2", size: 28, style: { color: "a" } }),
      S("text_add", { id: "lb", text: "$e^{i\\beta}$", at: [0.78, 1.0], space: "ax2", size: 28, style: { color: "warn" } }),
      S("text_add", { id: "lab", text: "$e^{i(\\alpha+\\beta)}$", at: [0.18, 1.32], space: "ax2", size: 28, style: { color: "good" } }),
      S("anim_draw", { target: "va" }, 0.7), S("anim_draw", { target: "vb" }, 1.4), S("anim_draw", { target: "vab" }, 2.4),
      S("anim_draw", { target: "ma" }, 1.0), S("anim_draw", { target: "mb" }, 2.0),
      ...["la", "lb", "lab"].map((t, i) => S("anim_fade_in", { target: t }, 1.0 + i * 0.7)),
      m("k1", "e^{i\\alpha}\\,e^{i\\beta}=e^{i(\\alpha+\\beta)}", 280, 58, { color: "accent" }), S("anim_draw", { target: "k1", duration: 1.8 }, 0.8),
      m("k2", "\\alpha=35^\\circ,\\ \\beta=50^\\circ\\Rightarrow85^\\circ", 420, 44), S("anim_draw", { target: "k2", duration: 1.5 }, 2.8),
    ] },
];

const q = { caption: "What if numbers lived in a plane, and multiplying meant turning?", title: false, steps: [S("text_math", { id: "q1", tex: "z=a+b\\,i", at: [640, 290], size: 84, color: "accent" }), S("anim_draw", { target: "q1", duration: 1.5 }, 0.3), S("text_math", { id: "q2", tex: "i^2=-1", at: [640, 440], size: 84 }), S("anim_draw", { target: "q2", duration: 1.2 }, 1.8)] };
const r = await call("lesson_storyboard", { title: "Complex numbers and Euler's formula", audience: "higher", recap: false, show_titles: false, beats: [q] });
for (const [i, b] of beats.entries()) await call("timeline_beat", { id: "b" + (i + 1), caption: b.caption, steps: b.steps, start: "end" });
writeFileSync(join(here, "storyboard-result.json"), JSON.stringify(r, null, 1).slice(0, 6000));
console.log(JSON.stringify(r).slice(0, 1200));
writeFileSync(join(here, "cas-log.json"), JSON.stringify(cas, null, 1));

const out = {};
out.lint1 = await raw("lint_scene", {});
out.fix = await raw("lesson_autofix", {});
out.retime = await raw("lesson_retime", { wpm: 150 });
out.lint2 = await raw("lint_scene", {});
console.log(JSON.stringify(out, null, 1).slice(0, 7000));
console.log((await raw("export_contact_sheet", { path: `${REL}/contact-sheet.png`, frames: 24, width: 1600 })).slice(0, 400));
writeFileSync(join(here, "tool-log.json"), JSON.stringify(log, null, 1));
if (process.argv.includes("--final")) {
  console.log((await raw("scene_save", { path: `${REL}/scene.json` })).slice(0, 300));
  console.log((await raw("export_video", { path: "exports/curriculum-v2/h07.mp4", preset: "720p" })).slice(0, 400));
}
c.close();
