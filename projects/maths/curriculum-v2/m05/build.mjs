// m05 (v2): Area of a circle. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m05/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m05");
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
const R = 3;

try {
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Area of a circle", audience: "middle school" } });
  log("prompt chars", JSON.stringify(pr).length);
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "geometry", "recipes", "lesson", "output"] });

  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  const same = async (a, b) => { out.cas++; const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${a} vs ${b}: ${r}`); };
  await same("(2*pi*r/2)*r", "pi*r^2");
  await same(`pi*${R}^2`, "9*pi");
  assert.ok(Math.abs(await ev(`pi*${R}^2`) - 28.2743) < 1e-3);
  assert.ok(Math.abs(await ev(`pi*${R}*${R}`) - await ev(`pi*${R}^2`)) < 1e-9);
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: `pi*r^2=9*pi`, var: "r" }));
  assert.ok(/3/.test(sol), sol);
  log(`cas checks: ${out.cas}`);

  await call("scene_new", { title: "Area of a circle", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  const Y = 330;
  const tx = (id, tex, size = 84) => call("text_math", { id, tex, at: [640, Y], size });
  await tx("area", `A = \\color{${HEX.A}}{\\pi r} \\times \\color{${HEX.B}}{r} = \\color{${HEX.good}}{\\pi r^2}`);
  await tx("ex", `r = ${R} \\;\\Rightarrow\\; A = \\pi \\cdot ${R}^2 = \\color{${HEX.C}}{9\\pi \\approx 28.27}`, 70);

  const fo = (target, at = 0) => ({ tool: "anim_fade_out", args: { target, duration: 0.5 }, at });
  const wr = (target, at, duration = 1.4) => ({ tool: "anim_write", args: { target, duration }, at });

  const sb = await call("lesson_storyboard", {
    title: "Area of a circle",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "Cut and rearrange", caption: "Cut a circle into thin slices and fit them together: they form a near-rectangle.",
        recipe: { name: "area_of_circle", args: { color: HEX.A, accent: HEX.B, slices: 16, speed: 1.5 } } },
      { title: "Width times height", caption: "The rectangle is $\\pi r$ wide (half the circumference) and $r$ tall, so area is $\\pi r \\times r = \\pi r^2$.",
        steps: [wr("area", 0.3, 1.8)] },
      { title: "Try it", caption: `Try $r = ${R}$: the area is $\\pi \\times 9 \\approx 28.27$ square units.`,
        steps: [fo("area", 0), wr("ex", 0.6, 1.8)] },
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
    await call("scene_save", { path: "projects/maths/curriculum-v2/m05/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m05.mp4" });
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
  writeFileSync("/tmp/m05v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
