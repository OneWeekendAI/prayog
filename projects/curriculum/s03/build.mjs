// Eval s03: Exponentials and logarithms (secondary school). MCP tool calls only.
import { writeFileSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/eval/s03");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { e: "#58c4dd", l: "#81c784", m: "#ffd166", muted: "#c9ced6", warn: "#ff8a65" };
const sheetOnly = process.argv.includes("--sheet-only");
const checks = [];
try {
  // orient exactly as the make_lesson prompt says
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Exponentials and logarithms", length: "45", audience: "secondary school" } });
  log("prompt ok", pr.messages?.length);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log("resource", u, r.contents[0].text.length); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // ---------------- CAS
  const cas = (a) => call("cas", a);
  const eqv = async (e, o) => { const r = String(await cas({ op: "equivalent", expr: e, other: o })); const ok = /equivalent/i.test(r) && !/not/i.test(r); checks.push({ e, o, ok, r }); if (!ok) throw new Error(`not equivalent: ${e} vs ${o}: ${r}`); };
  const want = async (expr, y) => { const v = Number(await cas({ op: "evaluate", expr, vars: { x: 0 } })); checks.push({ expr, v, y }); if (Math.abs(v - y) > 1e-9) throw new Error(`${expr} = ${v}, want ${y}`); }; // workaround 1: evaluate demands vars even with none
  const L = (u) => `ln(${u})/ln(2)`; // log base 2
  await eqv("2^(ln(x)/ln(2))", "x");              // 2^(log2 x) = x
  await eqv("ln(2^x)/ln(2)", "x");                // log2(2^x) = x : inverse pair
  await want("2^0", 1); await want("2^1", 2); await want("2^2", 4); await want("2^3", 8);
  await want(L("8"), 3);                           // log2 8 = 3
  await eqv(L("8*x"), `${L("8")}+${L("x")}`);      // product law
  await eqv(L("x/4"), `${L("x")}-${L("4")}`);      // quotient law
  await eqv(L("x^3"), `3*${L("x")}`);              // power law
  await want(`${L("8")}+${L("4")}`, 5); await want(L("32"), 5);
  await want(`${L("8")}-${L("4")}`, 1); await want(L("2"), 1);
  await want(`2*${L("8")}`, 6); await want(L("64"), 6); await want(L("8^2"), 6);
  await want("2^3", 8); await want(L("2^3"), 3);  // (3,8) and (8,3) are mirror images
  log("cas checks ok", checks.length);

  // ---------------- title + question
  await call("lesson_storyboard", {
    title: "Exponentials and logarithms",
    recap: false,
    beats: [{
      title: "The question",
      caption: "Doubling is easy. How do you undo it?",
      steps: [
        { tool: "text_math", args: { id: "q", tex: `\\color{${HEX.e}}{2^x} \\;\\leftrightarrow\\;\\color{${HEX.l}}{\\log_2 x}`, at: [640, 330], size: 64 } },
        { tool: "anim_write", args: { target: "q", duration: 1.4 }, at: 0.3 },
      ],
    }],
  });

  // ---------------- objects
  await call("var_add", { name: "T", value: 0 });
  await call("layout_axes", { id: "ax", x_range: [-1, 8, 1], y_range: [-1, 8, 1], rect: [60, 85, 480, 480] });
  await call("graph_function", { id: "eG", on: "ax", expr: "2^x", x_range: [-1, 3], style: { color: HEX.e, width: 5 } });
  await call("graph_function", { id: "lG", on: "ax", expr: "ln(x)/ln(2)", x_range: [0.5, 8], style: { color: HEX.l, width: 5 } });
  await call("graph_function", { id: "mG", on: "ax", expr: "x", x_range: [-1, 8], style: { color: HEX.muted, width: 3, dash: [10, 8] } });
  await call("shape_point", { id: "pA", space: "ax", at: ["T", "2^T"], radius: 9, style: { color: HEX.e, fill: HEX.e } });
  await call("shape_point", { id: "pB", space: "ax", at: ["2^T", "T"], radius: 9, style: { color: HEX.l, fill: HEX.l } });
  await call("shape_segment", { id: "sAB", space: "ax", from: ["T", "2^T"], to: ["2^T", "T"], style: { color: HEX.warn, width: 3, dash: [6, 6] } });

  const lab = (id, tex, y = 190) => call("text_math", { id, tex, at: [930, y], size: 56 });
  const note = (id, tex, y = 265) => call("text_math", { id, tex, at: [930, y], size: 32, color: HEX.muted });
  const ex = (id, tex, y = 340) => call("text_math", { id, tex, at: [930, y], size: 34, color: HEX.m });
  await lab("l1", `\\color{${HEX.e}}{y = 2^x}`);
  await note("n1", `\\text{each step right doubles the height}`);
  await ex("e1", `2^0=1,\\ 2^1=2,\\ 2^2=4,\\ 2^3=8`);
  await lab("l2", `\\color{${HEX.l}}{y = \\log_2 x}`);
  await note("n2", `\\text{asks: 2 to what power gives } x\\,?`);
  await ex("e2", `\\log_2 8 = 3 \\text{ because } 2^3 = 8`);
  await lab("l3", `\\text{mirror in } \\color{${HEX.muted}}{y = x}`);
  await note("n3", `\\text{swap } x \\text{ and } y`);
  await call("text_value", { id: "rd", template: "({T:.1f}, {2^T:.1f})  and  ({2^T:.1f}, {T:.1f})", at: [930, 340], size: 34, style: { color: HEX.m } });

  await call("text_equation", { id: "laws", tex: true, align_on: "=", at: [640, 195], size: 44, line_height: 82, lines: [
    `\\log_2(a\\,b) = \\color{${HEX.m}}{\\log_2 a + \\log_2 b}`,
    `\\log_2\\frac{a}{b} = \\color{${HEX.m}}{\\log_2 a - \\log_2 b}`,
    `\\log_2(a^n) = \\color{${HEX.m}}{n\\,\\log_2 a}`,
  ] });
  await call("text_equation", { id: "chk", tex: true, at: [640, 450], size: 40, line_height: 74, lines: [
    `\\log_2 8 + \\log_2 4 = 3 + 2 = 5 = \\log_2 32`,
    `\\log_2 8 - \\log_2 4 = 3 - 2 = 1 = \\log_2 2`,
    `2\\log_2 8 = 2 \\cdot 3 = 6 = \\log_2 64`,
  ] });

  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const tw = (to, at, duration = 1.6) => ({ tool: "anim_tween_var", args: { var: "T", to, duration, ease: "smooth" }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B2", "The exponential 2 to the x doubles at every step: 1, 2, 4, 8.", [
    fo("q", 0), dr("ax", 0.4, 0.9), dr("eG", 1.0, 1.4), wr("l1", 1.2, 1.2), fi("n1", 2.4), fi("pA", 2.4, 0.3), tw(3, 2.6, 2.0), fi("e1", 4.2),
  ], { min_duration: 5.5 });
  await beat("B3", "The logarithm asks the opposite: 2 to what power gives x?", [
    fo("l1", 0), fo("n1", 0), fo("e1", 0), dr("lG", 0.2, 1.4), wr("l2", 0.4, 1.2), fi("n2", 1.6), fi("e2", 2.8),
  ], { min_duration: 5.5 });
  await beat("B4", "The two graphs are mirror images in the line y = x: every point (a, b) swaps to (b, a).", [
    fo("l2", 0), fo("n2", 0), fo("e2", 0), dr("mG", 0.2, 1.0), wr("l3", 0.6, 1.2), fi("n3", 1.8),
    fi("pB", 2.0, 0.4), fi("sAB", 2.0, 0.4), fi("rd", 2.4), tw(1, 3.2, 1.6), tw(3, 5.0, 1.6),
  ], { min_duration: 7 });
  await beat("B5", "Logarithms turn multiplying into adding, dividing into subtracting, and powers into multiples.", [
    fo("ax", 0), fo("eG", 0), fo("lG", 0), fo("mG", 0), fo("pA", 0), fo("pB", 0), fo("sAB", 0), fo("l3", 0), fo("n3", 0), fo("rd", 0),
    wr("laws", 0.6, 3.0),
  ], { min_duration: 6 });
  await beat("B6", "Check with numbers: 3 + 2 = 5, and 2 to the 5 is 32.", [
    wr("chk", 0, 3.4),
  ], { min_duration: 6 });

  // ---------------- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "eval-s03" });
    copyFileSync(join(root, "web/src/scenes/eval-s03.json"), join(here, "scene.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/s03.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
  c.close();
}
