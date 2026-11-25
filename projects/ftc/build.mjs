// Fundamental Theorem of Calculus lesson: end-to-end acceptance test of the MCP pipeline.
// Usage (repo root, after cargo build --release -p lemma-mcp, build-wasm, web build):
//   node projects/ftc/build.mjs              full run: CAS, live preview + Playwright, storyboard, low-level beats, lint loop, sheet, save, VTT, MP4
//   node projects/ftc/build.mjs --no-video   skip the MP4
//   node projects/ftc/build.mjs --no-preview skip the browser
import { copyFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "./mcp.mjs";

const here = join(root, "projects/ftc");
const argv = process.argv.slice(2);
const wantVideo = !argv.includes("--no-video");
const wantPreview = !argv.includes("--no-preview");
const c = await connect();
const runLog = [];
const log = (...a) => { console.log(...a); runLog.push(a.join(" ")); };
const call = async (name, args = {}) => {
  const r = await c.call(name, args);
  runLog.push({ name, args, r: typeof r === "string" ? r.slice(0, 1500) : JSON.stringify(r).slice(0, 1500) });
  return r;
};
const tryCall = async (name, args = {}) => {
  try { return { ok: true, r: await call(name, args) }; } catch (e) { log(`EXPECTED-OR-GAP ${name}: ${e.message.slice(0, 300)}`); return { ok: false, e: e.message }; }
};

// ---------------------------------------------------------------- maths
// f(t) = 0.5 t^2 - 2 t + 1, roots 2 -/+ sqrt 2; F(t) = t^3/6 - t^2 + t; A(x) = F(x) - F(0) = F(x)
const F_EXPR = "x^3/6 - x^2 + x";
const f_EXPR = "0.5*x^2 - 2*x + 1";
const R1 = 2 - Math.SQRT2, R2 = 2 + Math.SQRT2;
const fX = "(0.5*X^2 - 2*X + 1)";
const AX = "(X^3/6 - X^2 + X)";
const H = 0.001; // numeric slope of A, independent of f
const slopeA = `(((X+${H})^3/6 - (X+${H})^2 + (X+${H})) - ((X-${H})^3/6 - (X-${H})^2 + (X-${H})))/${2 * H}`;
const COL = { f: "a", A: "accent", pos: "good", neg: "bad", muted: "muted", tan: "warn" };

// ---------------------------------------------------------------- live preview harness
let browser, page, shots = [];
const canvasHash = async () => createHash("sha1").update(await page.evaluate(() => document.querySelector("canvas").toDataURL())).digest("hex").slice(0, 12);
const seek = async (t) => {
  await page.evaluate((t) => { const s = document.querySelector("input.scrub"); s.value = String(t); s.dispatchEvent(new Event("input", { bubbles: true })); }, t);
  await page.waitForTimeout(250);
};
const shot = async (tag, t = 3) => {
  if (!page) return null;
  await page.waitForTimeout(700); // SSE + repaint
  await seek(t);
  const badge = (await page.locator(".ui-badge").textContent())?.trim();
  const err = await page.locator(".ui-error").count() ? (await page.locator(".ui-error").textContent()) : "";
  const title = (await page.locator(".scene-title").textContent())?.trim();
  const timeTxt = (await page.locator(".time").textContent())?.trim();
  const hash = await canvasHash();
  await page.screenshot({ path: join(here, `live-${tag}.png`) });
  const s = { tag, badge, title, time: timeTxt, hash, err };
  shots.push(s);
  log(`live ${tag}: badge=${badge} title="${title}" ${timeTxt} hash=${hash}${err ? ` error="${err}"` : ""}`);
  return s;
};

try {
  // ============================================================ 0. orient (the make_lesson workflow, step 1-2)
  await call("help", {});
  await call("toolsets_list", {});
  await call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "recipes", "lesson", "output"] });

  // ============================================================ 1. math checks (prompt step 4)
  const chk = async (chain, range) => {
    const r = await call("math_check_steps", { chain, ...(range ? { range } : {}) });
    log(`check "${chain}": ${r.summary ?? JSON.stringify(r).slice(0, 200)}`);
    assert.ok(!/not|fail|differ/i.test(r.summary ?? "") || /all/i.test(r.summary ?? ""), `math_check_steps failed: ${JSON.stringify(r)}`);
    return r;
  };
  await chk(`d/dx (${F_EXPR}) = ${f_EXPR}`); // F' = f, the antiderivative (no integration in the CAS)
  await chk(`d/dx (${F_EXPR} - 0) = ${f_EXPR}`); // A' = f with A(x) = F(x) - F(0)
  await chk(`${f_EXPR} = 0.5*(x - 2)^2 - 1`); // vertex form: minimum -1 at t = 2
  const ev = async (expr, vars) => Number(await call("cas", { op: "evaluate", expr, vars }));
  const F4 = await ev(F_EXPR, { x: 4 }), F1 = await ev(F_EXPR, { x: 1 }), F0 = await ev(F_EXPR, { x: 0 });
  assert.ok(Math.abs(F4 + 4 / 3) < 1e-9 && Math.abs(F1 - 1 / 6) < 1e-9 && F0 === 0, `F(4)=${F4} F(1)=${F1}`);
  assert.ok(Math.abs(F4 - F1 + 1.5) < 1e-9);
  for (const r of [R1, R2]) assert.ok(Math.abs(await ev(f_EXPR, { x: r })) < 1e-9, `root ${r}`);
  // midpoint rule as an independent numeric check of the integral
  let acc = 0; const n = 20000; for (let i = 0; i < n; i++) { const t = 1 + (i + 0.5) * 3 / n; acc += (0.5 * t * t - 2 * t + 1) * 3 / n; }
  assert.ok(Math.abs(acc + 1.5) < 1e-6);
  const Amin = await ev(F_EXPR, { x: R2 }), A5 = await ev(F_EXPR, { x: 5 });
  log(`check: F(4) - F(1) = ${F4.toFixed(4)} - ${F1.toFixed(4)} = ${(F4 - F1).toFixed(4)} (midpoint rule ${acc.toFixed(6)}); A min ${Amin.toFixed(3)} at x=${R2.toFixed(3)}, A(5)=${A5.toFixed(3)}`);

  // ============================================================ 2. live preview, opened BEFORE building
  if (wantPreview) {
    const pv = await call("open_preview", { open_browser: false });
    const url = typeof pv === "string" ? pv.match(/http\S+/)[0] : (pv.url ?? pv.data?.url);
    log(`preview url: ${url}`);
    const req = createRequire(join(root, "web/package.json"));
    const { chromium } = req("playwright");
    browser = await chromium.launch();
    page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
    page.on("console", (m) => { if (m.type() === "error") log(`browser console error: ${m.text().slice(0, 200)}`); });
    await page.goto(url);
    await page.waitForSelector(".ui-badge");
    await page.waitForFunction(() => document.querySelector(".ui-badge")?.textContent?.includes("Live"), null, { timeout: 10000 }).catch(() => log("GAP: badge never reached Live within 10 s"));
    const st = await call("preview_status", {});
    log(`preview_status: ${JSON.stringify(st).slice(0, 300)}`);
    await shot("0-empty");
    await page.getByRole("button", { name: "Pause" }).click().catch(() => log("GAP: no Pause button"));
  }

  // ============================================================ 3. storyboard part (recipe beat + steps beat), prompt step 3/5
  const sb = await call("lesson_storyboard", {
    title: "The Fundamental Theorem of Calculus",
    beats: [
      {
        caption: "The signed area under f from 1 to 4 is a limit of Riemann sums: it settles at −1.5.",
        title: "Area as a limit",
        recipe: { name: "riemann_convergence", args: { f: f_EXPR, interval: [1, 4], n_steps: [4, 8, 16, 32] } },
      },
      {
        caption: "Computing a limit of sums every time is slow. Is there a shortcut?",
        title: "A shortcut?",
        steps: [
          { tool: "text_add", args: { id: "q_lim", text: "∫₁⁴ f(t) dt = lim Σ f(tᵢ) Δt", at: [640, 330], size: 44 } },
          { tool: "anim_write", args: { target: "q_lim", duration: 1.4 }, at: 0.3 },
          { tool: "text_add", args: { id: "q_ask", text: "…or can we skip the sums entirely?", at: [640, 420], size: 32 } },
          { tool: "anim_fade_in", args: { target: "q_ask" }, at: 2.0 },
        ],
      },
    ],
  });
  log(`storyboard: ${sb.summary ?? JSON.stringify(sb).slice(0, 300)}`);
  await shot("1-storyboard", 3);

  // The storyboard always appends a recap that repeats its captions. Our lesson continues, so remove it now.
  const recapIds = (await call("object_find", { text: "Recap" }));
  log(`recap objects: ${JSON.stringify(recapIds).slice(0, 300)}`);
  const sum0 = await call("scene_summary", {});
  const beatsSb = JSON.stringify(sum0).match(/"(recap[^"]*)"/g) ?? [];
  log(`recap-like ids in summary: ${[...new Set(beatsSb)].join(", ")}`);
  await tryCall("object_delete", { ids: ["recap_head", "recap_list", "recap_list_i0", "recap_list_i1", "beat6_caption"] });
  const tl = await call("timeline_list", {});
  log(`timeline tail: ${JSON.stringify(tl.data ?? tl).slice(-500)}`);
  const capFind = await tryCall("object_find", { kind: "text", text: "Recap" });
  log(`after recap delete: ${JSON.stringify(capFind.r ?? capFind.e).slice(0, 300)}`);
  const sum1 = await call("scene_summary", {});
  const sbEnd = sum1.data?.duration;
  log(`storyboard part ends at ${sbEnd}s`);

  // ============================================================ 4. low-level part: two panels
  await call("var_add", { name: "X", value: 0.001 });
  await call("var_add", { name: "XT", value: 0.001 }); // drives the trace of A separately, so the tangent beat can move X alone
  await call("layout_axes", { id: "fax", x_range: [0, 5, 1], y_range: [-1.5, 3.5, 1], rect: [60, 110, 560, 380] });
  await call("graph_function", { id: "f", on: "fax", expr: f_EXPR, x_range: [0, 5], style: { color: COL.f, width: 4 } });
  // signed area: three pieces with clamped bounds so each keeps its sign colour
  await call("graph_area", { id: "ar1", graph: "f", from: 0, to: `min(X, ${R1.toFixed(5)})`, style: { fill: COL.pos, fill_opacity: 0.45, color: COL.pos, width: 1 } });
  await call("graph_area", { id: "ar2", graph: "f", from: R1.toFixed(5), to: `clamp(X, ${R1.toFixed(5)}, ${R2.toFixed(5)})`, style: { fill: COL.neg, fill_opacity: 0.45, color: COL.neg, width: 1 } });
  await call("graph_area", { id: "ar3", graph: "f", from: R2.toFixed(5), to: `max(X, ${R2.toFixed(5)})`, style: { fill: COL.pos, fill_opacity: 0.45, color: COL.pos, width: 1 } });
  await call("graph_vline", { id: "xline", on: "fax", x: "X", style: { color: COL.muted, width: 2 } });
  await call("graph_point_on", { id: "fdot", graph: "f", x: "X", style: { color: COL.f } });
  await call("text_add", { id: "f_lbl", text: "f(t) = ½t² − 2t + 1", at: [340, 92], size: 28, style: { color: COL.f } });
  await call("text_value", { id: "rd_x", template: `x = {X:.2f}    A(x) = {${AX}:.2f}`, at: [340, 545], size: 28 });
  await shot("2-left-panel", 3);

  await call("layout_axes", { id: "aax", x_range: [0, 5.5, 1], y_range: [-2, 2.5, 1], rect: [680, 110, 560, 380] });
  await call("graph_function", { id: "Ag", on: "aax", expr: F_EXPR, x_range: [0, 5] });
  await call("object_set", { id: "Ag", fields: { helper: true } });
  await call("graph_trace", { id: "Atr", graph: "Ag", x_from: 0, x_to: "XT", style: { color: COL.A, width: 4 } });
  await call("graph_point_on", { id: "Adot", graph: "Ag", x: "X", style: { color: COL.A } });
  await call("text_add", { id: "A_lbl", text: "A(x) = ∫₀ˣ f(t) dt", at: [960, 92], size: 28, style: { color: COL.A } });

  // tangent + exact slope triangle on A at X (run 0.6, rise 0.6·f(X)), and live slope vs f readout
  await call("graph_tangent", { id: "Atan", graph: "Ag", x: "X", length: 220, style: { color: COL.tan, width: 3 } });
  await call("shape_polygon", { id: "Atri", points: [["X", AX], ["X + 0.4", AX], ["X + 0.4", `${AX} + 0.4*${fX}`]], space: "aax", style: { color: COL.tan, width: 2, fill: COL.tan, fill_opacity: 0.2 } });
  await call("text_value", { id: "rd_slope", template: `slope of A = {${slopeA}:.2f}    f(x) = {${fX}:.2f}`, at: [960, 545], size: 28, style: { color: COL.tan } });
  await shot("3-both-panels", 3);

  // deliberate lint probe: 1/(t-2) over [0,4] is undefined at t = 2
  await call("graph_function", { id: "bad", on: "fax", expr: "1/(x-2)", x_range: [0, 4] });
  await call("anim_fade_in", { target: "bad", start: 1 });
  const probe = await call("lint_scene", {});
  const und = (probe.data?.issues ?? []).filter((i) => /undefined/i.test(JSON.stringify(i)));
  log(`undefined_region probe: ${und.length} issue(s): ${JSON.stringify(und).slice(0, 300)}`);
  if (!und.length) log("GAP: undefined_region did not fire for 1/(x-2) on [0,4]");
  const fixProbe = await call("lesson_autofix", {});
  log(`autofix on probe: ${JSON.stringify(fixProbe).slice(0, 400)}`);
  await call("object_delete", { ids: ["bad"] });
  const probe2 = await call("lint_scene", {});
  assert.ok(!(probe2.data?.issues ?? []).some((i) => /undefined/i.test(JSON.stringify(i))), "undefined_region still reported after delete");
  log("undefined_region cleared after deleting the probe graph");

  // equations (final beats)
  await call("text_equation", { id: "eq1", parts: ["A(x)", "=", "∫₀ˣ f(t) dt"], at: [640, 250], size: 44, colors: [COL.A, "primary", COL.f] });
  await call("text_equation", { id: "eq2", parts: ["A′(x)", "=", "f(x)"], at: [640, 330], size: 52, colors: [COL.tan, "primary", COL.f] });
  await call("text_add", { id: "eq3", text: "∫₁⁴ f(t) dt = F(4) − F(1)", at: [640, 250], size: 40 });
  await call("text_add", { id: "eq4", text: "F(t) = t³/6 − t² + t   (check: F′(t) = f(t))", at: [640, 320], size: 30, style: { color: COL.muted } });
  await call("text_add", { id: "eq5", text: "= (−4/3) − (1/6) = −3/2", at: [640, 390], size: 40, style: { color: COL.A } });
  await call("text_add", { id: "eq6", text: "the same −1.5 the Riemann sums crept toward", at: [640, 450], size: 28, style: { color: COL.muted } });

  // ============================================================ 5. low-level beats (timeline_beat, offsets, after:)
  const tw = (v, from, to, duration, at = 0, ease) => ({ tool: "anim_tween_var", args: { var: v, from, to, duration, ...(ease ? { ease } : {}) }, at });
  const both = (from, to, duration, at) => [tw("X", from, to, duration, at, "linear"), tw("XT", from, to, duration, at, "linear")];
  const fi = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_in", args: { target, duration }, at });
  const fo = (target, at = 0, duration = 0.6) => ({ tool: "anim_fade_out", args: { target, duration }, at });
  const dr = (target, at = 0, duration = 1) => ({ tool: "anim_draw", args: { target, duration }, at });
  const beat = (id, caption, steps, extra = {}) => call("timeline_beat", { id, caption, steps, ...extra });

  await beat("L1", "Fix a = 0 and let x move. Shade the area under f from 0 to x: call it A(x).", [
    dr("fax", 0, 0.8), dr("f", 0.5, 1.4), fi("f_lbl", 0.8), fi("xline", 1.6), fi("fdot", 1.6), fi("ar1", 1.6), fi("ar2", 1.6), fi("ar3", 1.6), fi("rd_x", 1.8),
    ...both(0.001, R1, 2.4, 2.2),
  ], { min_duration: 6 });
  // second beat starts half a second after L1 ends (offset test)
  await beat("L2", "Plot A(x) beside it. Where f dips below the axis, area counts as negative and A falls.", [
    dr("aax", 0, 0.8), fi("A_lbl", 0.3), fi("Atr", 0.6, 0.3), fi("Adot", 0.6, 0.3),
    ...both(R1, R2, 4.5, 1.0),
  ], { start: "after:L1+0.5", min_duration: 6.5 });
  await beat("L3", "Past the second root f is positive again, so A climbs back up.", [
    ...both(R2, 5, 3.0, 0.2),
  ], { min_duration: 4.5 });
  await beat("L4", "Now the tangent to A. Its slope, measured numerically, matches f at the same x.", [
    fi("Atan", 0), fi("Atri", 0.2), fi("rd_slope", 0.4),
    tw("X", 5, 1.0, 5.5, 0.8),
  ], { min_duration: 7 });
  await beat("L5", "Everywhere, not just here: the slope of A and the height of f agree.", [
    tw("X", 1.0, 3.8, 5, 0),
  ], { min_duration: 5.5 });
  const panel = ["fax", "f", "f_lbl", "xline", "fdot", "ar1", "ar2", "ar3", "rd_x", "aax", "Atr", "Adot", "A_lbl", "Atan", "Atri", "rd_slope"];
  await beat("L6", "That is the Fundamental Theorem: the rate of change of accumulated area is f itself.", [
    ...panel.map((id) => fo(id, 0)),
    { tool: "anim_draw", args: { target: "eq1", duration: 1.2 }, at: 0.7 },
    fi("eq2", 2.2, 0.8),
    { tool: "anim_highlight", args: { target: "eq2", duration: 1.2 }, at: 3.2 },
  ], { min_duration: 6 });
  await beat("L7", "So to find an area, find any antiderivative F and subtract: F(b) − F(a).", [
    fo("eq1", 0), fo("eq2", 0),
    { tool: "anim_write", args: { target: "eq3", duration: 1.2 }, at: 0.6 },
    fi("eq4", 2.0), fi("eq5", 3.2),
  ], { min_duration: 6.5 });
  await beat("L8", "Same answer as the limit of sums, with no sums at all.", [
    fi("eq6", 0.3), { tool: "anim_pulse", args: { target: "eq5", duration: 0.8 }, at: 1.0 },
  ], { min_duration: 4.5 });
  await call("text_add", { id: "end_recap", text: "A′(x) = f(x)    and    ∫ₐᵇ f = F(b) − F(a)", at: [640, 330], size: 40, style: { color: COL.A } });
  await beat("L9", "Recap: accumulating f gives A, differentiating A gives back f.", [
    ...["eq3", "eq4", "eq5", "eq6"].map((id) => fo(id, 0)), fi("end_recap", 0.6, 0.8),
  ], { min_duration: 5 });
  await shot("4-beats-built", 30);

  // ============================================================ 6. quality loop (prompt steps 6-7)
  const lintLog = async (tag) => {
    const l = await call("lint_scene", {});
    const iss = l.data?.issues ?? [];
    log(`lint ${tag}: ${l.data?.clean ? "clean" : `${iss.length} issue(s)`}${iss.length ? ": " + iss.map((x) => `[${x.rule ?? x.kind ?? "?"}] ${x.message ?? JSON.stringify(x)}`).join(" | ").slice(0, 1500) : ""}`);
    return l;
  };
  await lintLog("before autofix");
  const fx = await call("lesson_autofix", {});
  log(`autofix: ${fx.summary ?? ""} ${JSON.stringify(fx.data ?? {}).slice(0, 800)}`);
  await lintLog("after autofix");
  const rt = await call("lesson_retime", { chars_per_sec: 15 });
  log(`retime: ${rt.summary ?? JSON.stringify(rt).slice(0, 300)}`);
  let l2 = await lintLog("after retime");
  for (let i = 0; i < 3 && !l2.data?.clean; i++) {
    const f2 = await call("lesson_autofix", {});
    log(`autofix pass ${i + 2}: ${f2.summary ?? ""} ${JSON.stringify(f2.data?.remaining ?? []).slice(0, 600)}`);
    l2 = await lintLog(`after autofix pass ${i + 2}`);
  }
  const v = await c.raw("validate_scene", {});
  log(`validate: ${c.text(v).slice(0, 200)}`);
  const sum = await call("scene_summary", {});
  log(`duration: ${sum.data?.duration}s`);
  await shot("5-after-quality", 40);

  // ============================================================ 7. look, save, export
  await call("export_contact_sheet", { frames: 24, width: 2400, path: "projects/ftc/contact-sheet.png" });
  await call("scene_save", { name: "ftc" });
  copyFileSync(join(root, "web/src/scenes/ftc.json"), join(here, "scene.json"));
  await call("export_vtt", { path: "exports/ftc.vtt" });
  if (wantVideo) {
    const vid = await call("export_video", { format: "mp4", preset: "1080p", fps: 30, path: "exports/ftc.mp4" });
    log(`video: ${vid.path} ${vid.width}x${vid.height} ${vid.frames} frames, ${vid.duration}s, ${(vid.size_bytes / 1048576).toFixed(1)} MB in ${vid.elapsed_s}s`);
  }

  // ============================================================ 8. preview resilience: undo, redo, scene_new, reopen
  if (page) {
    const before = await shot("6-final", 40);
    await call("undo", {});
    const u = await shot("7-after-undo", 40);
    await call("redo", {});
    const r = await shot("8-after-redo", 40);
    await call("scene_new", { title: "blank test" });
    const n = await shot("9-after-scene-new", 0.5);
    await call("scene_open", { name: "ftc" });
    const o = await shot("10-reopened", 40);
    const st = await call("preview_status", {});
    log(`preview_status end: ${JSON.stringify(st).slice(0, 300)}`);
    const hs = shots.map((s) => s.hash);
    log(`hash distinct: ${new Set(hs).size}/${hs.length}; all Live: ${shots.every((s) => s.badge?.includes("Live"))}`);
    log(`undo changed: ${u.hash !== before.hash}, redo restored: ${r.hash === before.hash}, scene_new changed: ${n.hash !== before.hash}, reopen restored: ${o.hash === before.hash}`);
  }
  log("done");
} catch (e) {
  console.error("build FAILED:", e.message);
  runLog.push({ FAILED: e.message });
  process.exitCode = 1;
} finally {
  writeFileSync("/tmp/ftc-run.json", JSON.stringify({ shots, runLog }, null, 1));
  if (browser) await browser.close();
  c.close();
}
