// m06 (v3): Pythagoras' theorem. Only MCP tool calls.
//   node projects/maths/curriculum-v3/m06/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sheetOnly = process.argv.includes("--sheet-only");
mkdirSync(join(root, "exports/curriculum-v3"), { recursive: true });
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
const a = 3, b = 4, u = 58, S = (a + b) * u, A = a * u, Bb = b * u;

try {
  await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Pythagoras' theorem", audience: "middle school" } });
  for (const uri of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri }); log(uri, JSON.stringify(r).length); }
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "anim", "timeline", "math", "geometry", "recipes", "lesson", "output"] });

  const ev = async (expr) => { out.cas++; return Number(await call("cas", { op: "evaluate", expr })); };
  const same = async (p, q) => { out.cas++; const r = String(await call("cas", { op: "equivalent", expr: p, other: q })); assert.ok(/^equivalent/i.test(r), `${p} vs ${q}: ${r}`); };
  await same("(a+b)^2 - 4*(a*b/2)", "a^2+b^2");
  await same("a^2 + b^2 + 4*(a*b/2)", "(a+b)^2");
  await same("(a+b)^2", "a^2+2*a*b+b^2");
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

  // --- geometry (canvas 1280x720) ---
  const x0 = 150, y0 = 140;
  const P = (dx, dy) => [x0 + dx, y0 + dy];
  // pinwheel arrangement (gap = tilted c^2)
  const T1 = {
    p1: [P(0, 0), P(A, 0), P(0, Bb)],
    p2: [P(A, 0), P(S, 0), P(S, A)],
    p3: [P(S, A), P(S, S), P(Bb, S)],
    p4: [P(Bb, S), P(0, S), P(0, Bb)],
  };
  const bbox = (pts) => { const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]); return [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2]; };
  const key = (pts) => pts.map((p) => `${Math.round(p[0])},${Math.round(p[1])}`).sort().join("|");
  // screen-CCW turn by k*90 about bbox centre (y points down)
  const turn = (pts, k) => { const [cx, cy] = bbox(pts); return pts.map(([x, y]) => { let dx = x - cx, dy = y - cy; for (let i = 0; i < k; i++) { const nx = dy, ny = -dx; dx = nx; dy = ny; } return [cx + dx, cy + dy]; }); };
  const shift = (pts, to) => { const [cx, cy] = bbox(pts); return pts.map(([x, y]) => [x - cx + to[0], y - cy + to[1]]); };
  // two-rectangle arrangement: choose a diagonal per rectangle so a pure turn+move maps every p to a q
  const R1 = [P(A, 0), P(S, 0), P(S, A), P(A, A)];     // top-right (b wide, a tall)
  const R2 = [P(0, A), P(A, A), P(A, S), P(0, S)];     // bottom-left (a wide, b tall)
  const diags = (R) => [[R[0], R[1], R[2]], [R[0], R[2], R[3]]].flatMap((t) => [t, [R[1], R[2], R[3]], [R[0], R[1], R[3]]]).slice(0, 0);
  const halves = (R) => [[R[0], R[1], R[2]], [R[0], R[2], R[3]], [R[0], R[1], R[3]], [R[1], R[2], R[3]]];
  // each rectangle is split by a diagonal into two triangles
  const split = (R) => [[[R[0], R[1], R[2]], [R[0], R[2], R[3]]], [[R[1], R[2], R[3]], [R[1], R[3], R[0]]]];
  let plan = null;
  const ids = Object.keys(T1);
  for (const s1 of split(R1)) for (const s2 of split(R2)) {
    const qs = [...s1, ...s2];
    // assign each p to a distinct q with a rotation
    const used = new Set(); const res = [];
    const rec = (i) => {
      if (i === 4) return true;
      for (let j = 0; j < 4; j++) if (!used.has(j)) for (let k = 0; k < 4; k++) {
        const m = shift(turn(T1[ids[i]], k), bbox(qs[j]));
        if (key(m) === key(qs[j])) { used.add(j); res[i] = { to: bbox(qs[j]), angle: k * 90, q: qs[j] }; if (rec(i + 1)) return true; used.delete(j); }
      }
      return false;
    };
    if (!plan && rec(0)) plan = { res: [...res], qs };
  }
  assert.ok(plan, "no turn+move arrangement found");
  log("plan:", JSON.stringify(plan.res.map((r) => [r.to, r.angle])));

  const triStyle = { color: HEX.C, fill: HEX.C, fill_opacity: 0.55, width: 3 };
  for (const id of ids) await call("shape_polygon", { id, points: T1[id], style: triStyle });
  await call("shape_polygon", { id: "csq", points: [P(A, 0), P(S, A), P(Bb, S), P(0, Bb)], style: { color: HEX.B, fill: HEX.B, fill_opacity: 0.5, width: 3 } });
  await call("shape_polygon", { id: "frame", points: [P(0, 0), P(S, 0), P(S, S), P(0, S)], style: { color: HEX.muted, width: 3 } });
  await call("text_math", { id: "csqL", tex: `\\color{${HEX.B}}{c^2}`, at: [x0 + S / 2, y0 + S / 2], size: 60 });
  await call("shape_polygon", { id: "asq", points: [P(0, 0), P(A, 0), P(A, A), P(0, A)], style: { color: HEX.A, fill: HEX.A, fill_opacity: 0.5, width: 3 } });
  await call("shape_polygon", { id: "bsq", points: [P(A, A), P(S, A), P(S, S), P(A, S)], style: { color: HEX.good, fill: HEX.good, fill_opacity: 0.5, width: 3 } });
  await call("text_math", { id: "asqL", tex: `\\color{${HEX.A}}{a^2}`, at: [x0 + A / 2, y0 + A / 2], size: 52 });
  await call("text_math", { id: "bsqL", tex: `\\color{${HEX.good}}{b^2}`, at: [x0 + A + (S - A) / 2, y0 + A + (S - A) / 2], size: 52 });
  await call("text_math", { id: "side", tex: "a + b", at: [x0 + S / 2, y0 - 30], size: 36, color: HEX.muted });
  const ex = 940;
  await call("text_math", { id: "eq1", tex: `\\color{${HEX.B}}{c^2} = (a+b)^2 - 4 \\cdot \\tfrac{1}{2}ab`, at: [ex, 300], size: 44 });
  await call("text_math", { id: "eq2", tex: `\\color{${HEX.A}}{a^2} + \\color{${HEX.good}}{b^2} = (a+b)^2 - 4 \\cdot \\tfrac{1}{2}ab`, at: [ex, 300], size: 40 });
  await call("text_math", { id: "same", tex: `\\text{same square, same triangles}`, at: [ex, 400], size: 34, color: HEX.muted });
  await call("text_math", { id: "final", tex: `\\color{${HEX.A}}{a^2} + \\color{${HEX.good}}{b^2} = \\color{${HEX.B}}{c^2}`, at: [640, 300], size: 110 });
  await call("text_math", { id: "num", tex: `3^2 + 4^2 = 9 + 16 = 25 = 5^2`, at: [640, 450], size: 60, color: HEX.muted });

  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1) => ({ tool: "anim_write", args: { target, duration }, at });
  // workaround: `rearrange` is not allowed inside storyboard steps, so pieces move with anim_move + anim_rotate
  const mv = (target, to, at, duration, angle = 0) => [
    { tool: "anim_move", args: { target, to, duration }, at },
    ...(angle ? [{ tool: "anim_rotate", args: { target, angle: angle > 180 ? angle - 360 : angle, duration }, at }] : []),
  ];
  const pile = { p1: [ex - 130, 290], p2: [ex + 130, 290], p3: [ex - 130, 490], p4: [ex + 130, 490] };

  const beats = [
    { title: "Squares on the sides", caption: "Draw a square on each side of a right triangle: the two small squares add up to the big one.",
      recipe: { name: "pythagoras", args: { a, b, color: HEX.A, accent: HEX.B, speed: 1.7, at: [640, 340], size: [1180, 500] } } },
    { title: "Proof: four triangles", caption: "Take four copies of the triangle and drop them into a square of side $a+b$.",
      steps: [
        ...ids.flatMap((i) => mv(i, pile[i], 0, 0.05)),
        fi("frame", 0.2), fi("side", 0.2),
        ...ids.map((i, k) => fi(i, 0.4 + k * 0.15, 0.4)),
        ...ids.flatMap((i, k) => mv(i, bbox(T1[i]), 1.8 + k * 0.3, 1.2)),
      ] },
    { title: "The gap is c squared", caption: "What is left in the middle is a tilted square. Its side is $c$, so its area is $c^2$.",
      steps: [fi("csq", 0.2, 0.7), fi("csqL", 0.9), wr("eq1", 1.6, 1.6)] },
    { title: "Slide them", caption: "Slide and turn the same four triangles into two rectangles. The gap is now two squares.",
      steps: [
        fo("csq", 0), fo("csqL", 0),
        ...ids.flatMap((i, k) => mv(i, plan.res[k].to, 0.5 + k * 0.35, 1.6, plan.res[k].angle)),
        fi("asq", 3.0, 0.7), fi("bsq", 3.0, 0.7), fi("asqL", 3.4), fi("bsqL", 3.4),
        fo("eq1", 3.4), wr("eq2", 3.9, 1.8), fi("same", 5.0),
      ] },
    { title: "So", caption: "The big square and the triangles never changed, so the gaps match: $a^2 + b^2 = c^2$.",
      steps: [...ids.map((i) => fo(i, 0)), fo("asq", 0), fo("bsq", 0), fo("asqL", 0), fo("bsqL", 0), fo("eq2", 0), fo("same", 0), fo("frame", 0), fo("side", 0), wr("final", 0.6, 1.4), wr("num", 2.2, 1.6)] },
  ];
  const sb = await call("lesson_storyboard", { title: "Pythagoras' theorem", audience: "middle", append: true, title_card: true, recap: false, beats });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 400)}`);

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1800) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {}); log(`autofix: ${fx.summary ?? ""}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 12 }); log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  await lintLog("after retime");
  const fx2 = await call("lesson_autofix", {}); log(`autofix2: ${fx2.summary ?? ""}`);
  const l2 = await lintLog("final");
  out.clean = !!l2.data?.clean;
  writeFileSync(join(here, "lint.json"), JSON.stringify(l2.data ?? l2, null, 1));
  const sum = await call("scene_summary", {});
  out.duration = sum.data?.duration;
  log(`duration: ${out.duration}s`);

  const sheet = await c.raw("render_contact_sheet", { frames: 20, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/m06/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/m06.mp4" });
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
  writeFileSync("/tmp/m06v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
