import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["shape_rect", "shape_arrow", "text_math", "anim_recolor", "timeline_beat"]) {
  const h = await c.call("help", { topic: t });
  const s = h.data?.schema?.properties ?? {};
  console.log("==", t);
  for (const [k, v] of Object.entries(s)) if (!["id", "label", "group", "reveal"].includes(k)) console.log("  ", k, "-", (v.description || "").slice(0, 130));
}
c.close();
