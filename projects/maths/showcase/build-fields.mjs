// Showcase for `vector_field` and `phase_portrait`: vector_field.png and phase_portrait.png.
//   node projects/maths/showcase/build-fields.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "Vector field", audience: "secondary" });
  await call("text_title", { text: "A spinning, slightly spreading field", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-3, 3, 1], y_range: [-2, 2, 1], rect: [240, 110, 800, 540], reveal: true });
  const v = await call("vector_field", { id: "vf", axes: "ax", p: "-y + 0.2*x", q: "x + 0.2*y", density: 14, color_by_magnitude: true,
    seeds: [[0.6, 0], [1.2, 0], [0, -1.8]], steps: 500, hints: ["div", "curl"], probe: [[1.5, 1.2]], reveal: true });
  // F = (-y+0.2x, x+0.2y): div = 0.4, curl = 2
  assert.ok(Math.abs(v.data.probes[0].div - 0.4) < 1e-6 && Math.abs(v.data.probes[0].curl - 2) < 1e-6);
  await lint("vector_field");
  await png("vector_field.png", v.data.start ?? 3);

  await call("scene_new", { title: "Double well", audience: "secondary" });
  await call("text_title", { text: "Phase portrait: x' = y, y' = x - x³", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-2, 2, 1], y_range: [-1.5, 1.5, 1], rect: [240, 110, 800, 540], reveal: true });
  const p = await call("phase_portrait", { id: "pp", axes: "ax", f: "y", g: "x - x^3", arrows: 14,
    seeds: [[0.5, 0.3], [-0.5, 0.3], [1.5, 0.0], [-1.5, 0.0], [0.05, 0.9]], backward: true, reveal: true });
  assert.equal(p.data.equilibria.length, 3);
  await lint("phase_portrait");
  await png("phase_portrait.png", p.data.start ?? 3);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
