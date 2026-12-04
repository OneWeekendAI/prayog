// Showcase for the `chart` tool: a variable-driven bar chart and pie, animated by tweening one variable.
//   node projects/maths/showcase/build-chart.mjs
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
  // CAS: final values at g = 1 are 6, 5, 5, 4 (total 20): shares 30, 25, 25, 20 percent.
  const ev = async (e) => Number(await call("cas", { op: "evaluate", expr: e }));
  assert.equal(await ev("2+4*1"), 6);
  assert.equal(await ev("3+2*1"), 5);
  assert.equal(await ev("100*6/(6+5+5+4)"), 30);
  assert.equal(await ev("100*4/(6+5+5+4)"), 20);

  await call("scene_new", { title: "Chart showcase", audience: "secondary" });
  await call("var_add", { name: "g", value: 0 });
  const vals = ["2+4*g", 5, "3+2*g", 4];
  const labels = ["Rain", "Sun", "Wind", "Snow"];
  await call("chart", { kind: "bar", id: "bars", labels, values: vals, y_range: [0, 8], at: [30, 30, 620, 660], title: "Days per season", y_label: "days", colors: ["a", "b", "c", "d"], reveal: true });
  await call("chart", { kind: "pie", id: "pie", labels, values: vals, at: [660, 30, 610, 660], title: "Share", decimals: 0, colors: ["a", "b", "c", "d"], reveal: true });
  await call("anim_tween_var", { var: "g", from: 0, to: 1, duration: 2, start: 2.0 });
  const l = await call("lint_scene", {});
  const iss = l.data?.issues ?? [];
  console.log("lint:", l.data?.clean ? "clean" : JSON.stringify(iss).slice(0, 2500));
  await png("chart.png", 5);
  await png("chart_start.png", 1.9);
  await call("scene_save", { path: "projects/maths/showcase/chart.scene.json" });
  assert.ok(l.data?.clean, "lint not clean");

  // Raw data: histogram (data 1..10 + edges), box (Tukey hinges) and error bars.
  await call("scene_new", { title: "Chart data showcase", audience: "secondary" });
  const h = await call("chart", { kind: "histogram", id: "hist", data: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 4.5, 5.5], bins: [1, 4, 7, 10], at: [30, 30, 410, 660], title: "Histogram of raw data", x_label: "value", reveal: true });
  assert.deepEqual(h.data.counts, [3, 5, 4]);
  const b = await call("chart", { kind: "box", id: "bx", data: [1, 2, 3, 4, 5, 6, 7, 8, 9, 30], quartile_method: "inclusive", at: [450, 30, 360, 660], title: "Box plot", reveal: true });
  assert.deepEqual(b.data.series[0].outliers, [30]);
  await call("chart", { kind: "bar", id: "eb", labels: ["A", "B", "C"], values: [4, 6, 5], err: [1, [2, 0.5], 1.5], y_range: [0, 10], at: [820, 30, 450, 660], title: "Bars with error bars", colors: ["a", "b", "c"], reveal: true });
  const l2 = await call("lint_scene", {});
  console.log("lint2:", l2.data?.clean ? "clean" : JSON.stringify(l2.data?.issues ?? []).slice(0, 2500));
  await png("chart_data.png", 4);
  assert.ok(l2.data?.clean, "lint2 not clean");
} catch (e) {
  console.error("build FAILED:", e.message.slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
