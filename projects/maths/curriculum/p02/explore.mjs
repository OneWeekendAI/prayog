import { connect } from "./mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["shape_rect", "anim_rotate", "group_create", "shape_brace", "timeline_beat", "lesson_storyboard", "text_equation", "export_video"]) {
  const r = await c.call("help", { topic: t });
  console.log("=====", t, "\n", typeof r === "string" ? r.slice(0, 2200) : JSON.stringify(r).slice(0, 2200));
}
c.close();
