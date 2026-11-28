// Tiny MCP stdio client used by the V1c restyle scripts.
import { spawn } from "node:child_process";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
export const root = join(dirname(fileURLToPath(import.meta.url)), "..");
export async function start() {
  const child = spawn(join(root, "target/release/prayog-mcp"), ["--all"], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
  let buf = "", nextId = 1; const pending = new Map();
  child.stdout.on("data", (d) => { buf += d; let i; while ((i = buf.indexOf("\n")) >= 0) { const l = buf.slice(0, i).trim(); buf = buf.slice(i + 1); if (!l) continue; const m = JSON.parse(l); if (m.id !== undefined && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } } });
  const send = (m) => child.stdin.write(JSON.stringify(m) + "\n");
  const request = (method, params) => new Promise((res, rej) => { const id = nextId++; const t = setTimeout(() => rej(new Error("timeout " + method)), 600000); pending.set(id, (m) => { clearTimeout(t); m.error ? rej(new Error(JSON.stringify(m.error))) : res(m.result); }); send({ jsonrpc: "2.0", id, method, params }); });
  await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "v1c", version: "0" } });
  send({ jsonrpc: "2.0", method: "notifications/initialized" });
  const text = (r) => r.content.filter((c) => c.type === "text").map((c) => c.text).join("\n");
  const call = async (name, args = {}) => { const r = await request("tools/call", { name, arguments: args }); if (r.isError) throw new Error(`${name} ${JSON.stringify(args)}: ${text(r)}`); const t = text(r); try { return JSON.parse(t); } catch { return t; } };
  const raw = (name, args = {}) => request("tools/call", { name, arguments: args });
  return { call, raw, request, text, close: () => child.kill() };
}
