// Showcase for `number_theory`: number_theory.png (sieve to 100), number_theory_tree.png (factor tree of 360),
// number_theory_clock.png (times table 2 mod 12... and 9 + 7 mod 12).
//   node projects/maths/showcase/build-number-theory.mjs   (needs target/release/prayog-mcp)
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
  await call("scene_new", { title: "Sieve", audience: "secondary" });
  await call("text_title", { text: "Sieve of Eratosthenes", id: "ttl", reveal: true });
  const sv = await call("number_theory", { mode: "sieve", n: 100, id: "sv", rect: [240, 110, 800, 580] });
  assert.equal(sv.data.count, 25);
  await lint("sieve");
  await png("number_theory.png", sv.data.end + 0.5);

  await call("scene_new", { title: "Factor tree", audience: "secondary" });
  await call("text_title", { text: "Prime factor tree", id: "ttl", reveal: true });
  const ft = await call("number_theory", { mode: "factor_tree", n: 360, id: "ft", rect: [240, 120, 800, 560] });
  assert.equal(ft.data.equation, "360 = 2^3 * 3^2 * 5");
  await lint("factor tree");
  await png("number_theory_tree.png", ft.data.end + 0.5);

  await call("scene_new", { title: "Clock", audience: "secondary" });
  await call("text_title", { text: "Clock arithmetic and times tables", id: "ttl", reveal: true });
  const a = await call("number_theory", { mode: "clock", m: 12, add: [9, 7], id: "ck", rect: [20, 110, 620, 580], begin: 0 });
  assert.equal(a.data.result, 4);
  const b = await call("number_theory", { mode: "clock", m: 20, times: 3, id: "tt", rect: [640, 110, 620, 580], begin: 0 });
  assert.equal(b.data.chords[7][1], 1);
  await lint("clock");
  await png("number_theory_clock.png", Math.max(a.data.end, b.data.end) + 0.5);
} catch (e) {
  console.error("build FAILED:", String(e.message).slice(0, 2500));
  process.exitCode = 1;
} finally {
  c.close();
}
