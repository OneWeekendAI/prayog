// Showcase for `vector3d`: 3d_vectors.png (a x b with the parallelogram they span; |a x b| is its area).
//   node projects/maths/showcase/build-3d-vectors.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "3D vectors", audience: "university" });
  await call("text_title", { text: "The cross product: a × b and the parallelogram", id: "ttl" });
  const w = await call("vector3d", {
    id: "cp", begin: 0, mode: "cross", a: [3, 0.5, 0], b: [0.5, 2.5, 1], angle: true, dot: true, cross_scale: 0.5,
    camera: { azimuth: 38, elevation: 24 },
  });
  console.log(JSON.stringify([w.data.cross, w.data.magnitude, w.data.angle_deg, w.data.cas_check, w.data.objects]));
  await png("3d_vectors.png", 1.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
