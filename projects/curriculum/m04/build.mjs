// m04: Angle sum of a triangle (tear corners onto a line, 180 deg), middle school, built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/curriculum/m04");
const sheetOnly = process.argv.slice(2).includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
const HEX = { A: "#58c4dd", B: "#ffd166", C: "#ff8a65", good: "#81c784", muted: "#c9ced6" };
const AL = 50, BE = 60, GA = 70;

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "shape", "text", "layout", "group", "anim", "timeline", "math", "geometry", "recipes", "lesson", "output"] });

  // ---- 1. CAS checks
  const ev = async (e, x = 0) => Number(await call("cas", { op: "evaluate", expr: e, vars: { x } })); // WORKAROUND 1: evaluate demands vars even for constants
  assert.equal(await ev(`180-${AL}-${BE}`), GA);
  assert.equal(await ev(`${AL}+${BE}+${GA}`), 180);
  const r = String(await call("cas", { op: "equivalent", expr: `${AL}+${BE}+(180-${AL}-${BE})`, other: "180" }));
  assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), r);
  assert.equal(await ev(`${AL}+${BE}`), 110);
  assert.equal(await ev("180-110"), 70);
  log("cas ok: 50+60+70=180; 180-(50+60)=70");
  // geometry check: measured angles of the actual triangle used by the recipe sum to 180
  const th = (d) => d * Math.PI / 180;
  const P = [[0, 0], [100, 0], [100 * Math.sin(th(BE)) * Math.cos(th(AL)) / Math.sin(th(GA)), 100 * Math.sin(th(BE)) * Math.sin(th(AL)) / Math.sin(th(GA))]];
  const ang = async (i) => Number((await call("geo_measure", { kind: "angle", points: [P[(i + 2) % 3], P[i], P[(i + 1) % 3]], decimals: 4 })).data?.value);
  const angs = [await ang(0), await ang(1), await ang(2)];
  log(`measured angles: ${angs.join(", ")}`);
  assert.ok(Math.abs(angs[0] + angs[1] + angs[2] - 180) < 1e-3);

  // ---- 2. build: recipe beat (triangle, marks, angles lined up on a line), then the sum
  await call("lesson_storyboard", {
    title: "Angle sum of a triangle",
    recap: false,
    beats: [{
      title: "Tear the corners",
      caption: "Mark the three corners of a triangle, then tear them off and line them up on a straight line.",
      recipe: { name: "angle_sum_triangle", args: { alpha: AL, beta: BE, color: HEX.A, accent: HEX.B } },
    }],
  });

  await call("text_math", { id: "sum", tex: `\\color{${HEX.A}}{${AL}^\\circ} + \\color{${HEX.B}}{${BE}^\\circ} + \\color{${HEX.C}}{${GA}^\\circ} = \\color{${HEX.good}}{180^\\circ}`, at: [640, 300], size: 80 });
  await call("text_math", { id: "gen", tex: `\\angle A + \\angle B + \\angle C = 180^\\circ`, at: [640, 300], size: 80 });
  await call("text_math", { id: "find", tex: `180^\\circ - (${AL}^\\circ + ${BE}^\\circ) = \\color{${HEX.C}}{${GA}^\\circ}`, at: [640, 300], size: 72 });

  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });
  await beat("B2", `The three angles fill a straight line exactly: ${AL} plus ${BE} plus ${GA} makes 180 degrees.`, [wr("sum", 0.3, 1.8)], { min_duration: 4 });
  await beat("B3", "This works for every triangle: the three angles always add up to 180 degrees.", [fo("sum", 0), wr("gen", 0.6, 1.6)], { min_duration: 4 });
  await beat("B4", `So if you know two angles, subtract their sum from 180 to find the third: ${AL} and ${BE} leave ${GA}.`, [fo("gen", 0), wr("find", 0.6, 1.8)], { min_duration: 5 });

  // ---- 3. quality loop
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

  // ---- 4. look, save, export
  const sheet = await c.raw("render_contact_sheet", { frames: 16, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { name: "m04" });
    copyFileSync(join(root, "web/src/scenes/m04.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/m04.json"));
    await call("export_vtt", { path: "exports/curriculum/m04.vtt" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum/m04.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/m04-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
