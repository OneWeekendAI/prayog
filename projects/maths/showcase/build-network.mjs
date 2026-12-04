// Showcase for `network`: network.png (weighted graph, force layout, shortest path) and network_bonds.png (molecule-like graph, manual layout).
//   node projects/maths/showcase/build-network.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "Shortest path", audience: "secondary" });
  await call("text_title", { text: "Shortest path from A to E (Dijkstra)", id: "ttl", reveal: true });
  const names = ["A", "B", "C", "D", "E", "F"];
  const w = [["A", "B", 7], ["A", "C", 9], ["A", "F", 14], ["B", "C", 10], ["B", "D", 15], ["C", "D", 11], ["C", "F", 2], ["D", "E", 6], ["E", "F", 9]];
  const g = await call("network", {
    id: "nw", nodes: names, edges: w, layout: "force", rect: [200, 130, 880, 480],
    highlight: { shortest: ["A", "E"] },
  });
  assert.deepEqual(g.data.shortest, { path: ["A", "C", "F", "E"], length: 20 });
  assert.equal(g.data.components, 1);
  await call("text_add", { id: "cap", text: "A → C → F → E costs 9 + 2 + 9 = 20", at: [640, 670], size: 28, align: "center", reveal: true });
  await lint("network");
  await png("network.png", g.data.end + 1);

  await call("scene_new", { title: "Bonds", audience: "secondary" });
  await call("text_title", { text: "Formaldehyde-like graph: C=O is a double bond", id: "ttl", reveal: true });
  const m = await call("network", {
    id: "mol",
    nodes: [
      { id: "C", at: [640, 360], r: 38, color: "primary" },
      { id: "O", label: "O", at: [900, 360], r: 38, color: "bad" },
      { id: "H1", label: "H", at: [460, 220], r: 26, color: "b" },
      { id: "H2", label: "H", at: [460, 500], r: 26, color: "b" },
    ],
    edges: [{ from: "C", to: "O", order: 2 }, { from: "C", to: "H1" }, { from: "C", to: "H2" }],
    layout: "manual",
  });
  assert.equal(m.data.degrees.C, 3);
  await lint("bonds");
  await png("network_bonds.png", m.data.end + 1);

  await call("scene_new", { title: "Self-loops", audience: "secondary" });
  await call("text_title", { text: "A directed graph with self-loops", id: "ttl", reveal: true });
  const l = await call("network", {
    id: "lp", nodes: ["A", "B", "C"], directed: true, layout: "circular", rect: [300, 160, 680, 440],
    edges: [["A", "B", 2], ["B", "C", 3], ["C", "A", 1], ["A", "A", 5], ["C", "C", 4]],
  });
  assert.equal(l.data.degrees.A, 4);
  await lint("loops");
  await png("network_loops.png", l.data.end + 1);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
