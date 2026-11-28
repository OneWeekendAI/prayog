// Node smoke test: load built wasm, run the demo scene at t=0, mid, end.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const wasmDir = join(root, "web/src/wasm");
const { initSync, Engine, validate_json } = await import(join(wasmDir, "prayog_wasm.js"));
initSync({ module: readFileSync(join(wasmDir, "prayog_wasm_bg.wasm")) });

const json = readFileSync(join(root, "web/src/scenes/derivative-of-sin.json"), "utf8");
assert.equal(validate_json(json), "[]", "demo scene validates");
const broken = JSON.parse(json);
const graph = broken.objects.find((o) => o.type === "graph");
assert.ok(graph, "demo has a graph");
graph.on = "nope";
const bad = JSON.parse(validate_json(JSON.stringify(broken)));
assert.ok(bad.some((e) => e.includes("nope")), "validation catches unknown id");

const eng = new Engine(json);
const d = eng.duration();
assert.ok(d > 0);
const counts = [];
for (const t of [0, d / 2, d]) {
  const a = eng.frame_json(t);
  assert.equal(a, eng.frame_json(t), `deterministic at t=${t}`);
  const list = JSON.parse(a);
  assert.ok(Array.isArray(list) && list.length > 0, `non-empty at t=${t}`);
  counts.push(list.length);
}
assert.ok(counts[0] < counts[1] && counts[1] < counts[2], `item count grows: ${counts}`);
console.log(`smoke ok: duration=${d}s items at 0/mid/end = ${counts.join("/")}`);
