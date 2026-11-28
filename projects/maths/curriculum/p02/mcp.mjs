// Minimal stdio MCP client for prayog-mcp (same as projects/maths/taylor/mcp.mjs, root adjusted).
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

export const root = join(dirname(fileURLToPath(import.meta.url)), "../../../..");

export async function connect() {
  const child = spawn(join(root, "target/release/prayog-mcp"), ["--all"], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
  let buf = "", nextId = 1;
  const pending = new Map();
  child.stdout.on("data", (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf("\n")) >= 0) {
      const line = buf.slice(0, i).trim();
      buf = buf.slice(i + 1);
      if (!line) continue;
      const msg = JSON.parse(line);
      if (msg.id !== undefined && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
    }
  });
  const send = (m) => child.stdin.write(JSON.stringify(m) + "\n");
  const request = (method, params, ms = 600000) => new Promise((resolve, reject) => {
    const id = nextId++;
    const timer = setTimeout(() => reject(new Error(`timeout ${method}`)), ms);
    pending.set(id, (m) => { clearTimeout(timer); m.error ? reject(new Error(`${method}: ${JSON.stringify(m.error)}`)) : resolve(m.result); });
    send({ jsonrpc: "2.0", id, method, params });
  });
  await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "eval-build", version: "0" } });
  send({ jsonrpc: "2.0", method: "notifications/initialized" });
  const text = (r) => r.content.filter((c) => c.type === "text").map((c) => c.text).join("\n");
  const raw = (name, args = {}) => request("tools/call", { name, arguments: args });
  const call = async (name, args = {}) => {
    const r = await raw(name, args);
    const t = text(r);
    if (r.isError) throw new Error(`${name} failed: ${t}\nargs: ${JSON.stringify(args).slice(0, 400)}`);
    try { return JSON.parse(t); } catch { return t; }
  };
  return { call, raw, text, request, close: () => child.kill() };
}
