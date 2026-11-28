import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Mean, variance and the normal curve: dot plot, deviations, bell curve with sigma bands", length: "45", audience: "secondary school" } });
console.log(p.messages.map((m) => m.content.text).join("\n").slice(0, 3500));
for (const u of ["prayog://catalog", "prayog://style-guide"]) { const r = await c.request("resources/read", { uri: u }); console.log("=====", u); console.log(r.contents.map(x=>x.text).join("\n").slice(0, 9000)); }
c.close();
