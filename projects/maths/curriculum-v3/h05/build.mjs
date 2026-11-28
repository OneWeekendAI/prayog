// h05 v3: u-substitution and area between curves. Only prayog-mcp tool calls after the prompt/resources read (see explore.mjs).
import { writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { connect } from "../../taylor/mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sheetOnly = process.argv.includes("--sheet-only");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const T = "#58c4dd", B = "#ffd166", P = "#ba68c8", G = "#83e377", M = "#c9ced6", U = "#ff8a65";

try {
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });

  // ---- CAS checks
  const cas = (a) => call("cas", a);
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not|false/i.test(String(s));
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const near = (a, b, t = 1e-9) => Math.abs(a - b) < t;
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "x^2+1" })), other: "2*x" })), "du = 2x dx");
  assert.ok(near(await num("x^2+1", { x: 0 }), 1) && near(await num("x^2+1", { x: 1 }), 2), "limits 1 and 2");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "2/3*u^(3/2)", var: "u" })), other: "sqrt(u)" })), "d/du (2/3)u^(3/2)");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "2/3*(x^2+1)^(3/2)" })), other: "2*x*sqrt(x^2+1)" })), "chain rule check in x");
  const sol = String(await cas({ op: "solve", expr: "2*x*sqrt(x^2+1) = 2*x", var: "x", lo: -1, hi: 1 }));
  log(`curves meet: ${sol}`);
  assert.ok(/0/.test(sol), "curves meet at x=0");
  const ex = String(await cas({ op: "expand", expr: "(2*x*sqrt(x^2+1)-2*x)" }));
  log(`expand: ${ex}`);
  assert.ok(ok(await cas({ op: "equivalent", expr: ex, other: "2*x*sqrt(x^2+1)-2*x" })), "split of the integrand");
  const F = (u) => num("2/3*u^(3/2)", { u });
  const I1 = (await F(2)) - (await F(1));
  assert.ok(near(I1, (2 / 3) * (2 * Math.SQRT2 - 1)), "I1 = 2/3 (2 sqrt2 - 1)");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "x^2" })), other: "2*x" })) && near((await num("x^2", { x: 1 })) - (await num("x^2", { x: 0 })), 1), "I2 = 1");
  assert.ok(ok(await cas({ op: "equivalent", expr: "2/3*(2*sqrt(2)-1)-1", other: "(4*sqrt(2)-5)/3" })), "A = (4 sqrt2 - 5)/3");
  assert.ok(near(await num("(4*sqrt(2)-5)/3", {}), 0.2190, 5e-4), "A ~ 0.219");
  for (const x of [0.1, 0.5, 1]) assert.ok((await num("2*x*sqrt(x^2+1)-2*x", { x })) > 0, `top above bottom at ${x}`);
  assert.ok(near(await num("2*sqrt(2)-2", {}), 0.8284, 5e-4) && near(await num("2*1*sqrt(1^2+1)-2*1", {}), await num("2*sqrt(2)-2", {})), "gap at x=1");
  assert.ok(near(I1, 1.2190, 5e-4), "I1 ~ 1.219 (both pictures)");
  log("CAS ok");

  // ---- audience first
  await call("scene_new", { title: "Area between curves with u-substitution" });
  await call("scene_settings", { audience: "higher" });

  const col = (hex, t) => `\\color{${hex}}{${t}}`;
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const wr = (target, at = 0, duration = 1.4) => ({ tool: "anim_write", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const hl = (target, parts, at, color = U, duration = 1.0) => ({ tool: "anim_highlight", args: { target, parts, color, duration }, at });

  await call("layout_axes", { id: "ax", x_range: [0, 1.2, 0.2], y_range: [0, 3, 1], rect: [70, 70, 620, 480], tick_format: "decimal" });
  await call("graph_function", { id: "gT", on: "ax", expr: "2*x*sqrt(x^2+1)", style: { color: T, width: 6 } });
  await call("graph_function", { id: "gB", on: "ax", expr: "2*x", style: { color: B, width: 6 } });
  await call("var_add", { name: "b", value: 0.001 });
  await call("graph_area", { id: "reg", graph: "gT", other: "gB", from: 0, to: "b", samples: 120, style: { fill: P, fill_opacity: 0.55, color: P, width: 0 } });
  await call("graph_vline", { id: "v1", on: "ax", x: 1, style: { color: M, width: 2, dash: "dashed" } });
  await call("text_math", { id: "lT", tex: col(T, "y=2x\\sqrt{x^2+1}"), at: [250, 170], size: 40 });
  await call("text_math", { id: "lB", tex: col(B, "y=2x"), at: [560, 470], size: 40 });
  await call("text_math", { id: "lA", tex: col("#e1bee7", "A"), at: [610, 250], size: 60 });

  await call("var_add", { name: "c", value: 0.001 });
  await call("var_add", { name: "d", value: 1.001 });
  await call("graph_area", { id: "reg2", graph: "gT", from: 0, to: "c", samples: 120, style: { fill: T, fill_opacity: 0.45, color: T, width: 0 } });
  await call("text_math", { id: "lx", tex: col("#ffffff", "\\approx 1.219"), at: [330, 400], size: 44 });
  await call("layout_axes", { id: "ax3", x_range: [0, 2.4, 0.5], y_range: [0, 1.6, 0.5], rect: [770, 50, 460, 250], tick_format: "decimal" });
  await call("graph_function", { id: "gU", on: "ax3", expr: "sqrt(x)", style: { color: U, width: 6 } });
  await call("graph_area", { id: "reg3", graph: "gU", from: 1, to: "d", samples: 80, style: { fill: U, fill_opacity: 0.5, color: U, width: 0 } });
  await call("text_math", { id: "lu", tex: col(U, "y=\\sqrt{u}"), at: [1000, 90], size: 36 });
  await call("text_math", { id: "lu2", tex: col("#ffffff", "\\approx 1.219"), at: [1060, 235], size: 38 });
  await call("text_math", { id: "ttl", tex: "\\text{Area between curves, with a substitution}", at: [640, 36], size: 40, color: "#ffffff" });
  const RX = 990;
  await call("text_math", { id: "chk", tex: `\\text{gap at }x=1:\\ ${col(P, "2\\sqrt{2}-2\\approx 0.83")}`, at: [RX, 500], size: 42 });
  await call("text_equation", { id: "q", tex: true, at: [RX, 270], size: 52, line_height: 150, lines: [`\\text{top: }${col(T, "2x\\sqrt{x^2+1}")}`, `\\text{bottom: }${col(B, "2x")}`] });
  await call("text_math", { id: "a0", tex: `A=\\int_0^1\\left(${col(T, "2x\\sqrt{x^2+1}")}-${col(B, "2x")}\\right)dx`, at: [RX, 200], size: 40 });
  await call("text_math", { id: "a1", tex: `=\\id{i1}{\\int_0^1 2x\\sqrt{x^2+1}\\,dx}-\\id{i2}{\\int_0^1 2x\\,dx}`, at: [RX, 330], size: 40 });
  await call("text_math", { id: "s0", tex: `${col(U, "u=x^2+1")}\\ \\Rightarrow\\ du=2x\\,dx`, at: [RX, 350], size: 42 });
  await call("text_math", { id: "s1", tex: `x=0\\mapsto u=1,\\quad x=1\\mapsto u=2`, at: [RX, 430], size: 36, color: M });
  await call("text_math", { id: "s2", tex: `\\int_0^1\\id{p1}{\\sqrt{x^2+1}}\\,\\id{p2}{2x\\,dx}=\\int_1^2\\sqrt{u}\\,du`, at: [RX, 520], size: 38 });
  await call("text_equation", { id: "e", tex: true, at: [RX, 420], size: 44, line_height: 100, align_on: "=", lines: [`\\int_1^2\\sqrt{u}\\,du=\\left[\\tfrac{2}{3}u^{3/2}\\right]_1^2`, `=\\tfrac{2}{3}\\left(2\\sqrt{2}-1\\right)`] });
  await call("text_math", { id: "e2", tex: `\\int_0^1 2x\\,dx=\\left[x^2\\right]_0^1=1`, at: [RX, 570], size: 44 });
  await call("text_equation", { id: "f", tex: true, at: [RX, 330], size: 52, line_height: 150, align_on: "=", lines: [`A=\\tfrac{2}{3}\\left(2\\sqrt{2}-1\\right)-1`, `=${col(G, "\\dfrac{4\\sqrt{2}-5}{3}\\approx 0.219")}`] });

  await call("timeline_beat", { id: "S1", start: 0, caption: "Find the area between $y=2x\\sqrt{x^2+1}$ and the line $y=2x$ for $0\\le x\\le 1$.",
    steps: [fi("ax", 0, 0.01), fi("lT", 0, 0.01), fi("lB", 0, 0.01), fi("ttl", 0, 0.01), dr("gT", 0, 1.3), dr("gB", 0.9, 1.0), fi("q", 0, 0.2)], min_duration: 6 });
  await call("timeline_beat", { id: "S2", start: "end", caption: "Sweep the region: area is the integral of top minus bottom, split into two integrals.",
    steps: [fo("q", 0), fi("reg", 0.1, 0.3), { tool: "anim_tween_var", args: { var: "b", to: 1, duration: 2.2 }, at: 0.3 }, fi("v1", 2.2), fi("lA", 2.4), wr("a0", 2.6, 1.8), wr("a1", 4.6, 1.8)], min_duration: 8 });
  await call("timeline_beat", { id: "S3", start: "end", caption: "Substitute $u=x^2+1$, so $du=2x\\,dx$, and the limits $0,1$ become $1,2$.",
    steps: [fo("a0", 0), fo("a1", 0), fo("lA", 0), fo("reg", 0), fi("ax3", 0.2), fi("gU", 0.5), fi("lu", 0.8), wr("s0", 0.6, 1.6), wr("s1", 2.4, 1.4), wr("s2", 4.0, 2.0), hl("s2", ["p1"], 6.2), hl("s2", ["p2"], 6.8, B)], min_duration: 9 });
  await call("timeline_beat", { id: "S3b", start: "end", caption: "Same area, simpler shape: both pictures give $1.219$.",
    steps: [fi("reg2", 0, 0.3), { tool: "anim_tween_var", args: { var: "c", to: 1, duration: 2.4 }, at: 0.2 }, { tool: "anim_tween_var", args: { var: "d", to: 2, duration: 2.4 }, at: 0.2 }, fi("reg3", 0, 0.3), fi("lx", 2.6), fi("lu2", 2.6), { tool: "anim_pulse", args: { target: "reg2", duration: 0.8 }, at: 3.4 }, { tool: "anim_pulse", args: { target: "reg3", duration: 0.8 }, at: 3.4 }], min_duration: 6 });
  await call("timeline_beat", { id: "S4", start: "end", caption: "Now it is a power rule, and the straight line integrates to $1$.",
    steps: [fo("s0", 0), fo("s1", 0), fo("s2", 0), fo("lx", 0), fo("lu2", 0), fo("ax3", 0), fo("gU", 0), fo("reg3", 0), fo("lu", 0), fo("reg2", 0.2), fi("reg", 0.2), fi("lA", 0.2), wr("e", 0.6, 3.0), wr("e2", 4.0, 1.8)], min_duration: 8 });
  await call("timeline_beat", { id: "S5", start: "end", caption: "Subtract: $A=\\frac{4\\sqrt{2}-5}{3}\\approx 0.219$ square units.",
    steps: [fo("e", 0), fo("e2", 0), wr("f", 0.7, 3.0), { tool: "anim_pulse", args: { target: "reg", duration: 1.0 }, at: 4.2 }, hl("lA", undefined, 4.4, P)], min_duration: 7 });
  await call("timeline_beat", { id: "S6", start: "end", caption: "Sanity check: the gap grows from $0$ to $0.83$, so $0.22$ is plausible.",
    steps: [fi("chk", 0.4, 1.0), { tool: "anim_pulse", args: { target: "reg", duration: 1.0 }, at: 1.8 }], min_duration: 6 });

  // ---- quality loop
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2400) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 500)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);

  const sheetImg = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheetImg.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  else log(`contact sheet: ${c.text(sheetImg).slice(0, 300)}`);
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/h05/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/h05.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ runLog }, null, 1));
  c.close();
}
