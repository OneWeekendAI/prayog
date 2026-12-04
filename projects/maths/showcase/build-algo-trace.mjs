// Showcase for `algo_trace`: algo_trace.png (bubble sort mid-way), algo_trace_search.png (binary search), algo_trace_stack.png (stack).
//   node projects/maths/showcase/build-algo-trace.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "Bubble sort", audience: "secondary" });
  await call("text_title", { text: "Bubble sort", id: "ttl", reveal: true });
  const b = await call("algo_trace", { array: [5, 2, 9, 1, 5, 6], algorithm: "bubble_sort", bars: true, id: "bs", rect: [140, 110, 1000, 580] });
  assert.deepEqual(b.data.result, [1, 2, 5, 5, 6, 9]);
  assert.equal(b.data.swaps, 6);
  await lint("bubble");
  await png("algo_trace.png", b.data.start + 0.9 + 0.6 * 14 + 0.3);

  await call("scene_new", { title: "Binary search", audience: "secondary" });
  await call("text_title", { text: "Binary search for 13", id: "ttl", reveal: true });
  const s = await call("algo_trace", { array: [1, 3, 5, 7, 9, 11, 13, 15], algorithm: "binary_search", target: 13, id: "bin", rect: [140, 110, 1000, 580] });
  assert.equal(s.data.found_index, 6);
  await lint("search");
  await png("algo_trace_search.png", s.data.start + 5.1);

  await call("scene_new", { title: "Stack", audience: "secondary" });
  await call("text_title", { text: "A stack: last in, first out", id: "ttl", reveal: true });
  const k = await call("algo_trace", { array: [3, 5, 8], algorithm: "stack", ops: ["push 3", "push 5", "push 9", "pop", "push 8"], id: "stk", rect: [140, 110, 1000, 580] });
  assert.deepEqual(k.data.result, [3, 5, 8]);
  await lint("stack");
  await png("algo_trace_stack.png", k.data.end);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
