// m03 (v3): Solving linear equations: balance steps for 3x + 5 = 20. Only prayog-mcp tool calls.
//   node projects/maths/curriculum-v3/m03/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/m03");
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v3"), { recursive: true });
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const out = { cas: 0 };
const HEX = { x: "#ffd166", op: "#ff8a65", good: "#81c784", muted: "#c9ced6" };

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Solving linear equations: 3x + 5 = 20", audience: "middle school" } });
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri });
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "recipes", "lesson", "output"] });

  // ---------- CAS
  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  const eqv = async (a, b) => {
    out.cas++;
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b }));
    assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`);
  };
  for (const [e, re] of [["3*x+5=20", /5/], ["3*x=15", /5/], ["x=5", /5/]]) {
    out.cas++;
    const s = JSON.stringify(await call("cas", { op: "solve", expr: e, var: "x" }));
    assert.ok(re.test(s), s);
  }
  assert.equal(await ev("20-5"), 15);
  assert.equal(await ev("15/3"), 5);
  assert.equal(await ev("3*5+5"), 20);
  assert.equal(await ev("4*5"), 20); // four 5-blocks = 20
  await eqv("3*x+5-5", "3*x");
  await eqv("(3*x)/3", "x");
  log(`cas checks: ${out.cas}`);

  // ---------- title card (non-append, so t=0 is never blank)
  await call("scene_new", { title: "Solving 3x + 5 = 20", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  // ---------- objects
  const EQY = 110, PIV = [640, 270], LBY = 598;
  const eq = (id, tex, size = 92) => call("text_math", { id, tex, at: [640, EQY], size });
  await eq("e0", `\\color{${HEX.x}}{3x} + 5 = 20`);
  await eq("e1", `\\color{${HEX.x}}{3x} + 5 \\color{${HEX.op}}{- 5} = 20 \\color{${HEX.op}}{- 5}`, 80);
  await eq("e2", `\\color{${HEX.x}}{3x} = 15`);
  await eq("e3", `\\frac{\\color{${HEX.x}}{3x}}{\\color{${HEX.op}}{3}} = \\frac{15}{\\color{${HEX.op}}{3}}`, 80);
  await eq("e4", `\\color{${HEX.good}}{x = 5}`, 104);

  // scale: 3 x-boxes + 5 units vs four 5-weights (the pan holds at most 12 items, so 20 = 4 x "5")
  const sc = await call("balance_scale", { id: "bs", left: ["3x", 5], right: [{ label: "5", weight: 5, count: 4 }], x_value: 5, at: PIV });
  log(`scale: ${sc.summary}`);
  const lab = (id, tex, x, size = 60) => call("text_math", { id, tex, at: [x, LBY], size });
  const LX = 265, RX = 1015;
  await lab("L0", `\\color{${HEX.x}}{3x} + 5`, LX); await lab("R0", "20", RX);
  await lab("L1", `\\color{${HEX.x}}{3x}`, LX); await lab("R1", "15", RX);
  await lab("L2", `\\color{${HEX.x}}{x}`, LX); await lab("R2", "5", RX);
  await call("text_math", { id: "mL", tex: `\\color{${HEX.op}}{-5}`, at: [LX, 185], size: 80 });
  await call("text_math", { id: "mR", tex: `\\color{${HEX.op}}{-5}`, at: [RX, 185], size: 80 });
  await call("text_math", { id: "dL", tex: `\\color{${HEX.op}}{\\div 3}`, at: [LX, 185], size: 80 });
  await call("text_math", { id: "dR", tex: `\\color{${HEX.op}}{\\div 3}`, at: [RX, 185], size: 80 });
  const fb = await call("function_box", { id: "fb", expression: "3*x+5", var: "x", inputs: ["5"], rule: "3x + 5", at: [640, 330], animate: false });
  log(`function_box: ${JSON.stringify(fb.created ?? fb).slice(0, 400)}`);

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at, duration = 1.4) => ({ tool: "anim_write", args: { target, duration, mode: "fade" }, at });
  const pu = (target, at, duration = 0.7) => ({ tool: "anim_pulse", args: { target, duration }, at });
  const tw = (v, to, at, duration = 1) => ({ tool: "anim_tween_var", args: { var: v, to, duration }, at });
  const mv = (target, by, at, duration = 0.8) => ({ tool: "anim_move", args: { target, by, duration }, at });
  const units = ["bs_L3", "bs_L4", "bs_L5", "bs_L6", "bs_L7"];

  const sb = await call("lesson_storyboard", {
    title: "Solving $3x + 5 = 20$", audience: "middle", append: true, title_card: true, recap: false, show_titles: false,
    beats: [
      { id: "b1", caption: "$3x + 5$ on the left weighs the same as $20$ on the right. The scale is level.",
        steps: [{ tool: "anim_scale", args: { target: "bs", factor: 1.25, about: PIV, duration: 0.05 }, at: 0 }, fi("bs", 0.1, 0.8), ...["L0","L1","L2","L3","L4","L5","L6","L7"].map((k)=>fi("bs_"+k,0.1,0.8)), ...["R0","R1","R2","R3"].map((k)=>fi("bs_"+k,0.1,0.8)), fi("L0", 0.6), fi("R0", 0.6), wr("e0", 0.8, 1.2)] },
      { id: "b2", caption: "Do the same to both sides. Take $5$ off each pan.",
        steps: [fo("e0", 0), wr("e1", 0.3, 1.6), fi("mL", 0.8, 0.4), fi("mR", 0.8, 0.4),
          ...units.map((u) => fo(u, 1.8, 0.8)), fo("bs_R3", 1.8, 0.8), tw("bs_wl", 15, 1.8, 0.9), tw("bs_wr", 15, 1.8, 0.9),
          fo("mL", 2.9, 0.4), fo("mR", 2.9, 0.4), fo("L0", 2.9), fo("R0", 2.9), fi("L1", 3.4), fi("R1", 3.4)] },
      { id: "b3", caption: "Still level. The $+5$ and $-5$ cancel, so $3x = 15$.",
        steps: [fo("e1", 0), wr("e2", 0.4, 1.0), pu("bs_L0", 1.2), pu("bs_L1", 1.2), pu("bs_L2", 1.2)] },
      { id: "b4", caption: "Three equal boxes balance $15$. Split it into $3$ equal groups.",
        steps: [fo("e2", 0), wr("e3", 0.4, 1.6), fi("dL", 1.0, 0.4), fi("dR", 1.0, 0.4),
          pu("bs_L0", 1.6), pu("bs_R0", 1.6), pu("bs_L1", 2.4), pu("bs_R1", 2.4), pu("bs_L2", 3.2), pu("bs_R2", 3.2)] },
      { id: "b5", caption: "One group each side. One $x$ weighs $5$. So $x = 5$.",
        steps: [fo("dL", 0, 0.4), fo("dR", 0, 0.4), fo("e3", 0), wr("e4", 0.5, 1.0),
          fo("bs_L1", 0.2, 0.8), fo("bs_L2", 0.2, 0.8), fo("bs_R1", 0.2, 0.8), fo("bs_R2", 0.2, 0.8),
          tw("bs_wl", 5, 0.2, 0.9), tw("bs_wr", 5, 0.2, 0.9), fo("L1", 1.0), fo("R1", 1.0), fi("L2", 1.5), fi("R2", 1.5)] },
      { id: "b6", caption: "Check: put $5$ into $3x + 5$. We get $20$. It balances.",
        steps: [fo("bs", 0, 0.6), fo("L2", 0, 0.6), fo("R2", 0, 0.6), fo("e4", 0, 0.6),
          fi("fb_box", 0.8), fi("fb_rule", 0.8), fi("fb_in_arrow", 0.8), fi("fb_out_arrow", 0.8), fi("fb_in0", 1.2), fi("fb_out0", 2.2, 0.6)] },
    ],
  });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 300)}`);

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 12 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const fx2 = await call("lesson_autofix", {});
  log(`autofix2: ${fx2.summary ?? ""}`);
  const l2 = await lintLog("after autofix2");
  out.clean = !!l2.data?.clean;
  const lint = await call("lint_scene", {});
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/m03/scene.json" });
    writeFileSync(join(here, "lint.json"), JSON.stringify(lint, null, 1));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/m03.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    out.exported = true;
  }
  writeFileSync(join(here, "out.json"), JSON.stringify(out));
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m03v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
