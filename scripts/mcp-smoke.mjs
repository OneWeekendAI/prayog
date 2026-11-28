// MCP smoke test: spawn prayog-mcp, handshake over stdio, exercise the tools. Fails on any miss.
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const bin = process.env.PRAYOG_SMOKE_BIN || join(root, "target/release/prayog-mcp");
const demoPath = join(root, "web/src/scenes/derivative-of-sin.json");
const demo = readFileSync(demoPath, "utf8");
// Fresh PRAYOG_ROOT (installed-style dry run): seed the demo scene the checks open by name.
if (process.env.PRAYOG_ROOT) {
  mkdirSync(join(process.env.PRAYOG_ROOT, "web/src/scenes"), { recursive: true });
  writeFileSync(join(process.env.PRAYOG_ROOT, "web/src/scenes/derivative-of-sin.json"), demo);
}

// PRAYOG_SMOKE_LAUNCHER=<path to bin/prayog-mcp.js> runs the same checks through the npx launcher (packaging/npm/prayog-mcp).
const launcher = process.env.PRAYOG_SMOKE_LAUNCHER;
const child = launcher ? spawn(process.execPath, [launcher], { cwd: root, stdio: ["pipe", "pipe", "inherit"] }) : spawn(bin, [], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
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
  const legacy = ["cas", "display_list", "list_scenes", "render_contact_sheet", "render_frame", "save_scene", "scene_schema", "validate_scene"];
  const coreNew = ["help", "lint_scene", "redo", "scene_list", "scene_new", "scene_open", "scene_save", "scene_settings", "scene_summary", "toolsets_disable", "toolsets_enable", "toolsets_list", "undo"];
  assert.deepEqual(names, [...legacy, ...coreNew].sort(), `only core is listed at start: ${names}`);
  assert.ok(!names.includes("style_set") && !names.includes("var_add"), "other toolsets are hidden");
  for (const t of tools) assert.equal(t.inputSchema?.type, "object", `${t.name} has an object schema`);

  // ---- toolsets: enabling sends list_changed and extends tools/list
  const hidden = await call("style_set", { ids: ["x"], style: { width: 2 } });
  assert.ok(hidden.isError && text(hidden).includes("toolsets_enable"), `disabled tool explains itself: ${text(hidden)}`);
  const en = await call("toolsets_enable", { names: ["object", "style", "number"] });
  assert.ok(!en.isError, text(en));
  await waitForNotification("notifications/tools/list_changed");
  const after = (await request("tools/list", {})).tools.map((t) => t.name);
  for (const n of ["object_set", "object_inspect", "style_set", "style_copy", "palette_set", "var_add", "var_set", "var_list"]) {
    assert.ok(after.includes(n), `${n} listed after enable`);
  }
  assert.ok(after.length > names.length + 10, `tool list grew: ${names.length} -> ${after.length}`);

  // ---- session scene: new -> var_add -> open sample -> style_set -> undo restores the summary
  const summary = async () => JSON.parse(text(await call("scene_summary", {}))).summary;
  const sn = await call("scene_new", { title: "Smoke", aspect: "16:9" });
  assert.ok(!sn.isError, text(sn));
  const va = await call("var_add", { name: "k", value: 2 });
  assert.ok(!va.isError, text(va));
  assert.ok((await summary()).includes("1 vars"), "var_add visible in summary");
  const op = await call("scene_open", { name: "derivative-of-sin" });
  assert.ok(!op.isError, text(op));
  const before = await summary();
  const ss = await call("style_set", { ids: ["pt"], style: { color: "warn", width: 5 } });
  assert.ok(!ss.isError, text(ss));
  assert.deepEqual(JSON.parse(text(ss)).changed, ["pt"]);
  const ins = JSON.parse(text(await call("object_inspect", { id: "pt" })));
  assert.equal(ins.data.object.color, "#ff8a65", "style applied");
  const un = await call("undo", {});
  assert.ok(!un.isError && text(un).includes("style_set"), text(un));
  assert.equal(await summary(), before, "undo restores the previous summary");
  const ins2 = JSON.parse(text(await call("object_inspect", { id: "pt" })));
  assert.equal(ins2.data.object.color, "#ffd166", "colour restored");
  await call("redo", {});

  // ---- lint on the derivative sample
  const lint = await call("lint_scene", {});
  assert.ok(!lint.isError, text(lint));
  const report = JSON.parse(text(lint));
  assert.ok(Array.isArray(report.data.issues) && typeof report.data.clean === "boolean", "lint report shape");

  // ---- render the session scene (no scene_json / scene_name)
  const sf = await call("render_frame", { t: 3, width: 640 });
  assert.ok(!sf.isError, text(sf));
  const sessionPng = pngBytes(image(sf));
  assert.ok(sessionPng.length > 5 * 1024, `session frame too small: ${sessionPng.length}`);
  const sv = await call("validate_scene", {});
  assert.ok(!sv.isError && text(sv).startsWith("ok"), `validate session scene: ${text(sv)}`);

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
  mkdirSync(join(root, "exports/img"), { recursive: true });
  writeFileSync(join(root, "exports/img/demo-contact-sheet.png"), sheetPng);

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
