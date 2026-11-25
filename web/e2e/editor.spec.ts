import { expect, test, type Page } from "@playwright/test";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

const IMG = join(process.cwd(), "..", "docs", "img");
// Set LEMMA_E2E_DISABLE_EDIT=1 to prove the pixel test can fail (the edit is skipped).
const EDIT_DISABLED = process.env.LEMMA_E2E_DISABLE_EDIT === "1";

const canvasPixels = (page: Page) => page.evaluate(() => (document.querySelector("canvas") as HTMLCanvasElement).toDataURL());
const seek = async (page: Page, t: number) => {
  await page.getByLabel("Seek").fill(String(t));
};
async function open(page: Page) {
  const errors: string[] = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  return errors;
}
const selectSin = (page: Page) => page.locator('[data-object="sin"] .outline-row').click();

test("app loads with no console errors and draws the scene", async ({ page }) => {
  const errors = await open(page);
  await seek(page, 6);
  await expect.poll(async () => (await canvasPixels(page)).length).toBeGreaterThan(5000);
  await expect(page.locator('[data-object="sin"]')).toBeVisible();
  expect(errors).toEqual([]);
});

test("changing the sine graph colour in the Inspector changes canvas pixels", async ({ page }) => {
  const errors = await open(page);
  await seek(page, 6);
  await selectSin(page);
  await expect(page.locator('[data-field="color"]')).toBeVisible();
  await page.waitForTimeout(200);
  const before = await canvasPixels(page);
  if (!EDIT_DISABLED) {
    const hex = page.getByLabel("Colour", { exact: true });
    await hex.fill("#ff2020");
    await hex.press("Enter");
  }
  await page.waitForTimeout(300);
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).not.toBe(before);
  expect(errors).toEqual([]);
});

test("changing the sine graph formula in the Inspector changes canvas pixels", async ({ page }) => {
  await open(page);
  await seek(page, 6);
  await selectSin(page);
  await page.waitForTimeout(200);
  const before = await canvasPixels(page);
  if (!EDIT_DISABLED) await page.getByLabel("Formula").fill("sin(2*x)");
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).not.toBe(before);
});

test("a bad formula shows an inline error and keeps the editor alive", async ({ page }) => {
  await open(page);
  await selectSin(page);
  await page.getByLabel("Formula").fill("sin(x");
  await expect(page.locator('[data-field="expr"] .ui-error')).toBeVisible();
  await page.getByLabel("Formula").fill("cos(x)");
  await expect(page.locator('[data-field="expr"] .ui-error')).toHaveCount(0);
});

test("clicking the canvas selects the object under the cursor", async ({ page }) => {
  await open(page);
  await seek(page, 6);
  await page.waitForTimeout(200);
  // Click the title text (scene 640,56 -> centre top of the letterboxed canvas).
  const box = (await page.getByTestId("canvas").boundingBox())!;
  const s = Math.min(box.width / 1280, box.height / 720);
  await page.mouse.click(box.x + box.width / 2, box.y + (box.height - 720 * s) / 2 + 48 * s);
  await expect(page.locator('[data-object="title"]')).toHaveClass(/selected/);
});

test("the outline and timeline show friendly names, never raw ids", async ({ page }) => {
  await open(page);
  const outline = (await page.locator(".outline-list").innerText()).toLowerCase();
  const lanes = (await page.locator(".tl-lanes").innerText()).toLowerCase();
  for (const id of ["dsin", "lab1", "lab2", "pt2", "ax1", "ax2"]) {
    expect(outline, `outline mentions ${id}`).not.toMatch(new RegExp(`(^|\\s)${id}(\\s|$)`));
    expect(lanes, `timeline mentions ${id}`).not.toMatch(new RegExp(`(^|\\s)${id}(\\s|$)`));
  }
  await expect(page.locator('[data-object="dsin"] .outline-name')).toHaveText("Slope curve (cos)");
  // The raw id only appears in Advanced.
  await page.locator('[data-object="dsin"] .outline-row').click();
  await expect(page.locator('[data-field="id"]')).toHaveCount(0);
  await page.getByRole("switch", { name: "Advanced" }).click();
  await expect(page.locator('[data-field="id"]')).toHaveCount(1);
});

