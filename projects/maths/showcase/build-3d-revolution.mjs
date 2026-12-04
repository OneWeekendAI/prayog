// Showcase for `revolve3d`: 3d_revolution.png (y = sqrt(x) on [0, 4] turned about the x-axis: V = 8π, a wedge cut away)
// and 3d_washer.png (washer method: the region between sqrt(x) and x^2/4 on [0, 2] turned about the x-axis, V = 8π/5).
//   node projects/maths/showcase/build-3d-revolution.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "3D revolution", audience: "university" });
  await call("text_title", { text: "Solid of revolution: the disc method", id: "ttl" });
  const w = await call("revolve3d", {
    id: "rev", begin: 0, expr: "sqrt(x)", x_range: [0, 4], sweep: 4.71, disc_at: 2.5, segments: 64, resolution: 48,
    camera: { azimuth: 28, elevation: 22 },
  });
  console.log(JSON.stringify([w.data.volume_text, w.data.volume_numeric, w.data.cas_check, w.data.objects]));
  await png("3d_revolution.png", 1.5);
  await call("scene_new", { title: "3D washer", audience: "university" });
  await call("text_title", { text: "Solid of revolution: the washer method", id: "ttl" });
  const wa = await call("revolve3d", {
    id: "wash", begin: 0, expr: "sqrt(x)", inner: "x^2/4", x_range: [0, 2], sweep: 4.71, disc_at: 1, segments: 64, resolution: 48,
    camera: { azimuth: 28, elevation: 22 },
  });
  console.log(JSON.stringify([wa.data.method, wa.data.volume_text, wa.data.volume_numeric, wa.data.cas_check, wa.data.objects]));
  assert.equal(wa.data.method, "washer");
  await png("3d_washer.png", 1.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
