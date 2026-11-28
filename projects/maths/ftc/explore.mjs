// Dump the make_lesson prompt, resources and tool schemas to /tmp/ftc-explore (study aid, not part of the build).
import { mkdirSync, writeFileSync } from "node:fs";
import { connect } from "./mcp.mjs";
const out = "/tmp/ftc-explore";
mkdirSync(out, { recursive: true });
const c = await connect();
const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "The Fundamental Theorem of Calculus", length_seconds: "75", audience: "first-year university" } });
writeFileSync(`${out}/prompt.txt`, p.messages.map((m) => m.content.text).join("\n---\n"));
writeFileSync(`${out}/resources.json`, JSON.stringify(await c.request("resources/list", {}), null, 1));
for (const u of ["schema", "catalog", "style-guide"]) {
  const r = await c.request("resources/read", { uri: `prayog://${u}` });
  writeFileSync(`${out}/${u}.md`, r.contents[0].text);
}
const tl = await c.request("tools/list", {});
writeFileSync(`${out}/tools.json`, JSON.stringify(tl.tools.map((t) => ({ name: t.name, d: t.description, p: t.inputSchema })), null, 1));
for (const t of process.argv.slice(2)) console.log(JSON.stringify(tl.tools.find((x) => x.name === t)));
c.close();