test("choosing the vertical 9:16 preset makes the canvas taller than wide", async ({ page }) => {
  await open(page);
  await seek(page, 6);
  const size = async () => (await page.getByTestId("canvas").boundingBox())!;
  const wide = await size();
  expect(wide.width).toBeGreaterThan(wide.height);
  await page.locator('[data-object="title"] .outline-row').click();
  await page.locator(".outline-row.scene-row").click();
  await page.getByLabel("Canvas size").selectOption({ label: "Vertical 9:16 (720 x 1280)" });
  await expect.poll(async () => { const b = await size(); return b.height > b.width; }).toBe(true);
  const b = await size();
  expect(b.width / b.height).toBeCloseTo(9 / 16, 1);
  // the drawn pixels are portrait too
  const dims = await page.evaluate(() => { const c = document.querySelector("canvas")!; return [c.width, c.height]; });
  expect(dims[1]).toBeGreaterThan(dims[0]);
});

test("dragging a timeline bar changes the action start in the Advanced JSON", async ({ page }) => {
  await open(page);
  await page.getByRole("switch", { name: "Advanced" }).click();
  await page.getByRole("tab", { name: "JSON" }).click();
  const json = page.getByLabel("Scene JSON");
  const startOf = async () => {
    const sc = JSON.parse(await json.inputValue());
    return sc.timeline[3].start as number; // create "sin"
  };
  const before = await startOf();
  const bar = page.locator('[data-action-index="3"]');
  const b = (await bar.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 + 80, b.y + b.height / 2, { steps: 8 });
  await page.mouse.up();
  const after = await startOf();
  expect(after).toBeGreaterThan(before + 0.2);
  // Resizing from the edge changes the duration, not the start.
  const durBefore = JSON.parse(await json.inputValue()).timeline[3].duration;
  const b2 = (await bar.boundingBox())!;
  await page.mouse.move(b2.x + b2.width - 3, b2.y + b2.height / 2);
  await page.mouse.down();
  await page.mouse.move(b2.x + b2.width + 40, b2.y + b2.height / 2, { steps: 6 });
  await page.mouse.up();
  const sc = JSON.parse(await json.inputValue());
  expect(sc.timeline[3].duration).toBeGreaterThan(durBefore);
  expect(sc.timeline[3].start).toBe(after);
});

test("invalid JSON never breaks the editor", async ({ page }) => {
  await open(page);
  await page.getByRole("switch", { name: "Advanced" }).click();
  await page.getByRole("tab", { name: "JSON" }).click();
  await page.getByLabel("Scene JSON").fill("{ not json");
  await expect(page.getByRole("alert").filter({ hasText: "Not valid JSON" })).toBeVisible();
  await expect(page.locator('[data-object="sin"]')).toBeVisible();
});

test("undo and redo with the keyboard", async ({ page }) => {
  await open(page);
  await selectSin(page);
  await page.getByLabel("Colour", { exact: true }).fill("#112233");
  await page.getByLabel("Colour", { exact: true }).press("Enter");
  await page.locator("body").click({ position: { x: 5, y: 5 } });
  await expect(page.getByRole("button", { name: "Undo" })).toBeEnabled();
  await page.keyboard.press("Control+z");
  await expect(page.getByRole("button", { name: "Redo" })).toBeEnabled();
  await page.keyboard.press("Control+Shift+z");
  await expect(page.getByRole("button", { name: "Redo" })).toBeDisabled();
});

test("editor screenshot", async ({ page }) => {
  await open(page);
  await seek(page, 6);
  await selectSin(page);
  await page.waitForTimeout(400);
  mkdirSync(IMG, { recursive: true });
  await page.screenshot({ path: join(IMG, "editor.png") });
});

test("gallery page renders every component", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto("/?gallery");
  await expect(page.getByRole("heading", { name: "Lemma UI kit" })).toBeVisible();
  for (const name of ["Scrub me", "Colour", "Choose", "Mode", "Add object"]) {
    await expect(page.getByText(name, { exact: false }).first()).toBeVisible();
  }
  mkdirSync(IMG, { recursive: true });
  await page.screenshot({ path: join(IMG, "ui-gallery.png"), fullPage: true });
  expect(errors).toEqual([]);
});

test("Pythagoras sample opens from the menu and animates on the canvas", async ({ page }) => {
  const errors = await open(page);
  await page.getByLabel("Scene", { exact: true }).selectOption({ label: "pythagoras" });
  await expect(page.locator(".scene-title")).toHaveText("Pythagoras' theorem");
  await expect(page.locator('[data-object="sq_c"]')).toBeVisible();
  await seek(page, 2);
  await page.waitForTimeout(300);
  const early = await canvasPixels(page);
  const max = await page.getByLabel("Seek").getAttribute("max");
  await seek(page, Number(max));
  await page.waitForTimeout(300);
  const end = await canvasPixels(page);
  expect(end).not.toBe(early);
  expect(end.length).toBeGreaterThan(5000);
  expect(errors).toEqual([]);
});
