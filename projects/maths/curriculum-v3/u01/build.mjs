// v3 u01: Matrices as linear transformations and the determinant (university). MCP tool calls only.
import { connect, root } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const here = join(root, "projects/maths/curriculum-v3/u01");
const sheetOnly = process.argv.includes("--sheet-only");
const m = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await m.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const checks = [];
try {
  await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Matrices as linear transformations and the determinant", audience: "university" } });
  await m.request("resources/read", { uri: "prayog://style-guide" });
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "ui"] }).catch(() => {});

  const cas = async (a) => { const r = await call("cas", a); return typeof r === "string" ? r : JSON.stringify(r); };
  const num = (s) => { try { const j = JSON.parse(s); const v = j?.value ?? j?.data?.value; if (v !== undefined) return Number(v); } catch {} return Number(s.match(/-?\d+(\.\d+)?/)?.[0]); };
  const ev = async (expr, want) => { const v = num(await cas({ op: "evaluate", expr })); checks.push({ expr, v, want }); if (Math.abs(v - want) > 1e-9) throw new Error(`${expr} -> ${v}, want ${want}`); };
  const eqv = async (e, o) => { const s = await cas({ op: "equivalent", expr: e, other: o }); const ok = /equivalent/i.test(s) && !/not equivalent|differ|false/i.test(s); checks.push({ e, o, ok, s: s.slice(0, 150) }); if (!ok) throw new Error(`not equivalent ${e} vs ${o}: ${s}`); };
  await ev("1*2 - 1*0", 2);
  await ev("1*0 + 1*1", 1);
  await ev("0*0 + 2*1", 2);
  await ev("1*1 + 1*0", 1);
  await ev("0*1 + 2*0", 0);
  await ev("(0*0-1*0 + 1*2-2*0 + 2*2-1*2 + 1*0-0*2)/2", 2);
  await ev("1*2 - 1*2", 0);
  await eqv("1*2 - 1*k", "2 - k");
  const so = await cas({ op: "solve", expr: "2 - k = 0", var: "k" }); checks.push({ solve: so.slice(0, 150) }); if (!/2/.test(so)) throw new Error("solve " + so);
  await eqv("(a*d - b*c)", "a*d - b*c");
  log("cas ok", checks.length);

  await call("scene_new", { title: "Matrices as linear transformations and the determinant", aspect: "16:9" });
  await call("scene_settings", { audience: "university" });
  await call("var_add", { name: "t", value: 0 });
  await call("var_add", { name: "k", value: 0 });

  const PX = 1000;
  const A = "\\begin{pmatrix}\\id{c1}{1}&\\id{c2}{1}\\\\ \\id{c1b}{0}&\\id{c2b}{2}\\end{pmatrix}";
  await call("layout_axes", { id: "ax", x_range: [-5, 5, 1], y_range: [-4, 4, 1], rect: [30, 60, 700, 560], tick_format: "int" });
  await call("grid_transform", { id: "gt", axes: "ax", matrix: [[1, 1], ["k", 2]], t: "t", range: 5 });
  await call("text_math", { id: "ttl", tex: "\\text{Matrices as maps}", at: [PX, 80], size: 54, color: "accent" });
  await call("text_math", { id: "mat", tex: `A=${A}`, at: [PX, 210], size: 72 });
  await call("text_math", { id: "matk", tex: "A_k=\\begin{pmatrix}1&1\\\\ k&2\\end{pmatrix}", at: [PX, 210], size: 72 });
  await call("text_math", { id: "map", tex: "\\mathbf{x}\\mapsto A\\mathbf{x}", at: [PX, 350], size: 60 });
  await call("text_math", { id: "ae1", tex: "A\\mathbf{e}_1=\\begin{pmatrix}1\\\\0\\end{pmatrix}", at: [PX - 130, 480], size: 48, color: "good" });
  await call("text_math", { id: "ae2", tex: "A\\mathbf{e}_2=\\begin{pmatrix}1\\\\2\\end{pmatrix}", at: [PX + 130, 480], size: 48, color: "bad" });
  await call("text_value", { id: "area", template: "area = {2 - k:.2f}", at: [PX, 590], size: 46, style: { color: "accent" } });
  await call("text_math", { id: "det", tex: "\\det A=\\id{ad}{1\\cdot 2}-\\id{bc}{1\\cdot 0}=2", at: [PX, 350], size: 42 });
  await call("ui_slider", { id: "sl", var: "k", min: 0, max: 2, at: [830, 350], width: 340, label: "k" });
  await call("text_value", { id: "kv", template: "k = {k:.2f}", at: [PX, 450], size: 46 });
  await call("text_math", { id: "gen", tex: "\\det\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}=ad-bc", at: [PX, 210], size: 52 });
  await call("text_math", { id: "fac", tex: "\\text{area factor}=|\\det A|", at: [PX, 330], size: 48, color: "accent" });
  await call("text_math", { id: "sing", tex: "\\det A=0\\Rightarrow\\text{plane collapses}", at: [PX, 440], size: 44, color: "e" });

  const fi = (target, extra = {}) => ({ tool: "anim_fade_in", args: { target, ...extra } });
  const fo = (target) => ({ tool: "anim_fade_out", args: { target } });
  const beats = [
    { caption: "A $2\\times 2$ matrix $A$ sends every point $\\mathbf{x}$ to $A\\mathbf{x}$. What does it do to area?", title: false,
      steps: [fi("ax", { duration: 0 }), fi("gt", { duration: 0 }), fi("ttl", { duration: 0 }), fi("mat"), fi("map")] },
    { caption: "The columns of $A$ are where the basis vectors land: $A\\mathbf{e}_1=(1,0)$ and $A\\mathbf{e}_2=(1,2)$.", title: false,
      steps: [fo("ttl"),
        { tool: "anim_recolor", args: { target: "mat", to: "good", parts: ["c1", "c1b"] } },
        { tool: "anim_recolor", args: { target: "mat", to: "bad", parts: ["c2", "c2b"] } },
        fi("ae1"), fi("ae2")] },
    { caption: "Applying $A$ to every point bends the grid into slanted lines that stay straight, parallel and evenly spaced.", title: false,
      steps: [fo("map"), { tool: "anim_tween_var", args: { var: "t", to: 1, duration: 5 } }] },
    { caption: "The unit square becomes a parallelogram. Its area is the factor by which $A$ scales every area.", title: false,
      steps: [fi("area"), { tool: "anim_pulse", args: { target: "area", duration: 1 } }] },
    { caption: "That factor is the determinant: $\\det A = ad-bc$.", title: false,
      steps: [fo("ae1"), fo("ae2"), fi("det"), { tool: "anim_recolor", args: { target: "det", to: "accent", parts: ["ad", "bc"] } }] },
    { caption: "Slide the entry $k$ in the bottom row: $\\det = 2-k$ shrinks, and the plane flattens at $k=2$.", title: false,
      steps: [fo("det"), fo("mat"), fi("matk"), fi("sl"), fi("kv"), { tool: "anim_tween_var", args: { var: "k", to: 2, duration: 6 } }] },
    { caption: "When $\\det A=0$ the whole plane is squashed onto a line, and no matrix can undo it.", title: false,
      steps: [fo("sl"), fo("kv"), fo("matk"), fi("gen"), fi("fac"), fi("sing")] },
  ];
  await call("lesson_storyboard", { title: "Matrices as linear transformations and the determinant", beats, append: true, title_card: false, recap: false, show_titles: false, pace: 1 });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : iss.length + " issue(s)"} ${iss.map((x) => `[${x.rule ?? x.kind}] ${x.message ?? ""}`).join(" | ").slice(0, 1800)}`);
    return l;
  };
  await lintLog("before");
  const fx = await call("lesson_autofix", {}); log("autofix", JSON.stringify(fx.data ?? fx).slice(0, 500));
  const rt = await call("lesson_retime", { chars_per_sec: 15 }); log("retime", rt.summary ?? "");
  const lf = await lintLog("after");
  const sum = await call("scene_summary", {}); log("duration", sum.data?.duration);
  writeFileSync(join(here, "lint.json"), JSON.stringify(lf.data ?? lf, null, 1));
  const sheet = await m.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/u01/scene.json" });
    log("video", JSON.stringify(await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/u01.mp4" })).slice(0, 300));
  }
  log("done");
} catch (e) {
  console.error("FAILED:", e.message); runLog.push({ FAILED: e.message }); process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  m.close();
}
