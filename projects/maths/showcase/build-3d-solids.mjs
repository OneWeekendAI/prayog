// Showcase for `solid3d`: 3d_solids.png (a row of labelled solids, the pyramid in the middle so it is seen face-on), 3d_sphere.png (one sphere with axes).
//   node projects/maths/showcase/build-3d-solids.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "3D solids", audience: "secondary" });
  await call("text_title", { text: "Volume and surface area of solids", id: "ttl" });
  const w = await call("solid3d", {
    id: "s", begin: 0, camera: { azimuth: 22, elevation: 20 },
    solids: [
      { kind: "cube", side: 2, color: "#ff8a65" },
      { kind: "cylinder", radius: 1, height: 2.5, color: "#5aa0ff" },
      { kind: "pyramid", sides: 4, side: 2.4, height: 2.5, color: "#ffd166" },
      { kind: "cone", radius: 1.2, height: 2.5, color: "#7ad9a0" },
      { kind: "sphere", radius: 1.5, color: "#c792ea" },
    ],
  });
  console.log(JSON.stringify(w.data.solids.map((s) => [s.kind, s.volume_text, s.area_text])));
  await png("3d_solids.png", 1.5);

  await call("scene_new", { title: "3D sphere", audience: "secondary" });
  await call("text_title", { text: "A sphere of radius 3", id: "ttl" });
  const sp = await call("solid3d", { id: "s", begin: 0, camera: { azimuth: 30, elevation: 22 }, solids: [{ kind: "sphere", radius: 3, color: "#5aa0ff", name: "Sphere, r = 3" }] });
  console.log(sp.data.solids[0].volume_text, sp.data.solids[0].area_text, sp.data.objects);
  await png("3d_sphere.png", 1.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
