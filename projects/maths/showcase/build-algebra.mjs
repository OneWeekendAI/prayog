// Showcase for `inequality_region` and `conic`: inequality_region.png (LP feasible region), inequality_region_line.png
// (number line), conic.png (ellipse with foci / directrix / focal distances), conic_eccentricity.png (e = 1 frame).
//   node projects/maths/showcase/build-algebra.mjs   (needs target/release/prayog-mcp)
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
  // ---- LP feasible region
  await call("scene_new", { title: "Linear programming", audience: "secondary" });
  await call("text_title", { text: "Maximise 3x + 2y on the feasible region", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-1, 7, 1], y_range: [-1, 5, 1], rect: [150, 120, 800, 560], reveal: true });
  const lp = await call("inequality_region", { mode: "plane", axes: "ax", id: "lp", constraints: ["x+y<=4", "x+3*y<=6", "x>=0", "y>=0"], objective: "3*x+2*y", begin: 0.5 });
  assert.equal(lp.data.area, 5);
  assert.deepEqual(lp.data.objective.best, [4, 0]);
  assert.equal(lp.data.objective.value, 12);
  await call("text_add", { id: "k1", text: "x + y ≤ 4", at: [4.75, 1.6], space: "ax", size: 24, align: "left", style: { color: "a" }, reveal: true });
  await call("text_add", { id: "k2", text: "x + 3y ≤ 6", at: [5.1, 0.35], space: "ax", size: 24, align: "left", style: { color: "c" }, reveal: true });
  await lint("inequality_region");
  await png("inequality_region.png", lp.data.end + 2.5);

  // ---- number line
  await call("scene_new", { title: "Number line", audience: "secondary" });
  await call("text_title", { text: "Solving inequalities on a number line", id: "ttl", reveal: true });
  const nl = await call("inequality_region", { mode: "line", id: "nl", constraints: ["-2<=x<5", "|x-1|<2"], at: [700, 250], range: [-4, 7] });
  assert.equal(nl.data.text, "(-1, 3)");
  const un = await call("inequality_region", { mode: "line", id: "un", constraints: ["x>3 or x<=-1"], at: [700, 520], range: [-4, 7] });
  assert.equal(un.data.text, "(-∞, -1] ∪ (3, ∞)");
  await lint("inequality_region_line");
  await png("inequality_region_line.png", Math.max(nl.data.end, un.data.end) + 0.5);

  // ---- ellipse
  await call("scene_new", { title: "Ellipse", audience: "secondary" });
  await call("text_title", { text: "Ellipse x²/25 + y²/9 = 1: d₁ + d₂ = 2a", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-8, 8, 2], y_range: [-4.5, 4.5, 1], rect: [140, 120, 1000, 560], reveal: true });
  const el = await call("conic", { axes: "ax", id: "el", kind: "ellipse", a: 5, b: 3, t: 0.9, begin: 0.5 });
  assert.ok(Math.abs(el.data.point.sum - 10) < 1e-9);
  assert.equal(el.data.directrices[0].x, 6.25);
  await lint("conic");
  await png("conic.png", el.data.end + 0.5);

  // ---- eccentricity morph
  await call("scene_new", { title: "Eccentricity", audience: "secondary" });
  await call("text_title", { text: "r = l / (1 + e cos θ): one curve, e from 0.3 to 1.6", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [-6, 8, 2], y_range: [-4, 4, 1], rect: [140, 110, 1000, 520], reveal: true });
  const ec = await call("conic", { mode: "eccentricity", axes: "ax", id: "ec", e0: 0.3, e1: 1.6, l: 2, focus: [0, 0], begin: 0.5, duration: 6 });
  assert.equal(ec.data.states[0].kind, "ellipse");
  await lint("conic_eccentricity");
  // e = 1 (parabola) is reached 0.7/1.3 of the way through the tween
  const t0 = ec.data.start + 1.6;
  await png("conic_eccentricity.png", t0 + 6 * (0.7 / 1.3));
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
