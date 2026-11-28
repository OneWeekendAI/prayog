// m03 (v2): Solving linear equations: balance steps for 3x + 5 = 20. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m03/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m03");
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v2"), { recursive: true });
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const out = { cas: 0 };
const HEX = { x: "#ffd166", op: "#ff8a65", good: "#81c784", beam: "#58c4dd", muted: "#c9ced6" };

try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Solving linear equations: 3x + 5 = 20", audience: "middle school" } });
  log("prompt chars", JSON.stringify(pr).length);
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "recipes", "lesson", "output"] });

  // ---------- CAS
  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  const eqv = async (a, b) => {
    out.cas++;
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b }));
    assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`);
  };
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "3*x+5=20", var: "x" }));
  assert.ok(/5/.test(sol), sol);
  out.cas++;
  const sol2 = JSON.stringify(await call("cas", { op: "solve", expr: "3*x=15", var: "x" }));
  assert.ok(/5/.test(sol2), sol2);
  assert.equal(await ev("20-5"), 15);
  assert.equal(await ev("15/3"), 5);
  assert.equal(await ev("3*5+5"), 20);
  await eqv("3*x+5-5", "3*x");
  await eqv("(3*x)/3", "x");
  log(`cas checks: ${out.cas}`);

  // ---------- scene (audience first)
  await call("scene_new", { title: "Solving linear equations: 3x + 5 = 20", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  const EQY = 230, BY = 440;
  const eq = (id, tex, size = 96) => call("text_math", { id, tex, at: [640, EQY], size });
  await eq("e0", `\\color{${HEX.x}}{3x} + 5 = 20`);
  await eq("e1", `\\color{${HEX.x}}{3x} + 5 \\color{${HEX.op}}{- 5} = 20 \\color{${HEX.op}}{- 5}`, 84);
  await eq("e2", `\\color{${HEX.x}}{3x} = 15`);
  await eq("e3", `\\frac{\\color{${HEX.x}}{3x}}{\\color{${HEX.op}}{3}} = \\frac{15}{\\color{${HEX.op}}{3}}`, 90);
  await eq("e4", `\\color{${HEX.good}}{x = 5}`, 110);
  await eq("e5", `3(5) + 5 = 15 + 5 = 20`, 84);

  // balance: beam, fulcrum, two pans with labels
  await call("shape_rect", { id: "beam", at: [300, BY], width: 680, height: 14, anchor: "vertex:0", style: { color: HEX.beam, width: 3, fill: HEX.beam, fill_opacity: 0.8 } });
  await call("shape_rect", { id: "post", at: [633, BY + 14], width: 14, height: 90, anchor: "vertex:0", style: { color: HEX.beam, width: 3, fill: HEX.beam, fill_opacity: 0.8 } });
  await call("shape_rect", { id: "base", at: [570, BY + 104], width: 140, height: 14, anchor: "vertex:0", style: { color: HEX.beam, width: 3, fill: HEX.beam, fill_opacity: 0.8 } });
  await call("shape_rect", { id: "panL", at: [330, BY - 90], width: 260, height: 80, anchor: "vertex:0", style: { color: HEX.x, width: 3, fill: HEX.x, fill_opacity: 0.18 } });
  await call("shape_rect", { id: "panR", at: [690, BY - 90], width: 260, height: 80, anchor: "vertex:0", style: { color: HEX.muted, width: 3, fill: HEX.muted, fill_opacity: 0.18 } });
  const lab = (id, tex, x) => call("text_math", { id, tex, at: [x, BY - 50], size: 56 });
  await lab("L0", `\\color{${HEX.x}}{3x} + 5`, 460);
  await lab("R0", "20", 820);
  await lab("L1", `\\color{${HEX.x}}{3x}`, 460);
  await lab("R1", "15", 820);
  await lab("L2", `\\color{${HEX.x}}{x}`, 460);
  await lab("R2", "5", 820);

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0) => ({ tool: "anim_fade_out", args: { target, duration: 0.5 }, at });
  const wr = (target, at, duration = 1.2) => ({ tool: "anim_write", args: { target, duration }, at });
  const frame = ["beam", "post", "base", "panL", "panR"];

  const sb = await call("lesson_storyboard", {
    title: "Solving $3x + 5 = 20$",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "An equation is a balance", caption: "An equation is a balance. $3x + 5$ on the left weighs the same as $20$ on the right.",
        steps: [...frame.map((t, i) => fi(t, 0.2 + i * 0.15)), wr("e0", 0.6, 1.4), fi("L0", 1.6), fi("R0", 1.6)] },
      { title: "Subtract 5 from both sides", caption: "To keep it balanced, do the same to both sides. Subtract $5$ from each side.",
        steps: [fo("e0", 0), wr("e1", 0.4, 1.8)] },
      { title: "Left with 3x = 15", caption: "The $+5$ and $-5$ cancel. Now $3x = 15$.",
        steps: [fo("e1", 0), fo("L0", 0), fo("R0", 0), wr("e2", 0.5, 1), fi("L1", 0.5), fi("R1", 0.5)] },
      { title: "Divide both sides by 3", caption: "$3x$ means $3$ times $x$. Divide both sides by $3$ to get $x$ alone.",
        steps: [fo("e2", 0), wr("e3", 0.4, 1.6)] },
      { title: "x = 5", caption: "$15 \\div 3 = 5$. So $x = 5$.",
        steps: [fo("e3", 0), fo("L1", 0), fo("R1", 0), wr("e4", 0.5, 1.2), fi("L2", 0.5), fi("R2", 0.5)] },
      { title: "Check it", caption: "Check: put $x = 5$ back in. $3(5) + 5 = 15 + 5 = 20$. It balances.",
        steps: [fo("e4", 0), fo("L2", 0), fo("R2", 0), fi("L0", 0.6), fi("R0", 0.6), wr("e5", 0.6, 1.6)] },
    ],
  });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 300)}`);

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 12 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const fx2 = await call("lesson_autofix", {});
  log(`autofix2: ${fx2.summary ?? ""}`);
  const l2 = await lintLog("after autofix2");
  out.clean = !!l2.data?.clean;
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/m03/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m03.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    out.exported = true;
  }
  writeFileSync(join(here, "out.json"), JSON.stringify(out));
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m03v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
