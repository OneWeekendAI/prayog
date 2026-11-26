import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
const want = process.argv.slice(2);
const r = await c.request("tools/list", {});
for (const t of r.tools) if (want.includes(t.name)) console.log(t.name, "-", t.description, "\n", JSON.stringify(t.inputSchema.properties), "\n req:", JSON.stringify(t.inputSchema.required));
c.close();
