import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { ALL_FORMATS, BufferSource, Input } from "mediabunny";

test.setTimeout(75_000);

async function setup(page: Page, scene: string, query = "") {
  const logs: string[] = [];
  page.on("pageerror", (e) => logs.push(`pageerror: ${e}`));
  page.on("console", (m) => logs.push(`console.${m.type()}: ${m.text()}`));
  page.on("worker", (w) => {
    logs.push(`worker started ${w.url()}`);
    w.on("close", () => logs.push("worker closed"));
  });
  await page.goto("/" + query);
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  if (scene !== "derivative-of-sin") {
    await page.getByLabel("Scene", { exact: true }).selectOption(scene);
    await expect(page.locator(".scene-title")).toHaveText("Pythagoras' theorem");
  }
  return logs;
}

async function configure(page: Page, o: { format: string; res: string; fps?: string }) {
  await page.getByRole("button", { name: "Export", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Export" });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Format").selectOption(o.format);
  await dialog.getByRole("radio", { name: o.res, exact: true }).click();
  await dialog.getByRole("radio", { name: `${o.fps ?? "30"} fps` }).click();
  return dialog;
}

const cases = [
  { scene: "pythagoras", format: "mp4", res: "720p", dur: 24 },
  { scene: "pythagoras", format: "webm", res: "720p", dur: 24 },
  { scene: "derivative-of-sin", format: "mp4", res: "720p", dur: 12 },
];

for (const c of cases) {
  test(`export ${c.scene} ${c.format} ${c.res} 30fps finishes within 30 s`, async ({ page }) => {
    const logs = await setup(page, c.scene);
    const dialog = await configure(page, c);
    const t0 = Date.now();
    let dl;
    try {
      [dl] = await Promise.all([page.waitForEvent("download", { timeout: 30_000 }), dialog.getByTestId("export-start").click()]);
    } catch (e) {
      const prog = await dialog.getByRole("progressbar").textContent().catch(() => "(no progress bar)");
      console.log(`[repro] no download. progress: ${prog}\n${logs.join("\n")}`);
      throw e;
    }
    const seconds = (Date.now() - t0) / 1000;
    const bytes = readFileSync(await dl.path());
    console.log(`[export-timing] ${c.scene} ${c.format} ${c.res}30: ${seconds.toFixed(1)}s, ${bytes.length} bytes`);
    const input = new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS });
    const d = await input.computeDuration();
    expect(Math.abs(d - c.dur)).toBeLessThan(0.3);
  });
}

// Failure paths. The hooks are query-string switches read by the export dialog (see testOptions in ExportDialog.tsx).
async function startAndWait(page: Page, query: string, o: { format: string; res: string }) {
  const logs = await setup(page, "pythagoras", query);
  const dialog = await configure(page, o);
  await dialog.getByTestId("export-start").click();
  return { dialog, logs };
}

test("a frame that never finishes aborts with 'Export stalled at frame N' and offers Retry", async ({ page }) => {
  const { dialog } = await startAndWait(page, "?exportTest=hang:5&exportStallMs=1500", { format: "mp4", res: "720p" });
  const result = dialog.getByTestId("export-result");
  await expect(result).toContainText("Export stalled at frame", { timeout: 15_000 });
  await expect(result).toContainText("Details:");
  await expect(result).toHaveAttribute("data-phase", "error");
  await expect(dialog.getByTestId("export-retry")).toBeEnabled();
});

test("a frame error in the worker is shown in the dialog with Retry", async ({ page }) => {
  const { dialog } = await startAndWait(page, "?exportTest=throw:5", { format: "mp4", res: "720p" });
  const result = dialog.getByTestId("export-result");
  await expect(result).toContainText("Injected frame error", { timeout: 15_000 });
  await expect(dialog.getByTestId("export-retry")).toBeVisible();
});

test("an encoder error on every configuration ends in a readable error, not a hang", async ({ page }) => {
  const { dialog } = await startAndWait(page, "?exportTest=encoder-error:5", { format: "mp4", res: "720p" });
  await expect(dialog.getByTestId("export-result")).toContainText("Every video encoder configuration failed", { timeout: 20_000 });
  await expect(dialog.getByTestId("export-retry")).toBeVisible();
});

test("an encoder that stops consuming frames falls back to the next configuration and still finishes", async ({ page }) => {
  const logs = await setup(page, "pythagoras", "?exportTest=stall-encoder:20&exportEncoderStallMs=600");
  const dialog = await configure(page, { format: "mp4", res: "720p" });
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 30_000 }), dialog.getByTestId("export-start").click()]);
  const bytes = readFileSync(await dl.path());
  const input = new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS });
  expect(Math.abs((await input.computeDuration()) - 24)).toBeLessThan(0.3);
  await expect(dialog.getByTestId("export-result")).toContainText("software");
  expect(logs.filter((l) => l.startsWith("pageerror"))).toEqual([]);
});

test("Retry after an error runs the export again", async ({ page }) => {
  const { dialog } = await startAndWait(page, "?exportTest=throw:5", { format: "mp4", res: "720p" });
  await expect(dialog.getByTestId("export-retry")).toBeVisible({ timeout: 15_000 });
  await dialog.getByTestId("export-retry").click();
  await expect(dialog.getByTestId("export-result")).toContainText("Injected frame error", { timeout: 15_000 });
});

test("export time: Pythagoras 24 s at 1080p30 is faster than real time", async ({ page }, info) => {
  const logs = await setup(page, "pythagoras");
  void logs;
  const dialog = await configure(page, { format: "mp4", res: "1080p" });
  const t0 = Date.now();
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 60_000 }), dialog.getByTestId("export-start").click()]);
  const seconds = (Date.now() - t0) / 1000;
  const bytes = readFileSync(await dl.path());
  const line = `Pythagoras 1080p30 24s -> ${seconds.toFixed(1)}s wall time, ${(bytes.length / 1e6).toFixed(2)} MB`;
  console.log(`[export-timing] ${line}`);
  info.annotations.push({ type: "export-timing", description: line });
  expect(seconds).toBeLessThan(24);
});
