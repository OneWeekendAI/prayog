// Showcase for `net3d`: 3d_net.png (a square pyramid half unfolded: faces rotating about their hinge edges, net area = surface area).
//   node projects/maths/showcase/build-3d-net.mjs   (needs target/release/prayog-mcp)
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
try {
  await call("scene_new", { title: "3D net", audience: "middle" });
  await call("text_title", { text: "Net of a cube: unfolding the surface", id: "ttl" });
  const w = await call("net3d", { id: "net", begin: 0, kind: "cube", side: 2, animate: { duration: 4, frames: 16 } });
  console.log(JSON.stringify([w.data.faces, w.data.net_area, w.data.surface_area, w.data.area_matches, w.data.frames, w.data.objects, w.data.end]));
  assert.equal(w.data.area_matches, true);
  // half way through the unfolding
  await png("3d_net.png", 0.8 + 2.0);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
