import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Chain rule and product rule", length: "45", audience: "higher secondary / pre-university calculus" } });
console.log(JSON.stringify(p).slice(0, 4000));
for (const u of ["prayog://catalog", "prayog://style-guide"]) {
  const r = await c.request("resources/read", { uri: u });
  console.log("=====", u);
  console.log(r.contents.map((x) => x.text).join("\n").slice(0, 7000));
}
await c.call("toolsets_enable", { names: ["object", "style", "number", "shape", "text", "layout", "group", "anim", "timeline", "graph", "math", "lesson", "output"] });
for (const t of ["text_equation", "anim_highlight", "shape_box", "layout_row"]) {
  try { const h = await c.call("help", { topic: t }); console.log("==", t, JSON.stringify(h.data?.schema?.properties ?? h).slice(0, 1500)); } catch (e) { console.log(t, e.message.slice(0, 100)); }
}
c.close();
