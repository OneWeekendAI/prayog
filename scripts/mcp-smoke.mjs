// MCP smoke test: spawn lemma-mcp, handshake over stdio, exercise the tools. Fails on any miss.
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const bin = join(root, "target/release/lemma-mcp");
const demoPath = join(root, "web/src/scenes/derivative-of-sin.json");
const demo = readFileSync(demoPath, "utf8");

const child = spawn(bin, [], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
let buf = "";
let nextId = 1;
const pending = new Map();
child.stdout.on("data", (d) => {
  buf += d;
  let i;
  while ((i = buf.indexOf("\n")) >= 0) {
    const line = buf.slice(0, i).trim();
    buf = buf.slice(i + 1);
    if (!line) continue;
    const msg = JSON.parse(line);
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
    const timer = setTimeout(() => reject(new Error(`timeout waiting for ${method}`)), 30000);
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

try {
  const init = await request("initialize", {
    protocolVersion: "2025-06-18",
    capabilities: {},
    clientInfo: { name: "mcp-smoke", version: "0" },
  });
  assert.ok(init.serverInfo, "server info");
  send({ jsonrpc: "2.0", method: "notifications/initialized" });

  const { tools } = await request("tools/list", {});
  const names = tools.map((t) => t.name).sort();
  const want = ["cas", "display_list", "list_scenes", "render_contact_sheet", "render_frame", "save_scene", "scene_schema", "validate_scene"];
  assert.deepEqual(names, want, `tools: ${names}`);

  const v = await call("validate_scene", { scene_json: demo });
  assert.ok(!v.isError && text(v).startsWith("ok"), `validate demo: ${text(v)}`);

  const vn = await call("validate_scene", { scene_name: "derivative-of-sin" });
  assert.ok(!vn.isError && text(vn).startsWith("ok"), `validate by name: ${text(vn)}`);

  const f = await call("render_frame", { scene_json: demo, t: 3, width: 640 });
  assert.ok(!f.isError, text(f));
  const png = pngBytes(image(f));
  assert.ok(png.length > 5 * 1024, `frame PNG too small: ${png.length} bytes`);

  const sheet = await call("render_contact_sheet", { scene_json: demo, frames: 6, width: 960 });
  assert.ok(!sheet.isError, text(sheet));
  const sheetPng = pngBytes(image(sheet));
  assert.ok(sheetPng.length > 10 * 1024, "contact sheet too small");
  mkdirSync(join(root, "docs/img"), { recursive: true });
  writeFileSync(join(root, "docs/img/demo-contact-sheet.png"), sheetPng);

  const dl = await call("display_list", { scene_json: demo, t: 6 });
  assert.ok(Array.isArray(JSON.parse(text(dl))) && JSON.parse(text(dl)).length > 10, "display list");

  const c = await call("cas", { op: "derivative", expr: "sin(x)" });
  assert.ok(!c.isError && text(c).includes("cos"), `cas derivative: ${text(c)}`);
  const eq = await call("cas", { op: "equivalent", expr: "sin(x)^2+cos(x)^2", other: "1" });
  assert.ok(!eq.isError && text(eq).startsWith("equivalent"), `cas equivalent: ${text(eq)}`);
  const ne = await call("cas", { op: "equivalent", expr: "sin(x)", other: "cos(x)" });
  assert.ok(text(ne).startsWith("NOT"), `cas non-equivalent: ${text(ne)}`);

  const bad = JSON.stringify({
    ...JSON.parse(demo),
    timeline: [{ action: "fade_in", target: "no-such-id", start: 0, duration: 1 }],
  });
  const bv = await call("validate_scene", { scene_json: bad });
  assert.ok(bv.isError, "bad id must be an error result");
  assert.ok(text(bv).includes("no-such-id"), `error names the id: ${text(bv)}`);

  const ls = await call("list_scenes", {});
  assert.ok(text(ls).includes("derivative-of-sin"), "list_scenes");

  console.log(`mcp smoke ok: ${names.length} tools, frame ${png.length} B, sheet ${sheetPng.length} B`);
} catch (e) {
  console.error("mcp smoke FAILED:", e.message);
  process.exitCode = 1;
} finally {
  child.kill();
}
