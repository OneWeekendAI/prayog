import { connect } from "../../taylor/mcp.mjs";
import { writeFileSync } from "node:fs";
const m = await connect();
const out = process.argv[2];
const p = await m.request("prompts/get", { name: "make_lesson", arguments: { topic: "Arithmetic and geometric series", audience: "secondary school" } });
writeFileSync(out + "/prompt.txt", JSON.stringify(p, null, 1));
for (const u of ["prayog://catalog", "prayog://style-guide"]) {
  const r = await m.request("resources/read", { uri: u });
  writeFileSync(out + "/" + u.split("//")[1] + ".txt", r.contents.map((c) => c.text).join("\n"));
}
const t = await m.request("tools/list", {});
writeFileSync(out + "/tools.json", JSON.stringify(t.tools.map((x) => ({ n: x.name, d: x.description, s: x.inputSchema })), null, 0));
console.log(t.tools.length);
m.close();
