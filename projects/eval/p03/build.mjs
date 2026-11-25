// p03: Equivalent fractions and comparing, primary level. Built only through lemma-mcp tool calls.
import { copyFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/eval/p03");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const okEq = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
let casCount = 0;

try {
  // 1. orient (as the make_lesson prompt says)
  const pr = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Equivalent fractions and comparing", length: "45 seconds", audience: "primary school (age 9)" } });
  log("prompt ok", JSON.stringify(pr).length);
  for (const u of ["lemma://catalog", "lemma://style-guide"]) { const r = await c.request("resources/read", { uri: u }); log("resource", u, r.contents[0].text.length); }
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });

  // 2. CAS checks
  const cas = async (args) => { casCount++; return call("cas", args); };
  const ev = async (expr) => Number(await cas({ op: "evaluate", expr, vars: { x: 0 } }));
  const eq = async (a, b) => assert.ok(okEq(await cas({ op: "equivalent", expr: a, other: b })), `${a} vs ${b}`);
  await eq("1/2", "2/4"); await eq("2/4", "3/6"); await eq("1/2", "3/6");
  await eq("2/3", "8/12"); await eq("3/4", "9/12");
  await eq("3/4-2/3", "1/12");
  assert.equal(await ev("12*2/3"), 8);
  assert.equal(await ev("12*3/4"), 9);
  assert.ok((await ev("3/4")) > (await ev("2/3")));
  assert.ok((await ev("9/12")) > (await ev("8/12")));
  log("cas checks:", casCount);

  // 3. objects
  await call("scene_new", {});
  await call("scene_settings", { title: "Equivalent fractions and comparing" });
  await call("text_title", { id: "ttl", text: "Equivalent fractions", style: { color: "accent" } });

  const X0 = 100, W = 600, H = 64;
  const bars = {};
  const bar = async (pfx, n, k, y, color) => {
    const ids = [], cw = W / n;
    for (let i = 0; i < n; i++) {
      const id = `${pfx}${i}`; ids.push(id);
      await call("shape_rect", { id, at: [X0 + (i + 0.5) * cw, y], width: cw, height: H, style: { color: "primary", width: 3, fill: color, fill_opacity: i < k ? 0.75 : 0 } });
    }
    await call("group_create", { id: pfx, ids });
    bars[pfx] = ids;
  };
  const lab = (id, tex, y, color = "primary", size = 44, x = 780) => call("text_math", { id, tex, at: [x, y], size, color });

  // part 1: 1/2 = 2/4 = 3/6
  await bar("a", 2, 1, 190, "a");   await lab("la", "\\frac{1}{2}", 190);
  await bar("b", 4, 2, 320, "accent"); await lab("lb", "\\frac{2}{4}", 320);
  await bar("c", 6, 3, 450, "d");   await lab("lc", "\\frac{3}{6}", 450);
  await call("text_math", { id: "chain", tex: "\\frac{1}{2} = \\frac{2}{4} = \\frac{3}{6}", at: [1040, 320], size: 44, color: "accent" });

  // part 2: 2/3 vs 3/4, then twelfths
  await bar("u", 3, 2, 170, "a");      await lab("lu", "\\frac{2}{3}", 170, "primary", 34);
  await bar("v", 4, 3, 260, "accent"); await lab("lv", "\\frac{3}{4}", 260, "primary", 34);
  await bar("w", 12, 8, 400, "a");     await lab("lw", "\\frac{8}{12}", 400, "primary", 34);
  await bar("z", 12, 9, 490, "accent"); await lab("lz", "\\frac{9}{12}", 490, "primary", 34);
  await call("text_math", { id: "cmp", tex: "\\frac{2}{3} < \\frac{3}{4}", at: [1040, 330], size: 56, color: "accent" });

  // 4. beats
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const pu = (target, at) => ({ tool: "anim_pulse", args: { target }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("B1", "Here is a bar cut into 2 equal parts. One part is coloured: one half.", [
    wr("ttl", 0, 1.2), fi("a", 1.0), fi("la", 1.8),
  ], { min_duration: 5 });
  await beat("B2", "Cut the same bar into 4 equal parts. Now 2 parts are coloured: two quarters.", [
    fi("b", 0.3), fi("lb", 1.2), pu("a", 2.2), pu("b", 2.2),
  ], { min_duration: 5.5 });
  await beat("B3", "Cut it into 6 parts and colour 3. Three sixths. The coloured part is still the same size!", [
    fi("c", 0.3), fi("lc", 1.2), pu("a", 2.4), pu("b", 2.4), pu("c", 2.4),
  ], { min_duration: 6 });
  await beat("B4", "One half, two quarters and three sixths are equal. Different names, same amount.", [
    wr("chain", 0.3, 1.8), pu("chain", 2.4),
  ], { min_duration: 5.5 });
  await beat("B5", "Now which is bigger: two thirds or three quarters?", [
    fo("ttl", 0), fo("a", 0), fo("b", 0), fo("c", 0), fo("la", 0), fo("lb", 0), fo("lc", 0), fo("chain", 0),
    fi("u", 0.8), fi("lu", 1.4), fi("v", 1.8), fi("lv", 2.4),
  ], { min_duration: 5.5 });
  await beat("B6", "Hard to tell! Cut both bars into 12 equal parts so the pieces match.", [
    fi("w", 0.4), fi("lw", 1.2), fi("z", 1.8), fi("lz", 2.6),
  ], { min_duration: 6 });
  await beat("B7", "Eight twelfths and nine twelfths. 9 is more than 8, so three quarters is bigger.", [
    pu("lw", 0.3), pu("lz", 1.5), wr("cmp", 2.6, 1.6),
  ], { min_duration: 6.5 });
  await beat("B8", "Equal pieces make fractions easy to compare!", [
    pu("cmp", 0.5),
  ], { min_duration: 4 });

  // 5. quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 600)}`);
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  const l2 = await lintLog("after retime");
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify({ clean: l2.data?.clean, issues: l2.data?.issues ?? [], duration: sum.data?.duration, cas: casCount }));

  // 6. look
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!process.argv.includes("--sheet-only")) {
    await call("scene_save", { name: "eval_p03" });
    copyFileSync(join(root, "web/src/scenes/eval_p03.json"), join(here, "scene.json"));
    unlinkSync(join(root, "web/src/scenes/eval_p03.json"));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/eval/p03.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p03-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
