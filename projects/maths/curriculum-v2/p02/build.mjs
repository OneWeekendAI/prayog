// p02 v2: multiplication as area (arrays), primary. Only MCP tool calls.
//   node projects/maths/curriculum-v2/p02/build.mjs [--sheet-only] [--no-video]
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const sheetOnly = argv.includes("--sheet-only");
const wantVideo = !argv.includes("--no-video") && !sheetOnly;
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1200) : JSON.stringify(r).slice(0, 1200) });
  return r;
};
let casCount = 0;

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Multiplication as area (arrays)", length: "45 seconds", audience: "primary school" } });
  for (const u of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri: u });
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "primary", title: "Multiplication as area" });

  // CAS
  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr })); casCount++;
    assert.equal(v, want, `${expr} = ${v}`);
    log(`cas: ${expr} = ${v}`);
  };
  await ev("3*4", 12); await ev("4*3", 12); await ev("4+4+4", 12); await ev("3+3+3+3", 12);
  for (const [a, b] of [["3*4", "4*3"], ["a*b", "b*a"], ["4+4+4", "3*4"]]) {
    const eq = String(await call("cas", { op: "equivalent", expr: a, other: b })); casCount++;
    assert.ok(/^equivalent/i.test(eq), eq);
    log(`cas equivalent ${a} ~ ${b}: ${eq}`);
  }

  // objects
  const CELL = 110, CX = 440, CY = 370;
  const rowColor = ["a", "accent", "d"];
  const cells = [], nums = [];
  for (let r = 0; r < 3; r++) for (let k = 0; k < 4; k++) {
    const id = `s${r}${k}`; cells.push(id);
    await call("shape_rect", { id, at: [CX + (k - 1.5) * CELL, CY + (r - 1) * CELL], width: CELL, height: CELL, style: { color: "primary", width: 3, fill: rowColor[r], fill_opacity: 0.6 } });
  }
  await call("group_create", { id: "grid", ids: cells });
  for (let i = 0; i < 12; i++) {
    const r = Math.floor(i / 4), k = i % 4; const id = `n${i + 1}`; nums.push(id);
    await call("text_add", { id, text: String(i + 1), at: [CX + (k - 1.5) * CELL, CY + (r - 1) * CELL], size: 48, style: { color: "primary" } });
  }
  await call("shape_brace", { id: "bL", from: [190, 205], to: [190, 535], side: "right", depth: 16, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lL", tex: "3\\text{ rows}", at: [95, 370], size: 40, color: "muted" });
  await call("shape_brace", { id: "bT", from: [220, 185], to: [660, 185], side: "left", depth: 16, style: { color: "muted", width: 3 } });
  await call("text_math", { id: "lT", tex: "4\\text{ in each row}", at: [440, 130], size: 40, color: "muted" });
  await call("text_math", { id: "e0", tex: "4 + 4 + 4 = 12", at: [980, 220], size: 60, color: "muted" });
  await call("text_math", { id: "e1", tex: "3 \\times 4 = 12", at: [980, 340], size: 84, color: "primary" });
  await call("text_math", { id: "e2", tex: "4 \\times 3 = 12", at: [980, 460], size: 84, color: "primary" });
  await call("text_math", { id: "e3", tex: "3 \\times 4 = 4 \\times 3", at: [980, 580], size: 64, color: "accent" });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const pu = (target, at) => ({ tool: "anim_pulse", args: { target }, at });
  const cellFades = [0, 1, 2].flatMap((r) => [0, 1, 2, 3].map((k) => fi(`s${r}${k}`, r * 0.7 + k * 0.1, 0.4)));

  await call("lesson_storyboard", {
    title: "Multiplication is area", append: true, audience: "primary", recap: false, show_titles: false,
    beats: [
      { title: false, caption: "Here is a grid: $3$ rows, with $4$ squares in each row.", steps: [...cellFades, fi("bL", 2.2), fi("lL", 2.3), fi("bT", 2.8), fi("lT", 2.9)] },
      { caption: "Count every square: there are $12$ in all!", steps: [fo("bL", 0), fo("lL", 0), fo("bT", 0), fo("lT", 0), ...nums.map((n, i) => fi(n, 0.3 + i * 0.25, 0.25))] },
      { caption: "$3$ rows of $4$ squares is $3 \\times 4$. That makes $12$.", steps: [wr("e1", 0.3, 1.4)] },
      { caption: "Each row has $4$, so $4 + 4 + 4$ is $12$ too.", steps: [wr("e0", 0.3, 1.4)] },
      { caption: "Now turn the grid a quarter turn. Still $12$ squares!", steps: [
        ...nums.map((n) => fo(n, 0, 0.4)),
        { tool: "anim_rotate", args: { target: "grid", angle: 90, duration: 2.2 }, at: 0.8 },
        wr("e2", 3.2, 1.4)] },
      { caption: "Now it is $4$ rows of $3$. So $3 \\times 4$ is the same as $4 \\times 3$.", steps: [wr("e3", 0.3, 1.6)] },
      { caption: "Turn it any way: still $12$ squares!", steps: [{ tool: "anim_rotate", args: { target: "grid", angle: -90, duration: 2 }, at: 0.5 }] },
    ],
  });

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {}); log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 13 }); log(`retime: ${rt.summary ?? ""}`);
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: !!l2.data?.clean, issues: l2.data?.issues ?? [], cas: casCount, duration: sum.data?.duration }));

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v2/p02/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/p02.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p02v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
