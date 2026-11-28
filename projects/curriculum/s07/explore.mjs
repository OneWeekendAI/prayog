import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Conditional probability and Bayes: tree diagram, disease test example", length: "45", audience: "secondary school" } });
console.log(JSON.stringify(p).slice(0, 3500));
for (const u of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri: u }); console.log("=====", u); console.log(r.contents.map(x=>x.text).join("\n").slice(0, 7000)); }
c.close();
