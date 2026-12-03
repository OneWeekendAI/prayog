// Showcase for `sequence`: sequence.png (cobweb of cos x + partial sums of 1/2^n) and sequence_staircase.png.
//   node projects/maths/showcase/build-sequence.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "Sequences", audience: "secondary" });
  await call("text_title", { text: "Iterating cos x, and adding up 1/2ⁿ", id: "ttl", reveal: true });
  await call("layout_axes", { id: "axl", x_range: [0, 1.5, 0.5], y_range: [0, 1.5, 0.5], rect: [90, 150, 500, 470], reveal: true });
  await call("layout_axes", { id: "axr", x_range: [0, 11, 1], y_range: [0, 1.2, 0.2], rect: [700, 150, 500, 470], reveal: true });
  const cw = await call("sequence", { mode: "cobweb", axes: "axl", id: "cw", f: "cos(x)", x0: 1, steps: 14 });
  assert.ok(Math.abs(cw.data.limit - 0.7390851332) < 1e-6);
  const ps = await call("sequence", { mode: "partial_sums", axes: "axr", id: "ps", formula: "1/2^n", terms: 10, limit: 1, begin: 0, style: { color: "a", fill: "a" } });
  assert.ok(Math.abs(ps.data.sums[9] - (1 - 2 ** -10)) < 1e-12);
  await call("text_add", { id: "capl", text: "x ← cos x  settles at 0.739", at: [340, 690], size: 24, align: "center", reveal: true });
  await call("text_add", { id: "capr", text: "Sₙ = 1/2 + 1/4 + … → 1", at: [950, 690], size: 24, align: "center", reveal: true });
  await lint("sequence");
  await png("sequence.png", Math.max(cw.data.end, ps.data.end) + 2.5);

  await call("scene_new", { title: "Staircase", audience: "secondary" });
  await call("text_title", { text: "aₙ = 1/n inside the band 0 ± 0.1", id: "ttl", reveal: true });
  await call("layout_axes", { id: "ax", x_range: [0, 20, 5], y_range: [-0.1, 1, 0.25], rect: [200, 140, 880, 500], reveal: true });
  const st = await call("sequence", { mode: "staircase", axes: "ax", id: "st", formula: "1/n", terms: 20, limit: 0, eps: 0.1, display: "steps" });
  assert.equal(st.data.n_eps, 11);
  await lint("staircase");
  await png("sequence_staircase.png", st.data.end + 0.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
