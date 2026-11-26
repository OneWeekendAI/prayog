// m01: Negative numbers: adding and subtracting. Built only through lemma-mcp tool calls.
//   node projects/curriculum/m01/build.mjs [--sheet-only]
import { copyFileSync, writeFileSync, unlinkSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/m01");
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum"), { recursive: true });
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
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "recipes", "lesson", "output"] });

  // ---------------- CAS checks of every number step
  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr, vars: { x: 0 } })); };
  const eqv = async (a, b) => {
    out.cas++;
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b }));
    assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`);
  };
  assert.equal(await ev("2-5"), -3);
  assert.equal(await ev("2+(-5)"), -3);
  assert.equal(await ev("-3+5"), 2);
  assert.equal(await ev("3-(-2)"), 5);
  assert.equal(await ev("3+2"), 5);
  assert.equal(await ev("-4-(-6)"), 2);
  assert.equal(await ev("-4+6"), 2);
  await eqv("2-5", "2+(-5)");
  await eqv("3-(-2)", "3+2");
  await eqv("-4-(-6)", "-4+6");
  log(`cas checks: ${out.cas}`);

  const H = { a: "#58c4dd", acc: "#ffd166", bad: "#ef5350", good: "#81c784", muted: "#c9ced6" };
  const eq = (id, tex, y) => call("text_math", { id, tex, at: [640, y], size: 64 });
  const hd = (id, text) => call("text_add", { id, text, at: [640, 90], size: 44, style: { color: H.acc } });

  const sb = await call("lesson_storyboard", {
    title: "Negative numbers: adding and subtracting",
    recap: false,
    beats: [
      { title: "Subtracting moves left", caption: "Start at 2 and subtract 5: hop left past zero and land on -3.",
        recipe: { name: "recipe_number_line_arithmetic", args: { id: "nl1", a: 2, b: 5, op: "-", speed: 1.2 } } },
      { title: "Adding moves right", caption: "Start at -3 and add 5: hop right and land back on 2.",
        recipe: { name: "recipe_number_line_arithmetic", args: { id: "nl2", a: -3, b: 5, op: "+", speed: 1.2 } } },
    ],
  });
  log(`storyboard: ${sb.summary ?? ""}`.slice(0, 300));

  // workaround 1: anim_highlight is tier 2, storyboard steps allow tier 1 only, so beats 3-5 use timeline_beat
  await hd("h3", "Subtract = add the opposite");
  await eq("e1", `2 \\id{s}{- 5} = 2 \\id{p}{+ (-5)} = -3`, 320);
  await hd("h4", "Subtracting a negative");
  await eq("e2", `3 \\id{s}{- (-2)} = 3 \\id{p}{+ 2} = 5`, 320);
  await hd("h5", "Recap");
  await eq("r1", `a - b = a + (-b)`, 260);
  await eq("r2", `a - (-b) = a + b`, 420);
  const beat = (id, caption, steps, start) => call("timeline_beat", { id, caption, steps, min_duration: 4, ...(start ? { start } : {}) });
  const fi = (target, at = 0) => ({ tool: "anim_fade_in", args: { target, duration: 0.5 }, at });
  const fo = (target, at = 0) => ({ tool: "anim_fade_out", args: { target, duration: 0.5 }, at });
  const wr = (target, at, duration = 1.6) => ({ tool: "anim_write", args: { target, duration }, at });
  const hl = (target, part, at, color) => ({ tool: "anim_highlight", args: { target, parts: [part], color, duration: 1 }, at });
  await beat("B3", "Subtracting 5 is the same as adding its opposite, -5.", [fi("h3", 0), wr("e1", 0.3), hl("e1", "s", 2.2, H.bad), hl("e1", "p", 3.2, H.good)]);
  await beat("B4", "Subtracting a negative flips to adding: the two minus signs cancel.", [fo("h3", 0), fo("e1", 0), fi("h4", 0.3), wr("e2", 0.6), hl("e2", "s", 2.5, H.bad), hl("e2", "p", 3.5, H.good)]);
  await beat("B5", "Recap: subtracting is adding the opposite.", [fo("h4", 0), fo("e2", 0), fi("h5", 0.3), wr("r1", 0.6), wr("r2", 2.4)]);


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
  const l2 = await lintLog("after retime");
  out.clean = !!l2.data?.clean;
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { name: "m01" });
    copyFileSync(join(root, "web/src/scenes/m01.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/m01.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/m01.mp4" });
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
  writeFileSync("/tmp/m01-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
