import { expect, test, type Page } from "@playwright/test";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

const canvasPixels = (page: Page) => page.evaluate(() => (document.querySelector("canvas") as HTMLCanvasElement).toDataURL());
// Set PRAYOG_E2E_DISABLE_EDIT=1 to prove the pixel test can fail (the preset is not chosen).
const EDIT_DISABLED = process.env.PRAYOG_E2E_DISABLE_EDIT === "1";
const SHOT = process.env.PRAYOG_STYLE_SHOT;

test("choosing the Extruded preset on a polygon changes the canvas and undo restores it", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.getByLabel("Scene", { exact: true }).selectOption({ label: "pythagoras" });
  await expect(page.locator('[data-object="sq_a"]')).toBeVisible();
  await page.getByLabel("Seek").fill("12");
  await page.locator('[data-object="sq_a"] .outline-row').click();
  const preset = page.locator('[data-field="preset"] select');
  await expect(preset).toBeVisible();
  await page.waitForTimeout(400);
  const before = await canvasPixels(page);
  if (!EDIT_DISABLED) await preset.selectOption("extruded");
  await page.waitForTimeout(400);
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).not.toBe(before);
  const styled = await canvasPixels(page);
  if (SHOT) {
    mkdirSync(dirname(SHOT), { recursive: true });
    await page.getByRole("switch", { name: "Advanced" }).click();
    await page.getByRole("button", { name: "Style", exact: true }).evaluate((el) => el.scrollIntoView({ block: "start" }));
    await page.screenshot({ path: SHOT, clip: { x: 1040, y: 0, width: 400, height: 640 } });
    await page.getByRole("switch", { name: "Advanced" }).click();
  }
  await page.getByRole("button", { name: "Undo" }).click();
  await page.waitForTimeout(400);
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).toBe(before);
  await page.getByRole("button", { name: "Redo" }).click();
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).toBe(styled);
  expect(errors).toEqual([]);
});
