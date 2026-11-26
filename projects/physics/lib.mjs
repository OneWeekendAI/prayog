// Shared helpers for the physics sample lessons: MCP tool calls only (no hand-edited JSON).
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../taylor/mcp.mjs";

export { root };

/** Run one lesson: `build(ctx)` makes the scene through tool calls; then lint, sheet, scene.json and MP4. */
export async function lesson(name, build) {
  const here = join(root, "projects/physics", name);
  const flat = name.replace(/\//g, "-"); // "eval/s01" -> "eval-s01" for scene names
  const c = await connect();
  const runLog = [];
  const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
  const call = async (tool, args = {}) => {
    const r = await c.call(tool, args);
    runLog.push({ tool, args, r: typeof r === "string" ? r.slice(0, 600) : JSON.stringify(r).slice(0, 600) });
    return r;
  };
  const checks = [];
  const cas = async (op, expr, vars) => call("cas", { op, expr, vars });
  /** Assert that CAS evaluates `expr` (with `vars`) to `want` within `tol`. */
  const check = async (what, expr, vars, want, tol = 1e-3) => {
    const v = Number(await cas("evaluate", expr, vars));
    const ok = Math.abs(v - want) <= tol * Math.max(1, Math.abs(want));
    checks.push({ what, expr, vars, cas: v, tool: want, ok });
    if (!ok) throw new Error(`formula check failed: ${what}: CAS ${v} vs tool ${want}`);
    log(`check ok: ${what} = ${v}`);
  };
  const sheetOnly = process.argv.includes("--sheet-only");
  let failed = false;
  try {
    await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output", "physics", "physics_recipes"] });
    const ctx = { call, check, log, here };
    /** The MCP prompt text a client would follow (the lesson is built by those steps). */
    ctx.prompt = async (name, args) => (await c.request("prompts/get", { name, arguments: args })).messages[0].content.text;
    // captions: fade in/out with the shared helper
    ctx.caption = async (id, text, from, to) => {
      await call("text_caption", { id, text });
      await call("anim_fade_in", { target: id, start: from, duration: 0.4 });
      await call("anim_fade_out", { target: id, start: to, duration: 0.4 });
    };
    await build(ctx);
    const lintLog = async (tag) => {
      const l = await call("lint_scene", {});
      const iss = l.data?.issues ?? [];
      log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
      return l;
    };
    await lintLog("before autofix");
    const fx = await call("lesson_autofix", {});
    log(`autofix: ${fx.summary ?? ""}`);
    const l2 = await lintLog("after autofix");
    if (!l2.data?.clean) throw new Error("lint is not clean");
    const sum = await call("scene_summary", {});
    log(`duration: ${sum.data?.duration}s`);
    const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
    const img = sheet.content.find((x) => x.type === "image");
    if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
    else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);
    if (!sheetOnly) {
      await call("scene_save", { name: `physics-${flat}` });
      const { copyFileSync, unlinkSync } = await import("node:fs");
      const src = join(root, `web/src/scenes/physics-${flat}.json`);
      copyFileSync(src, join(here, "scene.json"));
      unlinkSync(src); // web/src/scenes is shared and test-checked: keep only the copy under projects/physics
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: `exports/physics/${name}.mp4` });
      log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
    }
    log("done");
  } catch (e) {
    failed = true;
    console.error("build FAILED:", e.message);
    runLog.push({ FAILED: e.message });
    process.exitCode = 1;
  } finally {
    writeFileSync(join(here, "run-log.json"), JSON.stringify({ checks, runLog }, null, 1));
    c.close();
  }
  return !failed;
}
