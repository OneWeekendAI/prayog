// m04 (v2): Angle sum of a triangle. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m04/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m04");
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
const HEX = { A: "#58c4dd", B: "#ffd166", C: "#ff8a65", good: "#81c784" };
const AL = 50, BE = 60, GA = 70;

try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Angle sum of a triangle", audience: "middle school" } });
  log("prompt chars", JSON.stringify(pr).length);
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "geometry", "recipes", "lesson", "output"] });

  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  assert.equal(await ev(`180-${AL}-${BE}`), GA);
  assert.equal(await ev(`${AL}+${BE}+${GA}`), 180);
  assert.equal(await ev(`180-(${AL}+${BE})`), GA);
  out.cas++;
  const r = String(await call("cas", { op: "equivalent", expr: `${AL}+${BE}+(180-${AL}-${BE})`, other: "180" }));
  assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), r);
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: `${AL}+${BE}+x=180`, var: "x" }));
  assert.ok(/70/.test(sol), sol);
  log(`cas checks: ${out.cas}`);

  await call("scene_new", { title: "Angle sum of a triangle", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  const Y = 330;
  const tx = (id, tex, size = 84) => call("text_math", { id, tex, at: [640, Y], size });
  await tx("sum", `\\color{${HEX.A}}{${AL}^\\circ} + \\color{${HEX.B}}{${BE}^\\circ} + \\color{${HEX.C}}{${GA}^\\circ} = \\color{${HEX.good}}{180^\\circ}`);
  await tx("gen", `\\angle A + \\angle B + \\angle C = 180^\\circ`);
  await tx("find", `180^\\circ - (${AL}^\\circ + ${BE}^\\circ) = \\color{${HEX.C}}{${GA}^\\circ}`, 76);

  const fo = (target, at = 0) => ({ tool: "anim_fade_out", args: { target, duration: 0.5 }, at });
  const wr = (target, at, duration = 1.4) => ({ tool: "anim_write", args: { target, duration }, at });

  const sb = await call("lesson_storyboard", {
    title: "Angles of a triangle",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "Tear the corners", caption: "Take any triangle. Mark its three corners, then tear them off and line them up on a straight line.",
        recipe: { name: "angle_sum_triangle", args: { alpha: AL, beta: BE, color: HEX.A, accent: HEX.B } } },
      { title: "They make a straight line", caption: `The corners fill the line exactly: $${AL}^\\circ + ${BE}^\\circ + ${GA}^\\circ = 180^\\circ$.`,
        steps: [wr("sum", 0.3, 1.8)] },
      { title: "Every triangle", caption: "This works for every triangle. The three angles always add up to $180^\\circ$.",
        steps: [fo("sum", 0), wr("gen", 0.6)] },
      { title: "Find a missing angle", caption: `Know two angles? Subtract from $180^\\circ$: $${AL}^\\circ$ and $${BE}^\\circ$ leave $${GA}^\\circ$.`,
        steps: [fo("gen", 0), wr("find", 0.6, 1.8)] },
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
  log(`autofix: ${fx.summary ?? ""}`);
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
    await call("scene_save", { path: "projects/maths/curriculum-v2/m04/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m04.mp4" });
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
  writeFileSync("/tmp/m04v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
