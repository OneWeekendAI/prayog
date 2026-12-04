// Showcase for `double_integral3d`: 3d_double_integral.png (z = 4 - x^2/4 - y^2/4 over [-2,2]^2: volume as a grid of Riemann columns under the surface, sum vs exact).
//   node projects/maths/showcase/build-3d-double-integral.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "3D double integral", audience: "university" });
  await call("text_title", { text: "Volume under a surface: Riemann columns", id: "ttl" });
  const w = await call("double_integral3d", {
    id: "dint", begin: 0, expr: "4 - x^2/4 - y^2/4", x_range: [-2, 2], y_range: [-2, 2], n: 8, m: 8, rule: "midpoint",
    animate: { duration: 4, frames: 5 },
  });
  console.log(JSON.stringify([w.data.n, w.data.m, w.data.riemann_sum, w.data.exact, w.data.exact_text, w.data.frames, w.data.objects, w.data.end]));
  await png("3d_double_integral.png", w.data.end + 0.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
