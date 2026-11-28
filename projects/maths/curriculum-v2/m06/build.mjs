// m06 (v2): Pythagoras' theorem. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v2/m06/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v2/m06");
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
const HEX = { A: "#58c4dd", B: "#ffd166", C: "#ff8a65", good: "#81c784", muted: "#c9ced6" };
const a = 3, b = 4, s = a + b, u = 40;

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Pythagoras' theorem", audience: "middle school" } });
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "geometry", "recipes", "lesson", "output"] });

  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  const same = async (p, q) => { out.cas++; const r = String(await call("cas", { op: "equivalent", expr: p, other: q })); assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), `${p} vs ${q}: ${r}`); };
  await same("(a+b)^2 - 4*(a*b/2)", "a^2+b^2");
  await same("a^2 + b^2 + 4*(a*b/2)", "(a+b)^2");
  assert.equal(await ev("3^2+4^2"), 25);
  assert.equal(await ev("5^2"), 25);
  assert.equal(await ev("(3+4)^2 - 4*(3*4/2)"), 25);
  assert.equal(await ev("sqrt(3^2+4^2)"), 5);
  assert.equal(await ev("49 - 24"), 25);
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: "3^2+4^2=c^2", var: "c" }));
  assert.ok(/5/.test(sol), sol);
  log(`cas checks: ${out.cas}`);

  await call("scene_new", { title: "Pythagoras' theorem", audience: "middle" });
  await call("scene_settings", { audience: "middle" });

  const x0 = 330, y0 = 175, S = s * u, A = a * u, Bb = b * u;
  const P = (dx, dy) => [x0 + dx, y0 + dy];
  const tri = (id, pts) => call("shape_polygon", { id, points: pts, style: { color: HEX.A, fill: HEX.A, fill_opacity: 0.5, width: 3 } });
  const ids1 = [], ids2 = [];
  const T1 = [
    ["p1", [P(0, 0), P(A, 0), P(0, Bb)]],
    ["p2", [P(A, 0), P(S, 0), P(S, A)]],
    ["p3", [P(S, A), P(S, S), P(Bb, S)]],
    ["p4", [P(Bb, S), P(0, S), P(0, Bb)]],
  ];
  for (const [id, pts] of T1) { await tri(id, pts); ids1.push(id); }
  await call("shape_polygon", { id: "csq", points: [P(A, 0), P(S, A), P(Bb, S), P(0, Bb)], style: { color: HEX.B, fill: HEX.B, fill_opacity: 0.45, width: 3 } });
  ids1.push("csq");
  await call("shape_polygon", { id: "frame", points: [P(0, 0), P(S, 0), P(S, S), P(0, S)], style: { color: HEX.muted, width: 3 } });
  await call("text_math", { id: "csqL", tex: `\\color{${HEX.B}}{c^2}`, at: [x0 + S / 2, y0 + S / 2], size: 52 });
  const T2 = [
    ["q1", [P(A, 0), P(S, 0), P(S, A)]],
    ["q2", [P(A, 0), P(A, A), P(S, A)]],
    ["q3", [P(0, A), P(A, S), P(0, S)]],
    ["q4", [P(0, A), P(A, A), P(A, S)]],
  ];
  for (const [id, pts] of T2) { await tri(id, pts); ids2.push(id); }
  await call("shape_polygon", { id: "asq", points: [P(0, 0), P(A, 0), P(A, A), P(0, A)], style: { color: HEX.C, fill: HEX.C, fill_opacity: 0.45, width: 3 } });
  await call("shape_polygon", { id: "bsq", points: [P(A, A), P(S, A), P(S, S), P(A, S)], style: { color: HEX.good, fill: HEX.good, fill_opacity: 0.45, width: 3 } });
  ids2.push("asq", "bsq");
  await call("text_math", { id: "asqL", tex: `\\color{${HEX.C}}{a^2}`, at: [x0 + A / 2, y0 + A / 2], size: 44 });
  await call("text_math", { id: "bsqL", tex: `\\color{${HEX.good}}{b^2}`, at: [x0 + A + (S - A) / 2, y0 + A + (S - A) / 2], size: 44 });
  await call("text_math", { id: "side", tex: "a + b", at: [x0 + S / 2, y0 - 28], size: 32, color: HEX.muted });
  await call("text_math", { id: "eq1", tex: `\\color{${HEX.B}}{c^2} = (a+b)^2 - 4 \\cdot \\tfrac{1}{2}ab`, at: [905, 300], size: 40 });
  await call("text_math", { id: "eq2", tex: `\\color{${HEX.C}}{a^2} + \\color{${HEX.good}}{b^2} = (a+b)^2 - 4 \\cdot \\tfrac{1}{2}ab`, at: [905, 390], size: 40 });
  await call("text_math", { id: "final", tex: `\\color{${HEX.C}}{a^2} + \\color{${HEX.good}}{b^2} = \\color{${HEX.B}}{c^2}`, at: [640, 330], size: 96 });
  await call("text_math", { id: "num", tex: `3^2 + 4^2 = 9 + 16 = 25 = 5^2`, at: [640, 470], size: 56, color: HEX.muted });

  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });

  const sb = await call("lesson_storyboard", {
    title: "Pythagoras' theorem",
    audience: "middle",
    append: true, title_card: true, recap: false,
    beats: [
      { title: "Squares on the sides", caption: "Draw a square on each side of a right triangle: the two small squares add up to the big one.",
        recipe: { name: "pythagoras", args: { a, b, color: HEX.A, accent: HEX.B, speed: 1.2 } } },
      { title: "Proof: four triangles", caption: "Put four copies of the triangle in a square of side $a+b$. The gap in the middle is a tilted square, $c^2$.",
        steps: [fi("frame", 0.2), fi("side", 0.2), ...ids1.map((i, k) => fi(i, 0.6 + k * 0.25, 0.5)), fi("csqL", 1.8), wr("eq1", 2.2, 1.6)] },
      { title: "Slide them", caption: "Slide the same four triangles into two rectangles. The gap is now $a^2 + b^2$.",
        steps: [...ids1.map((i) => fo(i, 0)), fo("csqL", 0), fo("eq1", 0), ...ids2.map((i, k) => fi(i, 0.6 + k * 0.2, 0.5)), fi("asqL", 1.6), fi("bsqL", 1.6), wr("eq2", 2.0, 1.6)] },
      { title: "So", caption: "Same square, same triangles, so the gaps match: $a^2 + b^2 = c^2$. Try 3, 4, 5: $9 + 16 = 25$.",
        steps: [...ids2.map((i) => fo(i, 0)), fo("asqL", 0), fo("bsqL", 0), fo("eq2", 0), fo("frame", 0), fo("side", 0), wr("final", 0.6, 1.4), wr("num", 2.2, 1.6)] },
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
    await call("scene_save", { path: "projects/maths/curriculum-v2/m06/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v2/m06.mp4" });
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
  writeFileSync("/tmp/m06v2-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
