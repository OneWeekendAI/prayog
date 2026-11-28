// V1c parity: native (prayog-raster via export_png) vs web Canvas2D (Playwright + vite dev) at the same size and times.
// Usage: node scripts/v1c-parity.mjs   (writes exports/v1c/parity/*.png and prints mean abs diff per frame)
import { start, root } from "./v1c-mcp.mjs";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
const require = createRequire(root + "/web/package.json");
const { chromium } = require("@playwright/test");
const CASES = { pythagoras: [39.3, 44.9, 50.9], balance: [3.9, 17, 33.8], derivative: [4.0, 9.5, 15.5], stress: [5.7, 6.3, 6.6] };
const pathOf = (n) => (n === "stress" ? "exports/v1c/stress/scene.json" : `projects/maths/v1c-${n}/scene.json`);
const W = 1280, out = `${root}/exports/v1c/parity`;
mkdirSync(out, { recursive: true });
const m = await start();
for (const [name, ts] of Object.entries(CASES)) {
  await m.call("scene_open", { path: pathOf(name) });
  for (const t of ts) await m.call("export_png", { t, width: W, path: `exports/v1c/parity/${name}-${t}-native.png` });
}
m.close();
const dev = spawn("npx", ["vite", "--host", "127.0.0.1", "--port", "5199", "--strictPort"], { cwd: root + "/web", stdio: "ignore" });
await new Promise((r) => setTimeout(r, 4000));
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
page.on("pageerror", (e) => console.log("pageerror", e));
await page.goto("http://127.0.0.1:5199/");
await page.waitForTimeout(1500);
const rows = [];
for (const [name, ts] of Object.entries(CASES)) {
  const sceneJson = readFileSync(`${root}/${pathOf(name)}`, "utf8");
  for (const t of ts) {
    const native = readFileSync(`${out}/${name}-${t}-native.png`).toString("base64");
    const r = await page.evaluate(async ({ sceneJson, t, native, W }) => {
      const wasm = await import("/src/wasm.ts"); const rend = await import("/src/render.ts"); const font = await import("/src/font.ts");
      await font.loadSceneFont(); await wasm.loadWasm();
      const eng = new wasm.Engine(sceneJson); const meta = JSON.parse(eng.meta_json());
      const H = Math.round((W * meta.viewport.h) / meta.viewport.w);
      const cv = new OffscreenCanvas(W, H); rend.drawScene(cv.getContext("2d"), JSON.parse(eng.frame_json(t)), meta, W, H);
      const nb = await createImageBitmap(await (await fetch("data:image/png;base64," + native)).blob());
      const a = new OffscreenCanvas(W, H).getContext("2d", { willReadFrequently: true }); a.drawImage(nb, 0, 0, W, H);
      const A = a.getImageData(0, 0, W, H).data, B = cv.getContext("2d").getImageData(0, 0, W, H).data;
      const diff = new OffscreenCanvas(W, H), dc = diff.getContext("2d"), D = dc.createImageData(W, H);
      let sum = 0, n = 0, big = 0;
      for (let i = 0; i < A.length; i += 4) { let d = 0; for (let k = 0; k < 3; k++) d += Math.abs(A[i + k] - B[i + k]); d /= 3; sum += d; n++; if (d > 40) big++; const v = Math.min(255, d * 4); D.data[i] = v; D.data[i + 1] = v; D.data[i + 2] = v; D.data[i + 3] = 255; }
      dc.putImageData(D, 0, 0);
      const tob64 = async (c) => { const b = await c.convertToBlob({ type: "image/png" }); const u = new Uint8Array(await b.arrayBuffer()); let s = ""; for (const x of u) s += String.fromCharCode(x); return btoa(s); };
      return { mean: sum / n / 255 * 100, bigPct: big / n * 100, web: await tob64(cv), diff: await tob64(diff) };
    }, { sceneJson, t, native, W });
    writeFileSync(`${out}/${name}-${t}-web.png`, Buffer.from(r.web, "base64"));
    writeFileSync(`${out}/${name}-${t}-diff.png`, Buffer.from(r.diff, "base64"));
    console.log(`${name} t=${t}: mean abs diff ${r.mean.toFixed(3)}%  pixels>40/255: ${r.bigPct.toFixed(2)}%`);
  }
}
await browser.close(); dev.kill();
