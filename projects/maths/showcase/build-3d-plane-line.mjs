// Showcase for `vector3d`: 3d_plane_line.png (the plane x + y + z = 6 and the line t(1,1,1) meet at (2,2,2)).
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
  await call("scene_new", { title: "3D plane and line", audience: "university" });
  await call("text_title", { text: "Where does a line meet a plane?", id: "ttl" });
  const w = await call("vector3d", {
    id: "lp", begin: 0, mode: "line_plane", plane: { coeffs: [1, 1, 1, 6] }, line: { point: [0, 0, 0], direction: [1, 0.5, 1.5] },
    point: [4, 4, 3], camera: { azimuth: 38, elevation: 24 },
  });
  console.log(JSON.stringify([w.data.intersection, w.data.distance, w.data.result, w.data.cas_check, w.data.objects]));
  await png("3d_plane_line.png", 1.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
