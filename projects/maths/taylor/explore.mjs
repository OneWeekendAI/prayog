// Dumps tool names, or schemas for named tools; PROMPT dumps make_lesson. node projects/maths/taylor/explore.mjs [tool ...] [PROMPT]
import { connect } from "./mcp.mjs";
const c = await connect();
const tl = await c.request("tools/list", {});
const want = process.argv.slice(2);
if (!want.length) console.log(tl.tools.map((t) => t.name).join(" "));
for (const t of tl.tools) if (want.includes(t.name)) console.log(`## ${t.name}\n${t.description}\n${JSON.stringify(t.inputSchema.properties)}\n`);
if (want.includes("PROMPT")) {
  const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Taylor series of sin x", audience: "first-year university" } });
  console.log(p.messages.map((m) => m.content.text).join("\n"));
}
c.close();
