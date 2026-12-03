// Showcase for `argand`: argand.png (6th roots of unity with polygon) and argand_multiply.png ((3+4i)(2-i)... as rotate+scale).
//   node projects/maths/showcase/build-argand.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "Roots of unity", audience: "secondary" });
  await call("text_title", { text: "The 6th roots of unity: z⁶ = 1", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-2, 2, 2], y_range: [-1.5, 1.5, 1.5], rect: [320, 110, 640, 480], reveal: true });
  const r = await call("argand", { mode: "roots", axes: "ax", id: "rt", n: 6 });
  assert.equal(r.data.roots.length, 6);
  assert.ok(Math.abs(r.data.angles[0] + (2 * Math.PI) / 3) < 1e-9);
  await call("text_add", { id: "cap", text: "sum = 0, product = −1, a regular hexagon", at: [640, 690], size: 26, align: "center", reveal: true });
  await lint("roots");
  await png("argand.png", r.data.end + 1);

  await call("scene_new", { title: "Multiplying complex numbers", audience: "secondary" });
  await call("text_title", { text: "(3 + 4i)(2 − i): rotate by arg b, scale by |b|", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-2, 12, 2], y_range: [-2, 7, 2], rect: [240, 100, 800, 514], reveal: true });
  const m = await call("argand", { mode: "multiply", axes: "ax", id: "mu", a: "3+4i", b: "2-i" });
  assert.ok(Math.abs(m.data.product[0] - 10) < 1e-9 && Math.abs(m.data.product[1] - 5) < 1e-9);
  await call("text_add", { id: "cap", text: "|ab| = |a||b| = 5·√5,  arg ab = arg a + arg b", at: [640, 690], size: 26, align: "center", reveal: true });
  await lint("multiply");
  await png("argand_multiply.png", m.data.end + 1);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
