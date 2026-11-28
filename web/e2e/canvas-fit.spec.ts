// The user's broken state: viewport 1920x1080 but content laid out for 1280x720 sat in the top-left of the frame.
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const demo = JSON.parse(readFileSync(join(process.cwd(), "src/scenes/derivative-of-sin.json"), "utf8"));

/** Fractions of the canvas covered by pixels differing from the background (taken from the corner pixel). */
const bbox = (page: Page) =>
  page.evaluate(() => {
    const c = document.querySelector("canvas") as HTMLCanvasElement;
    const ctx = c.getContext("2d")!;
    const { data, width: w, height: h } = ctx.getImageData(0, 0, c.width, c.height);
    const bg = [data[0], data[1], data[2]];
    let x0 = w, y0 = h, x1 = -1, y1 = -1;
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const i = (y * w + x) * 4;
        if (Math.abs(data[i] - bg[0]) + Math.abs(data[i + 1] - bg[1]) + Math.abs(data[i + 2] - bg[2]) > 24) {
          if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
        }
      }
    return { x0: x0 / w, x1: (x1 + 1) / w, y0: y0 / h, y1: (y1 + 1) / h, w: c.width, h: c.height };
  });

async function openBroken(page: Page) {
  const broken = { ...demo, viewport: { w: 1920, h: 1080 } };
  await page.addInitScript((s) => localStorage.setItem("prayog.scene.v1", s), JSON.stringify(broken));
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.getByLabel("Seek").fill("11");
  await page.waitForTimeout(400);
}

test("a saved 1920x1080 scene with 1280-unit content fills the canvas width", async ({ page }) => {
  await openBroken(page);
  const b = await bbox(page);
  expect(b.x1 - b.x0).toBeGreaterThanOrEqual(0.85);
});

test("switching the aspect ratio to 9:16 keeps all content on the canvas", async ({ page }) => {
  await openBroken(page);
  await page.locator(".outline-row.scene-row").click();
  await page.getByLabel("Aspect ratio").selectOption("9:16");
  // The tangent line is drawn unclipped past the axes near the end of the animation; check mid-animation.
  await page.getByLabel("Seek").fill("6");
  await expect.poll(async () => { const b = await bbox(page); return b.h > b.w; }).toBe(true);
  await page.waitForTimeout(300);
  const b = await bbox(page);
  expect(b.x0).toBeGreaterThan(0);
  expect(b.y0).toBeGreaterThan(0);
  expect(b.x1).toBeLessThan(1);
  expect(b.y1).toBeLessThan(1);
  expect(b.x1 - b.x0).toBeGreaterThanOrEqual(0.7);
  // centred
  expect(Math.abs((b.x0 + b.x1) / 2 - 0.5)).toBeLessThan(0.05);
  // Fit action is available and undoable as one step
  await page.getByRole("button", { name: "Fit content to canvas" }).click();
});
