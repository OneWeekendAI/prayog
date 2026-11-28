// Dumps tool names, or schemas for named tools. node projects/maths/curl-divergence/explore.mjs [tool ...]
import { connect } from "./mcp.mjs";
const c = await connect();
const tl = await c.request("tools/list", {});
const want = process.argv.slice(2);
if (!want.length) console.log(tl.tools.map((t) => t.name).join(" "));
for (const t of tl.tools) if (want.includes(t.name)) console.log(`## ${t.name}\n${t.description}\n${JSON.stringify(t.inputSchema.properties)}\n`);
c.close();
