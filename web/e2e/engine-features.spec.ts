import { expect, test } from "@playwright/test";

test("engine-features sample renders at 3 times with no console errors and changing pixels", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e}`));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(`console.error: ${m.text()}`);
  });
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.getByLabel("Scene", { exact: true }).selectOption("engine-features");
  await expect(page.locator(".scene-title")).toHaveText("Engine features");

  const shots: string[] = [];
  for (const t of ["1.5", "5.5", "9.5"]) {
    await page.getByLabel("Seek").fill(t);
    await page.waitForTimeout(400);
    shots.push(await page.evaluate(() => {
      const c = document.querySelector("canvas") as HTMLCanvasElement;
      const { data } = c.getContext("2d")!.getImageData(0, 0, c.width, c.height);
      let h = 2166136261, lit = 0;
      for (let i = 0; i < data.length; i += 4) {
        h = Math.imul(h ^ (data[i] | (data[i + 1] << 8) | (data[i + 2] << 16)), 16777619);
        if (data[i] + data[i + 1] + data[i + 2] > 120) lit++;
      }
      return `${h}:${lit}`;
    }));
  }
  expect(new Set(shots).size).toBe(3);
  // content actually drawn at the end
  expect(Number(shots[2].split(":")[1])).toBeGreaterThan(500);
  expect(errors).toEqual([]);
});
