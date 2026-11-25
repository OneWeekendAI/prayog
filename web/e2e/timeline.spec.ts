import { expect, test, type Page } from "@playwright/test";

interface Box { x: number; y: number; width: number; height: number }
const right = (b: Box) => b.x + b.width;
const LABEL_W = 168;

async function openFourier(page: Page) {
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.getByLabel("Scene", { exact: true }).selectOption({ label: "fourier" });
  await expect(page.locator(".scene-title")).toHaveText("Fourier transform");
}
// The whole timeline region (ruler + lanes); the same box before and after the fix.
const viewport = async (page: Page) => (await page.getByRole("region", { name: "Timeline" }).boundingBox())!;
const scroller = (page: Page) => page.getByTestId("timeline-viewport");
const sceneJson = async (page: Page) => {
  const sw = page.getByRole("switch", { name: "Advanced" });
  if ((await sw.getAttribute("aria-checked")) !== "true") await sw.click();
  await page.getByRole("tab", { name: "JSON" }).click();
  return page.getByLabel("Scene JSON");
};
const lastBarIndex = (sc: { timeline: { start: number; duration: number }[] }) => {
  let best = 0;
  sc.timeline.forEach((a, i) => {
    if (a.start + a.duration > sc.timeline[best].start + sc.timeline[best].duration) best = i;
  });
  return best;
};
async function expectNoLabelOverlap(page: Page) {
  const boxes = (await page.locator(".tl-tick").evaluateAll((els) => els.map((e) => { const r = e.getBoundingClientRect(); return { x: r.x, width: r.width }; }))).sort((a, b) => a.x - b.x);
  expect(boxes.length).toBeGreaterThan(1);
  for (let i = 1; i < boxes.length; i++) expect(boxes[i].x, `label ${i} overlaps previous`).toBeGreaterThanOrEqual(boxes[i - 1].x + boxes[i - 1].width);
}

test("at Fit the last ruler label and the last bar are fully inside the timeline viewport", async ({ page }) => {
  await openFourier(page);
  const vp = await viewport(page);
  const boxes = await page.locator(".tl-tick").evaluateAll((els) => els.map((e) => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; }));
  expect(boxes.length).toBeGreaterThan(3);
  const last = boxes.reduce((a, b) => (right(b) > right(a) ? b : a));
  expect(right(last)).toBeLessThanOrEqual(right(vp));
  const bars = await page.locator("[data-action-index]").evaluateAll((els) => els.map((e) => { const r = e.getBoundingClientRect(); return { x: r.x, width: r.width }; }));
  expect(Math.max(...bars.map((b) => b.x + b.width))).toBeLessThanOrEqual(right(vp));
  // Fit needs no horizontal scrolling.
  expect(await scroller(page).evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(1);
});

test("zoomed in, the last bar is reachable by scrolling and draggable", async ({ page }) => {
  await openFourier(page);
  const json = await sceneJson(page);
  const sc = JSON.parse(await json.inputValue());
  const idx = lastBarIndex(sc);
  const zoomIn = page.getByRole("button", { name: "Zoom in" });
  await zoomIn.click();
  await zoomIn.click();
  await scroller(page).evaluate((e) => { e.scrollLeft = e.scrollWidth; });
  const bar = page.locator(`[data-action-index="${idx}"]`);
  await bar.scrollIntoViewIfNeeded();
  const vp = await viewport(page);
  const b = (await bar.boundingBox())!;
  expect(right(b)).toBeLessThanOrEqual(right(vp));
  expect(b.x).toBeGreaterThan(vp.x + LABEL_W);
  expect(b.y).toBeGreaterThan(vp.y + 30); // below the sticky ruler
  expect(b.y + b.height).toBeLessThanOrEqual(vp.y + vp.height);
  const before = sc.timeline[idx].start;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 - 60, b.y + b.height / 2, { steps: 8 });
  await page.mouse.up();
  await expect.poll(async () => JSON.parse(await json.inputValue()).timeline[idx].start).toBeLessThan(before - 0.5);
});

test("ruler labels never overlap at Fit, 4x zoom, max zoom in and max zoom out (10 min scene)", async ({ page }) => {
  await openFourier(page);
  await expectNoLabelOverlap(page);
  const zoomIn = page.getByRole("button", { name: "Zoom in" });
  await zoomIn.click();
  await zoomIn.click();
  await expectNoLabelOverlap(page);
  for (let i = 0; i < 10; i++) if (await zoomIn.isEnabled()) await zoomIn.click();
  await expectNoLabelOverlap(page);
  // 10 minute scene, fully zoomed out (Fit is the maximum zoom-out).
  const json = await sceneJson(page);
  const sc = JSON.parse(await json.inputValue());
  const k = 600 / sc.duration;
  sc.duration = 600;
  for (const a of sc.timeline) {
    a.start = +(a.start * k).toFixed(2);
    a.duration = +(a.duration * k).toFixed(2);
  }
  await json.fill(JSON.stringify(sc));
  await page.getByRole("button", { name: "Fit" }).click();
  await expect(page.locator(".tl-tick").last()).toHaveText(/^\d+0s$/);
  await expectNoLabelOverlap(page);
  const vp = await viewport(page);
  expect(right((await page.locator(".tl-tick").last().boundingBox())!)).toBeLessThanOrEqual(right(vp));
});

test("ctrl+wheel zooms around the cursor", async ({ page }) => {
  await openFourier(page);
  const vp = await viewport(page);
  const before = await scroller(page).evaluate((e) => e.scrollWidth);
  await page.mouse.move(vp.x + 600, vp.y + 100);
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, -400);
  await page.keyboard.up("Control");
  await expect.poll(() => scroller(page).evaluate((e) => e.scrollWidth)).toBeGreaterThan(before * 1.5);
});

test("the playhead stays in view during playback", async ({ page }) => {
  await openFourier(page);
  const zoomIn = page.getByRole("button", { name: "Zoom in" });
  await zoomIn.click();
  await zoomIn.click();
  await page.getByLabel("Seek").fill("18");
  await page.getByRole("button", { name: "Play" }).click();
  for (let i = 0; i < 6; i++) {
    await page.waitForTimeout(1000);
    const vp = await viewport(page);
    const h = (await page.getByTestId("playhead").boundingBox())!;
    expect(h.x).toBeGreaterThanOrEqual(vp.x + LABEL_W - 1);
    expect(h.x).toBeLessThanOrEqual(right(vp));
  }
  expect(Number(await page.getByLabel("Seek").inputValue())).toBeGreaterThan(22);
  expect(await scroller(page).evaluate((e) => e.scrollLeft)).toBeGreaterThan(0);
});
