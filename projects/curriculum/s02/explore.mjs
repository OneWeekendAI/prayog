import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Function transformations: shift, stretch, reflect f(x)", length: "45 s", audience: "secondary school" } });
console.log(JSON.stringify(p).slice(0, 6000));
for (const u of ["prayog://catalog", "prayog://style-guide"]) {
  const r = await c.request("resources/read", { uri: u });
  console.log("=====", u); console.log(r.contents.map((x) => x.text).join("\n").slice(0, 9000));
}
c.close();
