// P4 compose test: rebuild the "Derivative of sin" demo ONLY through MCP tools (server started with --all), then a
// Riemann-sum beat on a separate mini scene. lint_scene must be clean and math_check_steps must verify
// d/dx sin(x) = cos(x). Saves exports/img/tools-p4-compose.png (+ -frame, -riemann).
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const bin = join(root, "target/release/prayog-mcp");

const child = spawn(bin, ["--all"], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
let buf = "";
let nextId = 1;
const pending = new Map();
const notifications = [];
const notifyWaiters = [];
const waitForNotification = (method, ms = 10000) =>
  new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`timeout waiting for ${method}`)), ms);
    const check = () => {
      const i = notifications.indexOf(method);
      if (i >= 0) {
        notifications.splice(i, 1);
        clearTimeout(timer);
        resolve();
      } else notifyWaiters.push(check);
    };
    check();
  });
child.stdout.on("data", (d) => {
  buf += d;
  let i;
  while ((i = buf.indexOf("\n")) >= 0) {
    const line = buf.slice(0, i).trim();
    buf = buf.slice(i + 1);
    if (!line) continue;
    const msg = JSON.parse(line);
    if (msg.id === undefined && msg.method) {
      notifications.push(msg.method);
      notifyWaiters.splice(0).forEach((w) => w());
      continue;
    }
    if (msg.id !== undefined && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    }
  }
});
const send = (m) => child.stdin.write(JSON.stringify(m) + "\n");
const request = (method, params) =>
  new Promise((resolve, reject) => {
    const id = nextId++;
    const timer = setTimeout(() => reject(new Error(`timeout waiting for ${method}`)), 120000);
    pending.set(id, (m) => {
      clearTimeout(timer);
      m.error ? reject(new Error(`${method}: ${JSON.stringify(m.error)}`)) : resolve(m.result);
    });
    send({ jsonrpc: "2.0", id, method, params });
  });
const call = (name, args) => request("tools/call", { name, arguments: args });
const text = (r) => r.content.filter((c) => c.type === "text").map((c) => c.text).join("\n");
const image = (r) => r.content.find((c) => c.type === "image");

function pngBytes(img) {
  assert.ok(img, "image content present");
  assert.equal(img.mimeType, "image/png");
  const b = Buffer.from(img.data, "base64");
  assert.deepEqual([...b.subarray(0, 8)], [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], "PNG magic");
  return b;
}


const must = async (name, args) => {
  const r = await call(name, args);
  assert.ok(!r.isError, `${name} ${JSON.stringify(args)} failed: ${text(r)}`);
  return JSON.parse(text(r));
};

