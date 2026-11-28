// P3 compose test: rebuild the Pythagoras figure ONLY through MCP tools (server started with --all),
// require lint_scene to be clean, and save the contact sheet to exports/img/tools-p3-compose.png.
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
  const init = await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "tools-compose-p3", version: "0" } });
  assert.ok(init.serverInfo, "server info");
  send({ jsonrpc: "2.0", method: "notifications/initialized" });

  // --all lists every P3 tool without toolsets_enable
  const { tools } = await request("tools/list", {});
  const names = new Set(tools.map((t) => t.name));
  const p3 = [
    "shape_point", "shape_segment", "shape_line", "shape_ray", "shape_polyline", "shape_polygon", "shape_rect", "shape_square",
    "shape_regular_polygon", "shape_circle", "shape_ellipse", "shape_arc", "shape_sector", "shape_arrow", "shape_vector",
    "shape_right_angle", "shape_angle_mark", "shape_tick_marks", "shape_triangle", "shape_brace", "shape_dot_grid",
    "text_add", "text_title", "text_caption", "text_value", "text_label", "text_equation", "text_table", "text_list",
    "layout_axes", "layout_number_line", "layout_grid", "layout_place", "layout_align", "layout_distribute", "layout_row", "layout_column", "layout_fit",
    "group_create", "group_ungroup", "group_array", "group_reflect", "group_rotate_copy",
  ];
  for (const n of p3) assert.ok(names.has(n), `${n} is listed with --all`);
  assert.equal(p3.length, 43);

  await must("scene_new", { title: "Pythagoras' theorem (built from tools)", aspect: "16:9" });
  await must("layout_axes", { id: "frame", label: "Coordinate frame (invisible)", x_range: [-3, 7, 1], y_range: [-4, 7, 1], rect: [140, 90, 460, 506], show: false });
  await must("text_title", { text: "Pythagoras' theorem", reveal: true });

  // the right triangle 3-4-5 with labelled sides and a right-angle marker
  await must("shape_triangle", {
    id: "tri", label: "Right triangle (3-4-5)", legs: [4, 3], at: [0, 0], space: "frame",
    side_labels: ["b", "c", "a"], label_colors: ["b", "c", "e"], label_offset: -26, right_angle: true,
    style: { color: "primary", width: 4, fill: "primary", fill_opacity: 0.12 }, reveal: true,
  });

  // squares on the three sides (polygons built on each side), with unit grids
  await must("shape_square", { id: "sq_a", label: "Square on side a", on_segment: [[0, 0], [0, 3]], space: "frame", style: { color: "e", fill: "e", fill_opacity: 0.18, width: 3 }, reveal: true });
  await must("layout_grid", { id: "grid_a", on: "frame", region: [-3, 0, 0, 3], step: 1, style: { color: "e", opacity: 0.45 }, reveal: true });
  await must("shape_square", { id: "sq_b", label: "Square on side b", on_segment: [[0, 0], [4, 0]], flip: true, space: "frame", style: { color: "b", fill: "b", fill_opacity: 0.18, width: 3 }, reveal: true });
  await must("layout_grid", { id: "grid_b", on: "frame", region: [0, -4, 4, 0], step: 1, style: { color: "b", opacity: 0.45 }, reveal: true });
  await must("shape_square", { id: "sq_c", label: "Square on the hypotenuse", on_segment: [[4, 0], [0, 3]], flip: true, space: "frame", style: { color: "c", fill: "c", fill_opacity: 0.18, width: 3 }, reveal: true });
  // the tilted 5x5 unit grid inside it, from segments
  const P0 = [4, 0], e1 = [-0.8, 0.6], e2 = [0.6, 0.8];
  const at = (i, j) => [P0[0] + i * e1[0] + j * e2[0], P0[1] + i * e1[1] + j * e2[1]].map((v) => Math.round(v * 1e6) / 1e6);
  const lines = [];
  for (let k = 0; k <= 5; k++) {
    for (const [from, to] of [[at(0, k), at(5, k)], [at(k, 0), at(k, 5)]]) {
      const r = await must("shape_segment", { from, to, space: "frame", style: { color: "c", opacity: 0.45, width: 1.5 } });
      lines.push(r.created[0]);
    }
  }
  await must("group_create", { id: "grid_c", label: "Unit grid in the hypotenuse square", ids: lines, reveal: true });

  // the equation, with addressable parts, and a table of areas
  await must("text_equation", { id: "eq1", parts: ["a²", "+", "b²", "=", "c²"], colors: ["e", "primary", "b", "primary", "c"], at: [940, 215], size: 46, reveal: true });
  await must("text_table", { id: "areas", rows: [["square", "area"], ["a²  (3 × 3)", "9"], ["b²  (4 × 4)", "16"], ["c²  (5 × 5)", "25"]], at: [940, 420], col_width: 190, row_height: 52, reveal: true });
  await must("text_caption", { id: "cap1", text: "The two small squares have areas 9 and 16.", at: [640, 636], reveal: true });
  await must("text_caption", { id: "cap2", text: "Together they exactly fill the big square: 9 + 16 = 25.", at: [640, 684], reveal: true });
  await must("scene_settings", { duration: 22 });

  // equation parts are addressable
  const ins = await must("object_inspect", { id: "eq1.p4" });
  assert.equal(ins.data.object.text, "c²");

  const lint = await must("lint_scene", {});
  assert.equal(lint.data.clean, true, `lint must be clean: ${JSON.stringify(lint.data.issues, null, 1)}`);
  const v = await call("validate_scene", {});
  assert.ok(!v.isError && text(v).startsWith("ok"), text(v));

  const sheet = await call("render_contact_sheet", { frames: 6, width: 1280 });
  assert.ok(!sheet.isError, text(sheet));
  const png = pngBytes(image(sheet));
  assert.ok(png.length > 20 * 1024, "contact sheet too small");
  mkdirSync(join(root, "exports/img"), { recursive: true });
  writeFileSync(join(root, "exports/img/tools-p3-compose.png"), png);
  const frame = await call("render_frame", { t: 22, width: 1280 });
  assert.ok(!frame.isError, text(frame));
  writeFileSync(join(root, "exports/img/tools-p3-compose-frame.png"), pngBytes(image(frame)));
  const objs = JSON.parse(text(await call("scene_summary", {}))).data.objects.length;
  console.log(`tools compose p3 ok: ${p3.length} tools listed, ${objs} objects, lint clean, sheet ${png.length} B`);
} catch (e) {
  console.error("tools compose p3 FAILED:", e.message);
  process.exitCode = 1;
} finally {
  child.kill();
}
