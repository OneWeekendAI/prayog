// P5 compose test (server started with --all): for every recipe, make a fresh scene with defaults, require
// lint clean and a sane length, save a contact sheet to exports/img/recipes/<name>.png, then one overview grid
// (exports/img/recipes/overview.png, one representative frame per recipe).
// Usage: node scripts/tools-compose-p5.mjs [recipe_name ...]   (names without the recipe_ prefix; no overview when filtered)
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import zlib from "node:zlib";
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

// ---- minimal PNG decode / encode (8-bit RGB or RGBA) for the overview grid
function decodePng(buf) {
  let pos = 8, w = 0, h = 0, ct = 0;
  const idat = [];
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos), type = buf.toString("latin1", pos + 4, pos + 8);
    const data = buf.subarray(pos + 8, pos + 8 + len);
    if (type === "IHDR") { w = data.readUInt32BE(0); h = data.readUInt32BE(4); assert.equal(data[8], 8, "8-bit png"); ct = data[9]; assert.equal(data[12], 0, "not interlaced"); }
    if (type === "IDAT") idat.push(data);
    pos += 12 + len;
  }
  const ch = ct === 6 ? 4 : ct === 2 ? 3 : 0;
  assert.ok(ch, `png colour type ${ct}`);
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = w * ch, out = Buffer.alloc(h * stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)];
    for (let x = 0; x < stride; x++) {
      const v = raw[y * (stride + 1) + 1 + x];
      const a = x >= ch ? out[y * stride + x - ch] : 0, b = y ? out[(y - 1) * stride + x] : 0, c = x >= ch && y ? out[(y - 1) * stride + x - ch] : 0;
      let p = 0;
      if (f === 1) p = a; else if (f === 2) p = b; else if (f === 3) p = (a + b) >> 1;
      else if (f === 4) { const pa = Math.abs(b - c), pb = Math.abs(a - c), pc = Math.abs(a + b - 2 * c); p = pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
      out[y * stride + x] = (v + p) & 255;
    }
  }
  return { w, h, ch, data: out };
}
const crcTable = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
const crc32 = (b) => { let c = 0xffffffff; for (const x of b) c = crcTable[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
function encodePng(w, h, rgb) {
  const chunk = (t, d) => { const b = Buffer.alloc(12 + d.length); b.writeUInt32BE(d.length, 0); b.write(t, 4, "latin1"); d.copy(b, 8); b.writeUInt32BE(crc32(b.subarray(4, 8 + d.length)), 8 + d.length); return b; };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 2;
  const raw = Buffer.alloc(h * (w * 3 + 1));
  for (let y = 0; y < h; y++) rgb.copy(raw, y * (w * 3 + 1) + 1, y * w * 3, (y + 1) * w * 3);
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", ihdr), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
function grid(images, cols, cellW) {
  const dec = images.map(decodePng);
  const cellH = Math.round((cellW * dec[0].h) / dec[0].w), gap = 8, rows = Math.ceil(dec.length / cols);
  const W = cols * cellW + (cols + 1) * gap, H = rows * cellH + (rows + 1) * gap;
  const out = Buffer.alloc(W * H * 3, 24);
  dec.forEach((im, i) => {
    const ox = gap + (i % cols) * (cellW + gap), oy = gap + Math.floor(i / cols) * (cellH + gap);
    const sx = im.w / cellW, sy = im.h / cellH;
    for (let y = 0; y < cellH; y++) for (let x = 0; x < cellW; x++) {
      // box average over the source block
      const x0 = Math.floor(x * sx), x1 = Math.max(x0 + 1, Math.floor((x + 1) * sx)), y0 = Math.floor(y * sy), y1 = Math.max(y0 + 1, Math.floor((y + 1) * sy));
      let r = 0, g = 0, b = 0, n = 0;
      for (let yy = y0; yy < y1; yy++) for (let xx = x0; xx < x1; xx++) { const o = (yy * im.w + xx) * im.ch; r += im.data[o]; g += im.data[o + 1]; b += im.data[o + 2]; n++; }
      const o = ((oy + y) * W + ox + x) * 3;
      out[o] = r / n; out[o + 1] = g / n; out[o + 2] = b / n;
    }
  });
  return encodePng(W, H, out);
}

const RECIPES = [
  "derivative_slope", "pythagoras", "unit_circle", "riemann_convergence", "function_transform", "vector_addition",
  "number_line_arithmetic", "fraction_compare", "linear_equation", "angle_sum_triangle", "limit_approach", "area_of_circle",
];
const GEO = ["geo_midpoint", "geo_perpendicular", "geo_parallel", "geo_perp_bisector", "geo_angle_bisector", "geo_foot", "geo_circumcircle", "geo_incircle", "geo_squares_on_sides", "geo_reflect", "geo_rotate", "geo_translate", "geo_dilate", "geo_measure"];
const only = process.argv.slice(2);
const chosen = only.length ? RECIPES.filter((r) => only.includes(r)) : RECIPES;

try {
  const init = await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "tools-compose-p5", version: "0" } });
  assert.ok(init.serverInfo, "server info");
  send({ jsonrpc: "2.0", method: "notifications/initialized" });
  const { tools } = await request("tools/list", {});
  const names = new Set(tools.map((t) => t.name));
  for (const g of GEO) assert.ok(names.has(g), `${g} is listed with --all`);
  for (const r of only.length ? chosen : RECIPES) assert.ok(names.has(`recipe_${r}`), `recipe_${r} is listed with --all`);

  mkdirSync(join(root, "exports/img/recipes"), { recursive: true });
  const frames = [];
  const report = [];
  for (const name of chosen) {
    await must("scene_new", { title: `Recipe ${name}`, aspect: "16:9" });
    const out = await must(`recipe_${name}`, {});
    assert.ok(out.data.group && out.data.beats.length >= 2 && out.data.objects.length >= 5, `${name}: returns {group, beats, objects}: ${JSON.stringify(out.data).slice(0, 200)}`);
    const lint = await must("lint_scene", {});
    assert.equal(lint.data.clean, true, `${name}: lint must be clean: ${JSON.stringify(lint.data.issues, null, 1)}`);
    const v = await call("validate_scene", {});
    assert.ok(!v.isError && text(v).startsWith("ok"), `${name}: ${text(v)}`);
    const summary = JSON.parse(text(await call("scene_summary", {}))).data;
    const dur = summary.duration;
    assert.ok(dur >= 10 && dur <= 30, `${name}: duration ${dur}s should be 10-25 s`);
    const sheet = await call("render_contact_sheet", { frames: 8, width: 1600 });
    assert.ok(!sheet.isError, text(sheet));
    const png = pngBytes(image(sheet));
    assert.ok(png.length > 20 * 1024, `${name}: contact sheet too small`);
    writeFileSync(join(root, `exports/img/recipes/${name}.png`), png);
    const fr = await call("render_frame", { t: Math.round(dur * 0.7 * 10) / 10, width: 1280 });
    assert.ok(!fr.isError, text(fr));
    frames.push(pngBytes(image(fr)));
    report.push(`${name} ${dur.toFixed(1)}s ${out.data.beats.length} beats ${out.data.objects.length} objects`);
  }
  if (!only.length) {
    const g = grid(frames, 3, 640);
    assert.ok(g.length > 50 * 1024, "overview too small");
    writeFileSync(join(root, "exports/img/recipes/overview.png"), g);
  }
  console.log(`tools compose p5 ok: ${chosen.length} recipes lint clean, ${GEO.length} geometry tools listed\n  ${report.join("\n  ")}`);
} catch (e) {
  console.error("tools compose p5 FAILED:", e.message);
  process.exitCode = 1;
} finally {
  child.kill();
}
