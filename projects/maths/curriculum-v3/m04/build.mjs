// m04 (v3): Angle sum of a triangle. Built only through prayog-mcp tool calls.
//   node projects/maths/curriculum-v3/m04/build.mjs [--sheet-only]
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/m04");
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
  assert.equal(await ev(`100+30+50`), 180);
  out.cas++;
  const r = String(await call("cas", { op: "equivalent", expr: `${AL}+${BE}+(180-${AL}-${BE})`, other: "180" }));
  assert.ok(/true|equivalent|yes/i.test(r) && !/not/i.test(r), r);
  out.cas++;
  const sol = JSON.stringify(await call("cas", { op: "solve", expr: `${AL}+${BE}+x=180`, var: "x" }));
  assert.ok(/70/.test(sol), sol);
  log(`cas checks: ${out.cas}`);

  // ---------- geometry helpers (canvas, y down) ----------
  const RAD = Math.PI / 180;
  const P = [960, 540], R = 130, CEN = [640, 360];
  const COL = [HEX.A, HEX.B, HEX.C];
  const dir = (deg) => [Math.cos(deg * RAD), -Math.sin(deg * RAD)];
  const add = (p, d, k) => [p[0] + d[0] * k, p[1] + d[1] * k];
  const mkTri = (p, al, be) => {
    const ga = 180 - al - be, A = [200, 500], B = [660, 500];
    const AC = 460 * Math.sin(be * RAD) / Math.sin(ga * RAD);
    const C = add(A, dir(al), AC);
    return { p, al, be, ga, V: [A, B, C] };
  };
  const fi = (t, at, duration = 0.8) => ({ tool: "anim_fade_in", args: { target: t, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const pu = (target, at, factor = 1.15) => ({ tool: "anim_pulse", args: { target, factor }, at });
  const hl = (target, at, extra = {}) => ({ tool: "anim_highlight", args: { target, style: "box", ...extra }, at });
  const mkEq = (id, tex, at, size = 96) => ({ tool: "text_math", args: { id, tex, at, size, align: "center" }, at: 0 });
  const ang = (T) => [[0, T.al], [T.al, T.al + T.be], [T.al + T.be, 180]];            // destination spans
  const src = (T) => [[0, T.al], [180 - T.be, 180], [180 + T.al, 180 + T.al + T.ga]];  // spans at the corners
  const val = (T) => [T.al, T.be, T.ga];
  const lab = (id, deg, at, color, size = 34) => ({ tool: "text_math", args: { id, tex: `${deg}^\\circ`, at, size, align: "center", style: { color } }, at: 0 });
  // objects of the triangle (ghost wedges stay faint on the corners, movers fly to the line)
  const triObjs = (T) => {
    const s = [], p = T.p, sp = src(T), ds = ang(T);
    s.push({ tool: "shape_polygon", args: { id: `${p}_tri`, points: T.V, style: { color: "#d8dde6", width: 4, fill: "#2a2f3a", fill_opacity: 0.35 } }, at: 0 });
    for (let i = 0; i < 3; i++) {
      s.push({ tool: "shape_sector", args: { id: `${p}_g${i}`, center: T.V[i], radius: R, from_angle: sp[i][0], to_angle: sp[i][1], style: { color: COL[i], fill: COL[i], fill_opacity: 0.18, opacity: 0.45, width: 2 } }, at: 0 });
      const mid = (sp[i][0] + sp[i][1]) / 2, d = (sp[i][1] - sp[i][0]) < 40 ? 158 : 82;
      s.push(lab(`${p}_gl${i}`, val(T)[i], add(T.V[i], dir(mid), d), COL[i], 30));
      s.push({ tool: "shape_sector", args: { id: `${p}_m${i}`, center: T.V[i], radius: R, from_angle: sp[i][0], to_angle: sp[i][1], style: { color: COL[i], fill: COL[i], fill_opacity: 0.7, width: 2 } }, at: 0 });
      const dm = (ds[i][0] + ds[i][1]) / 2, dd = (ds[i][1] - ds[i][0]) < 40 ? 158 : 82;
      s.push(lab(`${p}_dl${i}`, val(T)[i], add(P, dir(dm), dd), "#ffffff", 32));
    }
    s.push({ tool: "shape_segment", args: { id: `${p}_ln`, from: [P[0] - R - 40, P[1]], to: [P[0] + R + 40, P[1]], style: { color: "#d8dde6", width: 4 } }, at: 0 });
    return s;
  };
  const triAnim = (T) => {
    const s = [], p = T.p, rot = [0, T.al + T.be - 180, T.be - 180];
    s.push(fi(`${p}_tri`, 0.1, 1));
    for (let i = 0; i < 3; i++) { s.push(fi(`${p}_g${i}`, 0.5)); s.push(fi(`${p}_gl${i}`, 0.5)); s.push(fi(`${p}_m${i}`, 0.5)); }
    s.push(fi(`${p}_ln`, 1.2));
    let t = 3;
    for (let i = 0; i < 3; i++) {
      if (rot[i]) { s.push({ tool: "anim_rotate", args: { target: `${p}_m${i}`, angle: rot[i], about: T.V[i], duration: 1.0 }, at: t }); t += 1.1; }
      s.push({ tool: "anim_move", args: { target: `${p}_m${i}`, by: [P[0] - T.V[i][0], P[1] - T.V[i][1]], duration: 1.4 }, at: t });
      t += 1.8;
    }
    for (let i = 0; i < 3; i++) s.push(fi(`${p}_dl${i}`, t + 0.2 * i, 0.6));
    return s;
  };
  const semi = (p) => [0, 1, 2].flatMap((i) => [`${p}_m${i}`, `${p}_dl${i}`]).concat([`${p}_ln`]);
  const tail = (p) => [`${p}_tri`, ...[0, 1, 2].flatMap((i) => [`${p}_g${i}`, `${p}_gl${i}`])];
  const toCentre = (p, at) => semi(p).map((t) => ({ tool: "anim_move", args: { target: t, by: [CEN[0] - P[0], CEN[1] - P[1]], duration: 1.2 }, at }));

  const T1 = mkTri("t1", AL, BE), T2 = mkTri("t2", 100, 30);
  const E = {
    sum: `\\color{${HEX.A}}{${AL}^\\circ} + \\color{${HEX.B}}{${BE}^\\circ} + \\color{${HEX.C}}{${GA}^\\circ} = \\color{${HEX.good}}{180^\\circ}`,
    gen: `\\angle A + \\angle B + \\angle C = 180^\\circ`,
    q: `\\color{${HEX.A}}{${AL}^\\circ} + \\color{${HEX.B}}{${BE}^\\circ} + \\color{${HEX.C}}{?} = 180^\\circ`,
    find: `180^\\circ - (${AL}^\\circ + ${BE}^\\circ) = \\color{${HEX.C}}{${GA}^\\circ}`,
  };
  // find-a-missing-angle beat: triangle with 50, 60 and ?
  const F = mkTri("f", AL, BE);
  const fSteps = [
    { tool: "shape_polygon", args: { id: "f_tri", points: F.V, style: { color: "#d8dde6", width: 4, fill: "#2a2f3a", fill_opacity: 0.35 } }, at: 0 },
    ...[0, 1, 2].flatMap((i) => {
      const sp = src(F)[i], mid = (sp[0] + sp[1]) / 2;
      return [
        { tool: "shape_sector", args: { id: `f_w${i}`, center: F.V[i], radius: R, from_angle: sp[0], to_angle: sp[1], style: { color: COL[i], fill: COL[i], fill_opacity: i === 2 ? 0.2 : 0.6, width: 2 } }, at: 0 },
        i < 2 ? lab(`f_l${i}`, val(F)[i], add(F.V[i], dir(mid), 82), "#ffffff", 32)
          : { tool: "text_math", args: { id: "f_q", tex: "?", at: add(F.V[2], dir(mid), 82), size: 64, align: "center", style: { color: HEX.C } }, at: 0 },
      ];
    }),
    lab("f_a", GA, add(F.V[2], dir(src(F)[2][0] / 2 + src(F)[2][1] / 2), 82), HEX.C, 40),
    mkEq("f_q1", E.q, [960, 300], 56),
    mkEq("f_q2", E.find, [960, 300], 46),
  ];
  const fAnim = [
    fi("f_tri", 0.1, 1), fi("f_w0", 0.6), fi("f_w1", 0.6), fi("f_w2", 0.6), fi("f_l0", 0.8), fi("f_l1", 0.8), fi("f_q", 0.8),
    fi("f_q1", 2.0, 0.8), pu("f_q", 3.2, 1.4),
    fo("f_q1", 5.2), fo("f_q", 5.2), fi("f_q2", 5.9, 0.8), fi("f_a", 6.2, 0.6), pu("f_a", 7.0, 1.3), hl("f_q2", 7.8),
  ];

  const sb = await call("lesson_storyboard", {
    title: "Angles of a triangle", audience: "middle", title_card: true, recap: false,
    beats: [
      { id: "tear", title: "Tear the corners", caption: "Tear off the three corners and line them up on a straight line.",
        steps: [...triObjs(T1), ...triAnim(T1)] },
      { id: "sum", title: "They make a straight line", caption: `The three corners fill the line: $${AL}^\\circ + ${BE}^\\circ + ${GA}^\\circ = 180^\\circ$.`,
        steps: [mkEq("sum", E.sum, [640, 520], 88), ...tail("t1").map((t) => fo(t, 0)), ...toCentre("t1", 0.3), fi("sum", 1.8), pu("sum", 3.0), hl("sum", 3.8)] },
      { id: "other", title: "A different triangle", caption: "A wide triangle: 100 + 30 + 50. The corners still fill the line.",
        steps: [...semi("t1").map((t) => fo(t, 0)), fo("sum", 0), ...triObjs(T2), ...triAnim(T2).map((s) => ({ ...s, at: s.at + 0.6 }))] },
      { id: "gen", title: "Every triangle", caption: "Any triangle, any shape: the angles always add up to $180^\\circ$.",
        steps: [mkEq("gen", E.gen, [640, 520], 88), ...tail("t2").map((t) => fo(t, 0)), ...toCentre("t2", 0.3), fi("gen", 1.8), pu("gen", 3.0)] },
      { id: "find", title: "Find a missing angle", caption: "Two angles known? Subtract from $180^\\circ$ to get the third.",
        steps: [...semi("t2").map((t) => fo(t, 0)), fo("gen", 0), ...fSteps, ...fAnim.map((s) => ({ ...s, at: s.at + 0.6 }))] },
    ],
  });
  log(`storyboard: ${JSON.stringify(sb).slice(0, 200)}`);
  // the storyboard fades every step-created object out at its beat end; drop those so objects persist across beats
  // and the last equation stays on screen to the final frame (my own explicit fades remain).
  const mine = (t) => /^(t1|t2|f)_|^(sum|gen)$/.test(t ?? "");
  const tl = await call("timeline_list", {});
  const autos = (tl.data?.actions ?? []).filter((a) => a.action === "fade_out" && mine(a.target) && (a.tags ?? []).some((g) => /^out\d+$/.test(g))).map((a) => a.id);
  log(`removing ${autos.length} beat-end fade-outs`);
  await call("timeline_remove", { ids: autos });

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

  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheet).slice(0, 300)}`);

  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/m04/scene.json" });
    writeFileSync(join(here, "lint.json"), JSON.stringify(l2));
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/m04.mp4" });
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
  writeFileSync("/tmp/m04v3-run.json", JSON.stringify({ runLog }, null, 1));
  c.close();
}
