import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["graph_parametric", "shape_segment", "graph_vline"]) { const h = await c.call("help", { topic: t }); const p = h.data?.schema?.properties ?? h; delete p.id; delete p.label; delete p.group; delete p.reveal; delete p.style; console.log("==", t, JSON.stringify(p).slice(0, 1500)); }
c.close();
