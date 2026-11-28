// V2c manual run (LIVE network): open the built web editor in a real browser, add an icon through the real
// Iconify search, export a short MP4 from the Export dialog and confirm a file is produced.
// Usage: (cd web && npm run build) && node scripts/v2c-web.mjs   (starts `vite preview` itself)
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { copyFileSync, mkdirSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const { chromium } = createRequire(join(root, "web/package.json"))("@playwright/test");
const server = spawn("npm", ["run", "preview", "--", "--host", "127.0.0.1", "--port", "4181", "--strictPort"], { cwd: join(root, "web"), stdio: "ignore" });
await new Promise((r) => setTimeout(r, 4000));
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
const expectVisible = (l, t = 30000) => l.waitFor({ state: "visible", timeout: t });
let ok = false;
try {
  await page.goto("http://127.0.0.1:4181/");
  await expectVisible(page.getByRole("navigation", { name: "Outline" }));
  await page.evaluate(() => localStorage.removeItem("prayog.scene.v1"));
  await page.reload();
  await expectVisible(page.getByRole("navigation", { name: "Outline" }));
  await page.getByRole("button", { name: "Add object" }).click();
  await page.getByRole("menuitem", { name: "Icon" }).click();
  await page.getByLabel("Search icons").fill("rocket");
  await expectVisible(page.getByRole("group", { name: "Icon results" }));
  const first = page.getByRole("group", { name: "Icon results" }).getByRole("button").first();
  await expectVisible(first);
  console.log("first live result:", await first.getAttribute("aria-label") ?? await first.textContent());
  await first.click();
  await page.waitForFunction(() => JSON.parse(localStorage.getItem("prayog.scene.v1") || "{}").objects?.some((o) => o.type === "icon"), null, { timeout: 30000 });
  const ic = await page.evaluate(() => JSON.parse(localStorage.getItem("prayog.scene.v1")).objects.find((o) => o.type === "icon"));
  console.log("icon added:", ic.source, ic.licence, ic.paths.length, "paths");
  await page.getByRole("button", { name: "Export", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Export" });
  await expectVisible(dialog);
  await dialog.getByLabel("Format").selectOption("mp4");
  await dialog.getByRole("radio", { name: "480p", exact: true }).click().catch(() => {});
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 240000 }), dialog.getByTestId("export-start").click()]);
  mkdirSync(join(root, "exports/v2c"), { recursive: true });
  const out = join(root, "exports/v2c/web-export.mp4");
  copyFileSync(await dl.path(), out);
  const size = statSync(out).size;
  console.log("download:", dl.suggestedFilename(), size, "bytes ->", out);
  ok = size > 10000 && errors.length === 0;
} catch (e) {
  console.error("FAILED:", e.message);
} finally {
  console.log("page errors:", errors);
  await browser.close();
  server.kill();
}
process.exit(ok ? 0 : 1);
