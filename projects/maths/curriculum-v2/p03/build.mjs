// p03 v2: equivalent fractions and comparing, primary. Only MCP tool calls.
//   node projects/maths/curriculum-v2/p03/build.mjs [--sheet-only] [--no-video]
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
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Equivalent fractions and comparing", length: "45 seconds", audience: "primary school" } });
  for (const u of ["prayog://catalog", "prayog://style-guide"]) await c.request("resources/read", { uri: u });
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });
  await call("scene_new", {});
  await call("scene_settings", { audience: "primary", title: "Equivalent fractions and comparing" });

  // CAS
  const eq = async (a, b) => {
    const r = String(await call("cas", { op: "equivalent", expr: a, other: b })); casCount++;
    assert.ok(/^equivalent/i.test(r), `${a} ~ ${b}: ${r}`);
    log(`cas equivalent ${a} ~ ${b}: ${r}`);
  };
  const ev = async (expr, want) => {
    const v = Number(await call("cas", { op: "evaluate", expr })); casCount++;
    assert.equal(v, want, `${expr} = ${v}`);
    log(`cas: ${expr} = ${v}`);
  };
  await eq("1/2", "2/4"); await eq("2/4", "3/6"); await eq("1/2", "3/6");
  await eq("2/3", "8/12"); await eq("3/4", "9/12");
  await ev("12*2/3", 8); await ev("12*3/4", 9); await ev("9-8", 1);
  await eq("3/4-2/3", "1/12");

  // objects
  const X0 = 100, W = 700, H = 76;
  const bar = async (pfx, n, k, y, color) => {
    const ids = [], cw = W / n;
    for (let i = 0; i < n; i++) {
      const id = `${pfx}${i}`; ids.push(id);
      await call("shape_rect", { id, at: [X0 + (i + 0.5) * cw, y], width: cw, height: H, style: { color: "primary", width: 3, fill: color, fill_opacity: i < k ? 0.75 : 0 } });
    }
    await call("group_create", { id: pfx, ids });
  };
  const lab = (id, tex, y, color = "primary", size = 44, x = 900) => call("text_math", { id, tex, at: [x, y], size, color });

  await bar("a", 2, 1, 170, "a"); await lab("la", "\\frac{1}{2}", 170);
  await bar("b", 4, 2, 285, "accent"); await lab("lb", "\\frac{2}{4}", 285);
  await bar("c", 6, 3, 400, "d"); await lab("lc", "\\frac{3}{6}", 400);
  await call("text_math", { id: "chain", tex: "\\frac{1}{2} = \\frac{2}{4} = \\frac{3}{6}", at: [450, 545], size: 64, color: "accent" });

  await bar("u", 3, 2, 170, "a"); await lab("lu", "\\frac{2}{3}", 170, "primary", 40);
  await bar("v", 4, 3, 280, "accent"); await lab("lv", "\\frac{3}{4}", 280, "primary", 40);
  await bar("w", 12, 8, 440, "a"); await lab("lw", "\\frac{8}{12}", 440, "primary", 40);
  await bar("z", 12, 9, 550, "accent"); await lab("lz", "\\frac{9}{12}", 550, "primary", 40);
  await call("text_math", { id: "cmp", tex: "\\frac{2}{3} < \\frac{3}{4}", at: [1080, 365], size: 64, color: "accent" });

  const fi = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  const pu = (target, at) => ({ tool: "anim_pulse", args: { target }, at });

  await call("lesson_storyboard", {
    title: "Equivalent fractions", append: true, audience: "primary", recap: false, show_titles: true,
    beats: [
      { title: "Equivalent fractions", caption: "Here is a bar cut into $2$ equal parts. One part is coloured: $\\frac{1}{2}$.", steps: [fi("a", 0.3), fi("la", 1.2)] },
      { title: false, caption: "Cut the same bar into $4$ equal parts. Now $2$ parts are coloured: $\\frac{2}{4}$.", steps: [fi("b", 0.3), fi("lb", 1.2)] },
      { title: false, caption: "Cut it into $6$ parts, colour $3$: $\\frac{3}{6}$. Same size again!", steps: [fi("c", 0.3), fi("lc", 1.2)] },
      { title: false, caption: "$\\frac{1}{2} = \\frac{2}{4} = \\frac{3}{6}$. Different names, same amount.", steps: [wr("chain", 0.3, 1.6)] },
      { title: "Which is bigger?", caption: "Which is bigger: $\\frac{2}{3}$ or $\\frac{3}{4}$?", steps: [
        ...["a", "b", "c", "la", "lb", "lc", "chain"].map((t) => fo(t, 0, 0.4)),
        fi("u", 0.8), fi("lu", 1.2), fi("v", 1.6), fi("lv", 2.0)] },
      { title: false, caption: "Hard to tell! Cut both bars into $12$ equal parts so the pieces match.", steps: [fi("w", 0.4), fi("lw", 1.0), fi("z", 1.6), fi("lz", 2.2)] },
      { title: false, caption: "$\\frac{8}{12}$ and $\\frac{9}{12}$. $9$ is more than $8$, so $\\frac{3}{4}$ is bigger.", steps: [wr("cmp", 1.6, 1.4)] },
      { title: false, caption: "Equal pieces make fractions easy to compare!", steps: [fi("cmp", 0.1, 0.1)] },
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
    await call("scene_save", { path: "projects/maths/curriculum-v2/p03/scene.json" });
    if (wantVideo) {
      const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/p03.mp4" });
      log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
    }
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/p03v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
