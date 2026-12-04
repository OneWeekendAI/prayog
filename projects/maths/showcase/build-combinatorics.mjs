// Showcase for `combinatorics`: combinatorics.png (Pascal's triangle, C(6,2) marked), combinatorics_arrangements.png (P(4,2) = 12 chips).
//   node projects/maths/showcase/build-combinatorics.mjs   (needs target/release/prayog-mcp)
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
try {
  await call("scene_new", { title: "Pascal", audience: "secondary" });
  await call("text_title", { text: "Pascal's triangle", id: "ttl", reveal: true });
  const p = await call("combinatorics", { mode: "pascal", rows: 8, highlight: { n: 6, k: 2 }, id: "pt", rect: [140, 110, 1000, 580] });
  assert.deepEqual(p.data.rows[6], [1, 6, 15, 20, 15, 6, 1]);
  await lint("pascal");
  await png("combinatorics.png", p.data.end + 0.5);

  await call("scene_new", { title: "Arrangements", audience: "secondary" });
  await call("text_title", { text: "Arranging 2 of 4 letters in order", id: "ttl", reveal: true });
  const a = await call("combinatorics", { mode: "arrangements", items: ["A", "B", "C", "D"], r: 2, id: "ar", rect: [240, 110, 800, 580] });
  assert.equal(a.data.count, 12);
  await lint("arrangements");
  await png("combinatorics_arrangements.png", a.data.end + 0.5);

  await call("scene_new", { title: "Counting tree", audience: "secondary" });
  await call("text_title", { text: "Menu choices: 3 starters, 2 mains, 2 desserts", id: "ttl", reveal: true });
  const t = await call("combinatorics", { mode: "tree", levels: [3, 2, 2], labels: [["S1", "S2", "S3"], ["M1", "M2"], ["D1", "D2"]], id: "tr", rect: [60, 110, 1160, 580] });
  assert.equal(t.data.count, 12);
  assert.equal(t.data.nodes, 22);
  await lint("tree");
  await png("combinatorics_tree.png", t.data.end + 0.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
