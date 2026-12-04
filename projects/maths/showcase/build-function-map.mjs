// Showcase for `function_map` and `algebra_tiles`: function_map.png (inverse of x^3 as a reflection in y = x),
// function_map_composition.png (g(f(x)) diagram) and algebra_tiles.png (x^2+5x+6 into (x+2)(x+3)).
//   node projects/maths/showcase/build-function-map.mjs   (needs target/release/prayog-mcp)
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
  // ---- inverse as a reflection
  await call("scene_new", { title: "Inverse function", audience: "secondary" });
  await call("text_title", { text: "The inverse of f(x) = x³ is its reflection in y = x", id: "ttl", reveal: true });
  const iv = await call("function_map", { mode: "inverse", f: "x^3", id: "iv", view: [-9, 9], domain: [-2.1, 2.1], a: 2, mapping: true, values: [1, 2], begin: 0.5 });
  assert.equal(iv.data.one_to_one, true);
  assert.deepEqual(iv.data.point.reflected, [8, 2]);
  await lint("function_map inverse");
  await png("function_map.png", iv.data.end + 0.5);

  // ---- composition
  await call("scene_new", { title: "Composition", audience: "secondary" });
  await call("text_title", { text: "Composite functions: f(x) = 2x + 3, g(x) = x²", id: "ttl", reveal: true });
  const co = await call("function_map", { mode: "composition", f: "2*x+3", g: "x^2", values: [1, 2, -1], id: "co", begin: 0.5, rect: [90, 170, 1100, 360] });
  assert.equal(co.data.values[0].gfx, 25);
  assert.equal(co.data.values[1].gfx, 49);
  await lint("function_map composition");
  await png("function_map_composition.png", co.data.end + 0.5);

  // ---- algebra tiles
  await call("scene_new", { title: "Algebra tiles", audience: "secondary" });
  await call("text_title", { text: "Factoring x² + 5x + 6 with algebra tiles", id: "ttl", reveal: true });
  const tl = await call("algebra_tiles", { b: 5, c: 6, id: "tl", begin: 0.5 });
  assert.deepEqual(tl.data.factors, [2, 3]);
  await lint("algebra_tiles");
  await png("algebra_tiles.png", tl.data.end + 0.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
