// Showcase for `matrix_grid` + `matrix_row_op` and grid_transform det_area: matrix_grid.png and linear_transform.png.
//   node projects/maths/showcase/build-matrix.mjs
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
const ev = async (e) => Number(await call("cas", { op: "evaluate", expr: e }));
const lint = async (what) => {
  const l = await call("lint_scene", {});
  console.log(what, "lint:", l.data?.clean ? "clean" : JSON.stringify(l.data?.issues ?? []).slice(0, 2500));
  assert.ok(l.data?.clean, `${what}: lint not clean`);
};
try {
  // CAS: (2,3,-1) solves the system; det [[2,1],[1,2]] = 3
  assert.equal(await ev("2*2+3-(-1)"), 8);
  assert.equal(await ev("-3*2-3+2*(-1)"), -11);
  assert.equal(await ev("-2*2+3+2*(-1)"), -3);
  assert.equal(await ev("2*2-1*1"), 3);

  await call("scene_new", { title: "Gauss-Jordan", audience: "secondary" });
  await call("text_title", { text: "Row reduction: [A | b]", id: "ttl", reveal: true });
  await call("matrix_grid", { id: "g", rows: [[2, 1, -1, 8], [-3, -1, 2, -11], [-2, 1, 2, -3]], augment: 3, at: [640, 390], cell_size: [130, 90], text_size: 42, reveal: true });
  const o1 = await call("matrix_row_op", { matrix: "g", op: "scale", i: 1, k: "1/2" });
  const o2 = await call("matrix_row_op", { matrix: "g", op: "add", target: 2, source: 1, k: 3 });
  assert.deepEqual(o2.data.matrix[1], ["0", "1/2", "1/2", "1"]);
  await lint("matrix_grid");
  await png("matrix_grid.png", o2.data.start + 1.4);

  await call("scene_new", { title: "Linear map", audience: "secondary" });
  await call("layout_axes", { id: "ax", x_range: [-2, 4, 1], y_range: [-2, 4, 1], rect: [380, 70, 620, 620], reveal: true });
  const g = await call("grid_transform", { axes: "ax", matrix: [[2, 1], [1, 2]], id: "lt", det_area: true, range: 4, reveal: true });
  assert.equal(g.data.det, 3);
  await call("text_math", { id: "mx", tex: "A=\\begin{pmatrix}2&1\\\\1&2\\end{pmatrix}", at: [190, 360], size: 40 , reveal: true });
  await lint("linear_transform");
  await png("linear_transform.png", 3);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
