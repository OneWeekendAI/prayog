// Showcase for `venn`: venn.png (3 sets, (A|B)-C shaded, counts) and venn_two.png (A&B, elements).
//   node projects/maths/showcase/build-venn.mjs   (needs target/release/prayog-mcp)
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { connect, root } from "../taylor/mcp.mjs";

const here = join(root, "projects/maths/showcase");
mkdirSync(here, { recursive: true });
const c = await connect();
const call = (n, a = {}) => c.call(n, a);
const png = async (name, t) => {
  const fr = await c.raw("render_frame", { t, width: 1280 });
  const im = fr.content.find((x) => x.type === "image");
  assert.ok(im, "no image");
  writeFileSync(join(here, name), Buffer.from(im.data, "base64"));
};
const lint = async (what) => {
  const l = await call("lint_scene", {});
  console.log(what, "lint:", l.data?.clean ? "clean" : JSON.stringify(l.data?.issues ?? []).slice(0, 2500));
  assert.ok(l.data?.clean, `${what}: lint not clean`);
};
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
try {
  await call("scene_new", { title: "Venn diagram", audience: "secondary" });
  await call("text_title", { text: "(A ∪ B) − C: in A or B, but not in C", id: "ttl", reveal: true });
  const v = await call("venn", {
    id: "vn", sets: { A: range(1, 6), B: range(4, 9), C: range(6, 11) }, universe: range(1, 12),
    shade: "(A|B)-C", show_counts: true, rect: [240, 90, 800, 560],
  });
  assert.equal(v.data.union_size, 11);
  assert.equal(v.data.intersection_size, 1);
  assert.equal(v.data.shaded_count, 5);
  await lint("three");
  await png("venn.png", v.data.end + 1);

  await call("scene_new", { title: "Venn two sets", audience: "secondary" });
  await call("text_title", { text: "A ∩ B: in both sets", id: "ttl", reveal: true });
  const w = await call("venn", { id: "v2", sets: { A: [1, 2, 3, 4], B: [3, 4, 5] }, shade: "A&B", rect: [240, 90, 800, 560] });
  assert.equal(w.data.shaded_count, 2);
  await call("text_add", { id: "cap", text: "|A| + |B| − |A ∩ B| = 4 + 3 − 2 = 5 = |A ∪ B|", at: [640, 680], size: 26, align: "center", reveal: true });
  await lint("two");
  await png("venn_two.png", w.data.end + 1);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
