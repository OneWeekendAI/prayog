// v3 h03: Chain rule and product rule (audience: higher, as v2). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../../taylor/mcp.mjs";

const here = join(root, "projects/maths/curriculum-v3/h03");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 800) : JSON.stringify(r).slice(0, 800) });
  return r;
};
const BVS = Number(process.env.BVS ?? 4);
const sheetOnly = process.argv.includes("--sheet-only");
try {
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "recipes", "output"] });
  // ---- CAS
  const cas = (a) => call("cas", a);
  const ok = (s) => /true|equivalent|yes/i.test(String(s)) && !/not/i.test(String(s));
  const num = async (expr, vars) => Number(await cas({ op: "evaluate", expr, vars }));
  const d1 = String(await cas({ op: "derivative", expr: "(x^2)^3" }));
  assert.ok(ok(await cas({ op: "equivalent", expr: d1, other: "6*x^5" })), "d (x^2)^3");
  assert.ok(ok(await cas({ op: "equivalent", expr: "3*(x^2)^2*(2*x)", other: d1 })), "chain structure");
  assert.ok(Math.abs((await num("2*x", { x: 1 })) * (await num("3*u^2", { u: 1 })) - 6) < 1e-9, "rates 2*3=6");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "x*sin(x)" })), other: "sin(x)+x*cos(x)" })), "d x sin x");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "expand", expr: "(f+a)*(g+b)-f*g" })), other: "g*a+f*b+a*b" })), "area model");
  assert.ok(ok(await cas({ op: "equivalent", expr: String(await cas({ op: "derivative", expr: "sin(x^2)" })), other: "2*x*cos(x^2)" })), "sin(x^2)");
  log("CAS ok");
  const cas_n = 6;

  await call("scene_new", { title: "Chain rule and product rule" });
  await call("scene_settings", { audience: "higher" });
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.5) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const pu = (target, at = 0) => ({ tool: "anim_pulse", args: { target, duration: 0.7 }, at });
  const hl = (target, at = 0, color) => ({ tool: "anim_highlight", args: { target, duration: 1.0, ...(color ? { color } : {}) }, at });
  const col = (r, t) => `\\color{${r}}{${t}}`;
  const beat = (id, caption, steps, min_duration) => call("timeline_beat", { id, caption, steps, min_duration, start: id === "C1" ? 0 : "end" });

  // chain: machines in series, a stick stretched x2 then x3
  const Y = 110, SY = 340, SX = 80;
  await call("text_math", { id: "x_in", tex: "x", at: [100, Y], size: 76 });
  await call("shape_arrow", { id: "ar1", from: [145, Y], to: [235, Y], style: { color: "muted", width: 5 } });
  await call("shape_rect", { id: "box1", at: [330, Y], width: 190, height: 120, style: { color: "a", width: 6 } });
  await call("text_math", { id: "box1_t", tex: col("a", "(\\,\\cdot\\,)^2"), at: [330, Y], size: 68 });
  await call("shape_arrow", { id: "ar2", from: [435, Y], to: [505, Y], style: { color: "muted", width: 5 } });
  await call("text_math", { id: "u_mid", tex: "x^2", at: [570, Y], size: 76 });
  await call("shape_arrow", { id: "ar3", from: [630, Y], to: [695, Y], style: { color: "muted", width: 5 } });
  await call("shape_rect", { id: "box2", at: [790, Y], width: 190, height: 120, style: { color: "warn", width: 6 } });
  await call("text_math", { id: "box2_t", tex: col("warn", "(\\,\\cdot\\,)^3"), at: [790, Y], size: 68 });
  await call("shape_arrow", { id: "ar4", from: [895, Y], to: [955, Y], style: { color: "muted", width: 5 } });
  await call("text_math", { id: "x_out", tex: "(x^2)^3", at: [1080, Y], size: 76 });
  await call("text_math", { id: "r1", tex: col("a", "g'(1)=2"), at: [330, 215], size: 56 });
  await call("text_math", { id: "r2", tex: col("warn", "f'(1)=3"), at: [790, 215], size: 56 });
  await call("shape_rect", { id: "stick", at: [SX + 45, SY], width: 90, height: 10, style: { color: "primary", fill: "primary", fill_opacity: 0.85, width: 2 } });
  await call("shape_rect", { id: "stick0", at: [SX + 45, SY], width: 90, height: 10, style: { color: "muted", width: 3, dash: true } });
  await call("text_math", { id: "l_dx", tex: "dx", at: [SX + 45, 450], size: 66 });
  await call("text_math", { id: "l_du", tex: col("a", "2\\,dx"), at: [SX + 90, 450], size: 66 });
  await call("text_math", { id: "l_dy", tex: col("warn", "6\\,dx"), at: [SX + 270, 450], size: 66 });
  await call("text_math", { id: "chain", tex: `\\frac{d}{dx}f(g(x))=${col("warn", "f'(g(x))")}\\cdot ${col("a", "g'(x)")}`, at: [640, 520], size: 66 });
  await call("text_math", { id: "worked", tex: `=${col("warn", "3(x^2)^2")}\\cdot ${col("a", "2x")}=6x^5`, at: [640, 615], size: 56 });
  const sc = (f, at) => ({ tool: "anim_scale", args: { target: "stick", factor: f, about: [SX, SY], duration: 1.4 }, at });

  await beat("C1", "Feed a tiny nudge $dx$ through two machines: square, then cube.", [
    fi("x_in", 0, 0.3), fi("ar1", 0, 0.3), fi("box1", 0, 0.3), fi("box1_t", 0, 0.3), fi("ar2", 0.3, 0.3), fi("u_mid", 0.3, 0.3), fi("ar3", 0.6, 0.3), fi("box2", 0.6, 0.3), fi("box2_t", 0.6, 0.3), fi("ar4", 0.9, 0.3), fi("x_out", 0.9, 0.3),
    fi("stick", 1.3, 0.5), fi("stick0", 1.3, 0.5), fi("l_dx", 1.3, 0.5), pu("stick", 1.9),
  ], 4.5);
  await beat("C2", "The first machine stretches the nudge by $g'=2$.", [
    fi("r1", 0, 0.5), hl("box1", 0.3), sc(2, 0.8), fo("l_dx", 0.8, 0.4), fi("l_du", 1.8, 0.5),
  ], 5);
  await beat("C3", "The second stretches it again by $f'=3$: total $2\\cdot 3=6$.", [
    fi("r2", 0, 0.5), hl("box2", 0.3, "warn"), sc(3, 0.8), fo("l_du", 0.8, 0.4), fi("l_dy", 1.8, 0.5),
  ], 5);
  await beat("C4", "Rates multiply: $\\frac{d}{dx}f(g(x))=f'(g(x))\\,g'(x)$.", [fi("chain", 0, 0.8), hl("chain", 1.3)], 5);
  await beat("C5", "Here $3(x^2)^2\\cdot 2x=6x^5$, which is $6$ at $x=1$.", [fi("worked", 0, 0.9), pu("stick", 1.2)], 5);

  // product rule: big rectangle, strips slide out of it
  const cx = 340, cy = 400, W = 460, H = 300, dw = 100, dh = 80, RX = 990;
  await call("shape_rect", { id: "rect_fg", at: [cx, cy], width: W, height: H, style: { color: "primary", fill: "primary", fill_opacity: 0.25, width: 5 } });
  await call("shape_rect", { id: "rect_df", at: [cx + W / 2 - dw / 2, cy], width: dw, height: H, style: { color: "a", fill: "a", fill_opacity: 0.6, width: 3 } });
  await call("shape_rect", { id: "rect_dg", at: [cx, cy - H / 2 + dh / 2], width: W, height: dh, style: { color: "warn", fill: "warn", fill_opacity: 0.6, width: 3 } });
  await call("shape_rect", { id: "rect_c", at: [cx + W / 2 + dw / 2, cy - H / 2 - dh / 2], width: dw, height: dh, style: { color: "muted", fill: "muted", fill_opacity: 0.6, width: 2 } });
  await call("text_math", { id: "p_f", tex: "f", at: [cx, cy + H / 2 + 50], size: 70 });
  await call("text_math", { id: "p_g", tex: "g", at: [cx - W / 2 - 50, cy], size: 70 });
  await call("text_math", { id: "p_df", tex: col("a", "df"), at: [cx + W / 2 + dw / 2, cy + H / 2 + 50], size: 62 });
  await call("text_math", { id: "p_dg", tex: col("warn", "dg"), at: [cx - W / 2 - 55, cy - H / 2 - dh / 2], size: 62 });
  await call("text_math", { id: "p_area", tex: "f\\cdot g", at: [cx - 20, cy], size: 96 });
  await call("text_math", { id: "p_q", tex: `\\frac{d}{dx}(fg)=\\,?`, at: [RX, 330], size: 92 });
  await call("text_math", { id: "p_rule", tex: `(fg)'=${col("a", "f'g")}+${col("warn", "fg'")}`, at: [RX, 150], size: 68 });
  await call("text_math", { id: "p_strips", tex: `${col("a", "g\\,df")}+${col("warn", "f\\,dg")}`, at: [RX, 285], size: 72 });
  await call("text_math", { id: "p_corner", tex: `${col("muted", "df\\,dg")}\\to 0`, at: [RX, 420], size: 72 });
  await call("text_math", { id: "p_ex", tex: `(x\\sin x)'=${col("a", "\\sin x")}+${col("warn", "x\\cos x")}`, at: [RX, 560], size: 46 });
  const hide = ["x_in", "ar1", "box1", "box1_t", "ar2", "u_mid", "ar3", "box2", "box2_t", "ar4", "x_out", "r1", "r2", "stick", "stick0", "l_dx", "l_du", "l_dy", "chain", "worked"];
  const mv = (target, by, at) => ({ tool: "anim_move", args: { target, by, duration: 0.9 }, at });
  await beat("P1", "A rectangle with sides $f$ and $g$ has area $fg$.", [
    ...hide.map((t) => fo(t, 0, 0.5)), fi("rect_fg", 0.7, 0.6), fi("p_f", 0.7, 0.5), fi("p_g", 0.7, 0.5), fi("p_area", 1.0, 0.5), fi("p_q", 1.2, 0.6),
  ], 5);
  await beat("P2", "Nudge both sides: the width grows by $df$, the height by $dg$.", [
    fi("rect_df", 0, 0.5), mv("rect_df", [dw, 0], 0), fi("p_df", 0.5, 0.6), pu("rect_df", 1.0),
    fi("rect_dg", 1.8, 0.5), mv("rect_dg", [0, -dh], 1.8), fi("p_dg", 2.3, 0.6), pu("rect_dg", 2.8),
  ], 6);
  await beat("P3", "Two strips light up: $g\\,df$ and $f\\,dg$.", [
    fo("p_q", 0, 0.4), fi("p_strips", 0.2, 0.7), pu("rect_df", 0.3), pu("rect_dg", 1.0),
  ], 5);
  await beat("P4", "The corner $df\\,dg$ is tiny and vanishes.", [
    fi("rect_c", 0, 0.5), fi("p_corner", 0.3, 0.6), { tool: "anim_scale", args: { target: "rect_c", factor: 0.05, duration: 1.2 }, at: 1.2 }, fo("rect_c", 2.2, 0.4),
  ], 5);
  await beat("P5", "So $(fg)'=f'g+fg'$.", [fi("p_rule", 0, 0.8), hl("p_rule", 1.0)], 5);
  await beat("P6", "Example: $(x\\sin x)'=\\sin x+x\\cos x$.", [fi("p_ex", 0, 0.9)], 5);

  // recap: mini machine chain + rectangle beside both rules
  const MY = 215;
  await call("text_math", { id: "rc_h1", tex: "\\text{Chain}", at: [RX, 110], size: 56, color: "muted" });
  await call("text_math", { id: "m_dx", tex: "dx", at: [775, MY], size: 48 });
  await call("shape_arrow", { id: "m_a1", from: [805, MY], to: [845, MY], style: { color: "muted", width: 4 } });
  await call("shape_rect", { id: "m_b1", at: [915, MY], width: 100, height: 70, style: { color: "a", width: 5 } });
  await call("text_math", { id: "m_t1", tex: col("a", "\\times 2"), at: [915, MY], size: 44 });
  await call("shape_arrow", { id: "m_a2", from: [970, MY], to: [1010, MY], style: { color: "muted", width: 4 } });
  await call("shape_rect", { id: "m_b2", at: [1080, MY], width: 100, height: 70, style: { color: "warn", width: 5 } });
  await call("text_math", { id: "m_t2", tex: col("warn", "\\times 3"), at: [1080, MY], size: 44 });
  await call("shape_arrow", { id: "m_a3", from: [1135, MY], to: [1175, MY], style: { color: "muted", width: 4 } });
  await call("text_math", { id: "m_out", tex: "6\\,dx", at: [1215, MY], size: 48 });
  await call("text_math", { id: "rc_chain", tex: `\\frac{d}{dx}f(g(x))=${col("warn", "f'(g(x))")}\\,${col("a", "g'(x)")}`, at: [RX, 330], size: 50 });
  await call("text_math", { id: "rc_h2", tex: "\\text{Product}", at: [RX, 450], size: 56, color: "muted" });
  await call("text_math", { id: "rc_prod", tex: `(fg)'=${col("a", "f'g")}+${col("warn", "fg'")}`, at: [RX, 560], size: 72 });
  await beat("R1", "Chain: multiply the rates. Product: add the two strips.", [
    ...["p_strips", "p_corner", "p_ex", "p_rule"].map((t) => fo(t, 0, 0.5)),
    fi("rc_h1", 0.6, 0.5), ...["m_dx", "m_a1", "m_b1", "m_t1", "m_a2", "m_b2", "m_t2", "m_a3", "m_out"].map((t, i) => fi(t, 0.6 + i * 0.2, 0.4)), fi("rc_chain", 2.4, 0.8),
    fi("rc_h2", 3.4, 0.5), fi("rc_prod", 3.4, 0.8), pu("rect_df", 4.0), pu("rect_dg", 4.6),
  ], 8);

  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 2500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 400)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? ""}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 2 && !l2.data?.clean; i++) {
    await call("lesson_autofix", {});
    l2 = await lintLog(`autofix pass ${i + 2}`);
  }
  const l3 = await call("lint_scene", {});
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  writeFileSync(join(here, "lint.json"), JSON.stringify(l3.data ?? l3, null, 1));
  const sheet = await c.raw("render_contact_sheet", { frames: 24, width: 2400 });
  const img = sheet.content.find((x) => x.type === "image");
  if (img) writeFileSync(join(here, "contact-sheet.png"), Buffer.from(img.data, "base64"));
  let exported = false;
  if (!sheetOnly) {
    await call("scene_save", { path: "projects/maths/curriculum-v3/h03/scene.json" });
    const vid = await call("export_video", { format: "mp4", preset: "720p", fps: 30, path: "exports/curriculum-v3/h03.mp4" });
    log(`video: ${JSON.stringify(vid).slice(0, 300)}`);
    exported = !!(vid.path || vid.data?.path || vid.frames);
  }
  writeFileSync(join(here, "result.json"), JSON.stringify({ id: "h03", topic: "Chain rule and product rule", pass: !!l3.data?.clean, lint_clean: !!l3.data?.clean, cas_checked: true, exported, duration_s: sum.data?.duration, workarounds: 2, visual_score: null, builder_visual_score: BVS, coordinator_note: null, vs_v2: null, gaps: [{ severity: "low", tool: "function_box", summary: "Machines in series hand-built from rect/arrow/text: function_box has no chaining of two machines and parts show from t=0" }, { severity: "low", tool: "timeline_beat", summary: "No clear-group between beats; chain objects faded out by id" }], notes: "Chain: two boxes with nudge bars growing x2 then x3 (g=x^2, f=u^3 at x=1). Product: f x g rectangle, strips light up, corner shrinks via anim_scale. Recap keeps rectangle beside both formulas." }, null, 1));
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync(join(here, "run-log.json"), JSON.stringify({ runLog }, null, 1));
  c.close();
}