try {
  const init = await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "tools-compose-p4", version: "0" } });
  assert.ok(init.serverInfo, "server info");
  send({ jsonrpc: "2.0", method: "notifications/initialized" });

  const { tools } = await request("tools/list", {});
  const names = new Set(tools.map((t) => t.name));
  const p4 = [
    "anim_draw", "anim_fade_in", "anim_fade_out", "anim_write", "anim_tween_var", "anim_move", "anim_rotate", "anim_scale", "anim_recolor", "anim_wait", "anim_opacity",
    "anim_pulse", "anim_highlight", "anim_morph", "anim_trace_path", "anim_count",
    "timeline_list", "timeline_retime", "timeline_remove", "timeline_sequence", "timeline_parallel", "timeline_stagger", "timeline_insert_time", "timeline_beat",
    "graph_function", "graph_parametric", "graph_polar", "graph_derivative", "graph_point_on", "graph_tangent", "graph_secant", "graph_trace", "graph_vline", "graph_hline",
    "graph_area", "graph_riemann", "graph_slope_triangle", "graph_intersections", "graph_asymptote",
    "math_check_steps", "math_roots", "math_extrema", "math_table_of_values",
  ];
  for (const n of p4) assert.ok(names.has(n), `${n} is listed with --all`);
  assert.equal(p4.length, 43);

  // ---------------- the derivative of sin(x), tools only
  await must("scene_new", { title: "Derivative of sin (built from tools)", aspect: "16:9" });
  await must("var_add", { name: "t", value: -6.28 });
  await must("text_title", { text: "The derivative of sin(x)", id: "title" });
  await must("layout_axes", { id: "ax1", label: "Top axes (sin)", x_range: [-7, 7, 1], y_range: [-1.5, 1.5, 0.5], rect: [90, 100, 1100, 240] });
  await must("layout_axes", { id: "ax2", label: "Bottom axes (slope)", x_range: [-7, 7, 1], y_range: [-1.5, 1.5, 0.5], rect: [90, 390, 1100, 240] });
  await must("graph_function", { id: "sin", label: "Sine curve", on: "ax1", expr: "sin(x)", style: { color: "a" } });
  await must("graph_derivative", { id: "dsin", label: "Slope curve (cos)", of: "sin", on: "ax2", style: { color: "warn", opacity: 0.35, dash: "dashed" } });
  await must("graph_point_on", { id: "pt", label: "Moving point on sine", graph: "sin", x: "t", style: { color: "accent" } });
  await must("graph_tangent", { id: "tan", label: "Tangent line", graph: "sin", x: "t", length: 220, style: { color: "accent" } });
  await must("graph_trace", { id: "slope", label: "Slope trace", graph: "dsin", x_from: -6.28, x_to: "t", style: { color: "warn" } });
  await must("graph_point_on", { id: "pt2", label: "Moving point on slope", graph: "dsin", x: "t", style: { color: "warn" } });
  await must("text_add", { id: "lab1", text: "f(x) = sin(x)", at: [1180, 120], size: 22, align: "right", style: { color: "a" } });
  await must("text_add", { id: "lab2", text: "slope of the tangent = f'(x)", at: [1180, 410], size: 22, align: "right", style: { color: "warn" } });

  await must("timeline_beat", { caption: "Here is the sine curve, f(x) = sin(x).", steps: [
    { tool: "anim_fade_in", args: { target: "title", duration: 1 } },
    { tool: "anim_draw", args: { target: "ax1", duration: 1.2 }, at: 0.4 },
    { tool: "anim_draw", args: { target: "ax2", duration: 1.2 }, at: 0.8 },
    { tool: "anim_draw", args: { target: "sin", duration: 2 }, at: 1.4 },
    { tool: "anim_fade_in", args: { target: "lab1", duration: 0.8 }, at: 2.2 },
  ] });
  await must("timeline_beat", { caption: "Slide a point along it: the tangent's slope is traced on the lower axes.", steps: [
    { tool: "anim_fade_in", args: { target: "pt", duration: 0.4 } },
    { tool: "anim_fade_in", args: { target: "tan", duration: 0.4 } },
    { tool: "anim_fade_in", args: { target: "pt2", duration: 0.4 } },
    { tool: "anim_fade_in", args: { target: "lab2", duration: 0.8 } },
    { tool: "anim_draw", args: { target: "slope", duration: 0.1 }, at: 0.2 },
    { tool: "anim_tween_var", args: { var: "t", from: -6.28, to: 6.28, duration: 6, ease: "linear" }, at: 0.5 },
  ] });
  const b3 = await must("timeline_beat", { caption: "The slope of sin(x) traces out cos(x).", min_duration: 2, steps: [
    { tool: "anim_draw", args: { target: "dsin", duration: 1.5 } },
  ] });
  assert.equal(b3.data.action, "beat3");

  const tl = await must("timeline_list", {});
  assert.ok(tl.data.actions.every((a) => a.id), "every action has an id");
  assert.ok(tl.data.actions.some((a) => a.id === "fadein_beat1_caption"), "readable ids");

  const lint = await must("lint_scene", {});
  assert.equal(lint.data.clean, true, `lint must be clean: ${JSON.stringify(lint.data.issues, null, 1)}`);
  const v = await call("validate_scene", {});
  assert.ok(!v.isError && text(v).startsWith("ok"), text(v));
  const chk = await must("math_check_steps", { chain: "d/dx sin(x) = cos(x)" });
  assert.equal(chk.data.verified, true, "d/dx sin(x) = cos(x) verified by the CAS");

  const sheet = await call("render_contact_sheet", { frames: 6, width: 1280 });
  assert.ok(!sheet.isError, text(sheet));
  const png = pngBytes(image(sheet));
  assert.ok(png.length > 20 * 1024, "contact sheet too small");
  mkdirSync(join(root, "exports/img"), { recursive: true });
  writeFileSync(join(root, "exports/img/tools-p4-compose.png"), png);
  const summary = JSON.parse(text(await call("scene_summary", {}))).data;
  const dur = summary.duration ?? 20;
  const frame = await call("render_frame", { t: Math.min(dur, 14), width: 1280 });
  assert.ok(!frame.isError, text(frame));
  writeFileSync(join(root, "exports/img/tools-p4-compose-frame.png"), pngBytes(image(frame)));
  const objs = summary.objects.length;

  // ---------------- a Riemann-sum beat on a separate mini scene: n tweens from 4 to 32
  await must("scene_new", { title: "Riemann sums (built from tools)", aspect: "16:9" });
  await must("var_add", { name: "n", value: 4 });
  await must("text_title", { text: "Riemann sums", id: "title" });
  await must("layout_axes", { id: "ax", x_range: [0, 4, 1], y_range: [0, 8, 2], rect: [140, 110, 1000, 420] });
  await must("graph_function", { id: "f", on: "ax", expr: "0.5*x^2+1", style: { color: "a", width: 4 } });
  await must("graph_riemann", { id: "rects", graph: "f", from: 0, to: 3, n: "n", max_n: 32, mode: "left", style: { color: "b" } });
  await must("text_value", { id: "nval", template: "n = {n:.0f}", at: [300, 170], size: 30, style: { color: "b" } });
  await must("timeline_beat", { caption: "Cut the area under the curve into 4 thin rectangles.", steps: [
    { tool: "anim_fade_in", args: { target: "title", duration: 0.8 } },
    { tool: "anim_draw", args: { target: "ax", duration: 1 }, at: 0.3 },
    { tool: "anim_draw", args: { target: "f", duration: 1.5 }, at: 1.0 },
    { tool: "anim_fade_in", args: { target: "rects", duration: 0.8 }, at: 2.5 },
    { tool: "anim_fade_in", args: { target: "nval", duration: 0.6 }, at: 2.5 },
  ] });
  await must("timeline_beat", { caption: "More rectangles fit the curve more closely.", steps: [
    { tool: "anim_tween_var", args: { var: "n", from: 4, to: 32, duration: 4, ease: "linear" }, at: 0.3 },
  ] });
  const lint2 = await must("lint_scene", {});
  assert.equal(lint2.data.clean, true, `riemann lint must be clean: ${JSON.stringify(lint2.data.issues, null, 1)}`);
  const sheet2 = await call("render_contact_sheet", { frames: 6, width: 1280 });
  assert.ok(!sheet2.isError, text(sheet2));
  const png2 = pngBytes(image(sheet2));
  writeFileSync(join(root, "exports/img/tools-p4-riemann.png"), png2);
  console.log(`tools compose p4 ok: ${p4.length} tools listed, ${objs} objects, lint clean (both scenes), cos verified, sheet ${png.length} B`);
} catch (e) {
  console.error("tools compose p4 FAILED:", e.message);
  process.exitCode = 1;
} finally {
  child.kill();
}
