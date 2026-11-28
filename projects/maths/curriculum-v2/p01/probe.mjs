import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "math", "lesson", "output"] });
await c.call("scene_new", { audience: "primary" }).catch((e) => console.log("scene_new", e.message));
console.log(JSON.stringify(await c.call("layout_columns_addition", { id: "col", a: 38, b: 27, op: "+", at: [400, 300], size: 90 })).slice(0, 1500));
console.log(JSON.stringify(await c.call("layout_number_line", { id: "nl", range: [35, 70, 5], at: [640, 520], length: 1100 })).slice(0, 600));
console.log(JSON.stringify(await c.call("number_line_jump", { id: "j0", line: "nl", from: 38, to: 58, label: "+20" })).slice(0, 800));
console.log(JSON.stringify(await c.call("object_find", {})).slice(0, 2500));
c.close();
