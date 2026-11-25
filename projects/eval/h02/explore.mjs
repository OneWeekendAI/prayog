import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["graph_secant", "graph_derivative", "graph_point_on", "layout_axes"]) {
  const h = await c.call("help", { topic: t });
  const s = h.data.schema;
  console.log("=====", t, h.summary);
  for (const [k, v] of Object.entries(s.properties)) if (!["id","label","style","group","reveal"].includes(k)) console.log("  ", k, "-", (v.description || "").slice(0, 160));
}
c.close();
