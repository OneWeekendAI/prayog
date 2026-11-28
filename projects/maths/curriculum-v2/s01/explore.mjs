import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, root } from "../../taylor/mcp.mjs";
const here = join(root, "projects/maths/curriculum-v2/s01");
const c = await connect();
const p = await c.request("prompts/get", { name: "make_lesson", arguments: { topic: "Quadratics: completing the square and roots", audience: "secondary school" } });
writeFileSync(join(here, "_prompt.txt"), JSON.stringify(p, null, 1));
for (const n of ["catalog", "style-guide"]) {
  const r = await c.request("resources/read", { uri: `prayog://${n}` });
  writeFileSync(join(here, `_${n}.txt`), r.contents.map((x) => x.text).join("\n"));
}
c.close();
