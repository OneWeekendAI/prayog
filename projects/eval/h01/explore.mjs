import { writeFileSync } from "node:fs";
import { connect } from "./mcp.mjs";
const c = await connect();
let out = "";
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["graph_point_on", "shape_point", "text_value", "graph_function", "graph_hline", "text_table", "layout_axes", "lesson_storyboard", "timeline_beat"]) out += `==== ${t}\n` + JSON.stringify(await c.call("help", { topic: t })).slice(0, 1800) + "\n";
writeFileSync("/tmp/h01-help.txt", out);
c.close();
