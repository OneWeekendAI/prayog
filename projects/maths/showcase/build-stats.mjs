// Showcase for `scatter_fit` and `distribution`: scatter_fit.png and distribution.png.
//   node projects/maths/showcase/build-stats.mjs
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
  // CAS: sxx = 10, sxy = 9 -> slope 0.9, intercept 4 - 0.9*3 = 1.3, r = 9/sqrt(10*10) = 0.9.
  assert.ok(Math.abs((await ev("9/10")) - 0.9) < 1e-12);
  assert.ok(Math.abs((await ev("4-0.9*3")) - 1.3) < 1e-12);
  assert.ok(Math.abs((await ev("9/sqrt(10*10)")) - 0.9) < 1e-12);
  assert.ok(Math.abs((await ev("erf(1/sqrt(2))")) - 0.6826894921) < 1e-9);
  assert.ok(Math.abs((await ev("120*0.3^3*0.7^7")) - 0.266827932) < 1e-9);

  await call("scene_new", { title: "Fit showcase", audience: "secondary" });
  await call("var_add", { name: "m", value: 0 });
  const f = await call("scatter_fit", { id: "sf", points: [[1, 2], [2, 3], [3, 5], [4, 4], [5, "6+m"]], y_range: [0, 12], title: "Study hours vs score", x_label: "hours", y_label: "score", reveal: true });
  assert.ok(Math.abs(f.data.slope - 0.9) < 1e-9 && Math.abs(f.data.r - 0.9) < 1e-9);
  for (let i = 0; i < 5; i++) await call("anim_fade_in", { target: `sf_pt${i}`, duration: 0.5, start: 0.2 + 0.2 * i });
  await call("anim_draw", { target: "sf_fit", duration: 1.2, start: 1.6 });
  await call("anim_tween_var", { var: "m", from: 0, to: 4, duration: 2, start: 2.8 });
  await lint("scatter_fit");
  await png("scatter_fit.png", 2.7);
  await png("scatter_fit_moved.png", 5.5);

  await call("scene_new", { title: "Distribution showcase", audience: "secondary" });
  await call("distribution", { id: "bn", kind: "binomial", n: 10, p: 0.3, a: 2, b: 4, title: "Binomial(10, 0.3)", x_label: "successes k", y_label: "P(X = k)", at: [30, 20, 620, 680], reveal: true });
  await call("distribution", { id: "nm", kind: "normal", mu: 0, sigma: 1, a: -1, b: 1, title: "Standard normal", x_label: "z", at: [660, 20, 610, 680], reveal: true });
  await lint("distribution");
  await png("distribution.png", 6);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
