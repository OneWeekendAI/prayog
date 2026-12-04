// Showcase for `surface3d`: 3d_surface.png (height-coloured z = sin(x) cos(y) with contours and a tangent point).
//   node projects/maths/showcase/build-3d-surface.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "3D surface", audience: "university" });
  await call("text_title", { text: "Partial derivatives on a surface", id: "ttl" });
  const w = await call("surface3d", {
    id: "sf", begin: 0, expr: "sin(x)*cos(y)", x_range: [-3, 3], y_range: [-3, 3], resolution: 56,
    colormap: "viridis", contours: 6, point: [0.8, 0.6], partials: true, camera: { azimuth: 38, elevation: 30 },
  });
  console.log(JSON.stringify([w.data.z_min, w.data.z_max, w.data.point, w.data.objects]));
  await png("3d_surface.png", 1.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
