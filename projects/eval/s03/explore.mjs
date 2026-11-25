import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["shape_segment", "cas"]) { const r = await c.call("help", { topic: t }); const s = JSON.stringify(r.data?.schema?.properties ?? r); console.log("=== " + t + "\n" + s.slice(0, 1500)); }
console.log(JSON.stringify(await c.call("cas", { op: "equivalent", expr: "2^(ln(x)/ln(2))", other: "x" })));
console.log(JSON.stringify(await c.call("cas", { op: "evaluate", expr: "ln(32)/ln(2)" })));
console.log(JSON.stringify(await c.call("cas", { op: "equivalent", expr: "ln(a*b)", other: "ln(a)+ln(b)" })));
c.close();
