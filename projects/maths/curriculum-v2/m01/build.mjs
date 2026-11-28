// m01 (v2): Negative numbers: adding and subtracting. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m01/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m01");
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

try {
  // orient like a user's assistant
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Negative numbers: adding and subtracting", audience: "middle school" } });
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
  assert.equal(await ev("2-5"), -3);
  assert.equal(await ev("2+(-5)"), -3);
  assert.equal(await ev("3-(-2)"), 5);
  assert.equal(await ev("3+2"), 5);
  assert.equal(await ev("-4-(-6)"), 2);
  assert.equal(await ev("-4+6"), 2);
  await eqv("2-5", "2+(-5)");
  await eqv("3-(-2)", "3+2");
  await eqv("a-b", "a+(-b)");
  await eqv("a-(-b)", "a+b");
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "x+5=2", var: "x" }));
  assert.ok(/-3/.test(sol), sol);
  out.cas++;
  const ex = JSON.stringify(await call("cas", { op: "expand", expr: "a-(b-c)" }));
  log("expand a-(b-c):", ex);
  log(`cas checks: ${out.cas}`);

  // ---------- scene: audience first
  await call("scene_new", { title: "Negative numbers: adding and subtracting", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  const NL = "nl";
  await call("layout_number_line", { id: NL, range: [-6, 6, 1], at: [640, 300], length: 1180, tick_label_size: 34 });
  const pt = (id, v, color) => call("shape_point", { id, at: [v, 0], space: NL, radius: 16, style: { color } });
  await pt("p2", 2, "accent");
  await pt("pm3", -3, "bad");
  await pt("p3", 3, "accent");
  await pt("p5", 5, "good");
  await call("number_line_jump", { id: "j1", line: NL, from: 2, to: -3, label: "$-5$", style: { color: "bad", width: 5 }, height: 110 });
  await call("number_line_jump", { id: "j2", line: NL, from: 2, to: -3, label: "$+(-5)$", side: "below", style: { color: "a", width: 5 }, height: 110 });
  await call("number_line_jump", { id: "j3", line: NL, from: 3, to: 5, label: "$+2$", style: { color: "good", width: 5 }, height: 90 });
  await pt("pm4", -4, "accent");
  await pt("p2b", 2, "good");
  await call("number_line_jump", { id: "j4", line: NL, from: -4, to: 2, label: "$+6$", style: { color: "good", width: 5 }, height: 110 });
  await call("text_math", { id: "e4", tex: `-4 \\id{s}{- (-6)} = -4 \\id{p}{+ 6} = 2`, at: [640, 520], size: 80 });
  const eq = (id, tex, y = 520) => call("text_math", { id, tex, at: [640, y], size: 80 });
  await eq("e1", `2 - 5 = -3`);
  await eq("e2", `2 \\id{s}{- 5} = 2 \\id{p}{+ (-5)} = -3`, 560);
  await eq("e3", `3 \\id{s}{- (-2)} = 3 \\id{p}{+ 2} = 5`);
  await eq("r1", `a - b = a + (-b)`, 470);
  await eq("r2", `a - (-b) = a + b`, 580);

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0) => ({ tool: "anim_fade_out", args: { target, duration: 0.5 }, at });
  const dr = (target, at, duration = 1.2) => ({ tool: "anim_draw", args: { target, duration }, at });
  const wr = (target, at, duration = 1.4) => ({ tool: "anim_write", args: { target, duration }, at });

  const sb = await call("lesson_storyboard", {
    title: "Negative numbers: adding and subtracting",
    audience: "middle",
    append: true, title_card: false, recap: false,
    beats: [
      { title: "Subtracting moves left", caption: "Start at $2$ and subtract $5$: hop five steps left, past zero, to $-3$.",
        steps: [{ tool: "anim_fade_in", args: { target: NL, duration: 0.05 }, at: 0 }, fi("p2", 0.6), dr("j1", 1.2, 1.5), fi("j1_label", 1.8), fi("pm3", 2.8), wr("e1", 3.2)] },
      { title: "Subtract = add the opposite", caption: "Subtracting $5$ lands in the same place as adding its opposite, $-5$.",
        steps: [fo("j1", 0), fo("j1_label", 0), fo("e1", 0), dr("j2", 0.7, 1.5), fi("j2_label", 1.2), wr("e2", 1.5)] },
      { title: "Subtracting a negative", caption: "Now $3 - (-2)$: the opposite of $-2$ is $2$, so we hop right to $5$.",
        steps: [fo("j2", 0), fo("j2_label", 0), fo("e2", 0), fo("p2", 0), fo("pm3", 0), fi("p3", 0.6), dr("j3", 1.2, 1.5), fi("j3_label", 1.8), fi("p5", 2.8), wr("e3", 3.2)] },
      { title: "Two minus signs cancel", caption: "Again: $-4 - (-6)$ is $-4 + 6$. Start at $-4$, hop six right, and land on $2$.",
        steps: [fo("j3", 0), fo("j3_label", 0), fo("e3", 0), fo("p3", 0), fo("p5", 0), fi("pm4", 0.6), dr("j4", 1.2, 1.5), fi("j4_label", 1.8), fi("p2b", 2.8), wr("e4", 3.2)] },
      { title: "Recap", caption: "To subtract, add the opposite: $a - b = a + (-b)$.",
        steps: [fo("j4", 0), fo("j4_label", 0), fo("e4", 0), fo(NL, 0), fo("pm4", 0), fo("p2b", 0), wr("r1", 0.8), wr("r2", 2.4)] },
    ],
  });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 300)}`);
  // workaround 1: anim_highlight is tier 2, so storyboard steps cannot use it; add it afterwards
  const hlA = (id, target, part, start, color) => call("anim_highlight", { id, target, parts: [part], color, duration: 1, start });
  await hlA("hl_e2s", "e2", "s", "after:e2", "bad");
  await hlA("hl_e2p", "e2", "p", "after:hl_e2s", "good");
  await hlA("hl_e3s", "e3", "s", "after:e3", "bad");
  await hlA("hl_e3p", "e3", "p", "after:hl_e3s", "good");
  await hlA("hl_e4s", "e4", "s", "after:e4", "bad");
  await hlA("hl_e4p", "e4", "p", "after:hl_e4s", "good");

  // ---------- quality loop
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
    await call("scene_save", { path: "projects/maths/curriculum-v2/m01/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m01.mp4" });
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
  writeFileSync("/tmp/m01v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
