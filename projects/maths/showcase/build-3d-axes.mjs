// Showcase for `world3d`: 3d_axes.png (axes, point, plane, arrow), 3d_axes_flat.png, 3d_axes_ortho.png.
//   node projects/maths/showcase/build-3d-axes.mjs   (needs target/release/prayog-mcp)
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
const scene = {
  points: [{ at: [2, 1, 1.5], label: "P(2, 1, 1.5)", color: "#ffd166" }, { at: [-1, -2, 0.5], color: "#ff7a90" }],
  arrows: [{ from: [0, 0, 0], to: [2, 1, 1.5], color: "#ffd166", width: 3 }],
  lines: [{ from: [2, 1, 1.5], to: [2, 1, -3], color: "#9fb3d9", width: 1.5 }],
  planes: [{ point: [0, 0, 0.5], normal: [0.2, 0.1, 1], size: 2.2, color: "#6aa7ff", opacity: 0.4, grid: 4, label: "plane" }],
};
try {
  await call("scene_new", { title: "3D axes", audience: "secondary" });
  await call("text_title", { text: "Points, vectors and planes in 3D", id: "ttl" });
  const w = await call("world3d", { id: "w", begin: 0, ...scene });
  console.log(w.data);
  await png("3d_axes.png", 1.5);
  await call("scene_new", { title: "3D flat", audience: "secondary" });
  await call("world3d", { id: "w", begin: 0, style: "flat", camera: { projection: "orthographic", azimuth: 40, elevation: 30 }, ...scene });
  await png("3d_axes_flat.png", 1.5);
  await call("scene_new", { title: "3D orbit", audience: "secondary" });
  const o = await call("world3d", { id: "w", begin: 0, orbit: { azimuth_to: 120, duration: 3 }, ...scene });
  console.log(o.data.frames, o.data.end);
  await png("3d_axes_orbit.png", 2.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
