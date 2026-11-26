import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object","style","number","shape","text","layout","group","anim","timeline","graph","math","lesson","output","recipes"] });
for (const t of process.argv.slice(2)) { console.log("=== " + t); console.log(JSON.stringify(await c.call("help", { topic: t })).slice(0, 3500)); }
c.close();
