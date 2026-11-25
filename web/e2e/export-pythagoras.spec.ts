import { expect, test, type Page } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { ALL_FORMATS, BufferSource, Input } from "mediabunny";

test.setTimeout(150_000);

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
  { scene: "pythagoras", format: "webm", res: "720p", dur: 24 },
  { scene: "derivative-of-sin", format: "webm", res: "720p", dur: 12 },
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

test("an encoder error ends in a readable error, not a hang", async ({ page }) => {
  const { dialog } = await startAndWait(page, "?exportTest=encoder-error:5", { format: "mp4", res: "720p" });
  await expect(dialog.getByTestId("export-result")).toContainText("Video encoder error", { timeout: 20_000 });
  await expect(dialog.getByTestId("export-retry")).toBeVisible();
});

test("Retry after an error runs the export again", async ({ page }) => {
  const { dialog } = await startAndWait(page, "?exportTest=throw:5", { format: "mp4", res: "720p" });
  await expect(dialog.getByTestId("export-retry")).toBeVisible({ timeout: 15_000 });
  await dialog.getByTestId("export-retry").click();
  await expect(dialog.getByTestId("export-result")).toContainText("Injected frame error", { timeout: 15_000 });
});

test("export time: Pythagoras 24 s at 1080p30 WebM is faster than real time", async ({ page }, info) => {
  await setup(page, "pythagoras");
  const dialog = await configure(page, { format: "webm", res: "1080p" });
  const t0 = Date.now();
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 60_000 }), dialog.getByTestId("export-start").click()]);
  const seconds = (Date.now() - t0) / 1000;
  const bytes = readFileSync(await dl.path());
  const line = `Pythagoras 1080p30 24s WebM -> ${seconds.toFixed(1)}s wall time, ${(bytes.length / 1e6).toFixed(2)} MB`;
  console.log(`[export-timing] ${line}`);
  info.annotations.push({ type: "export-timing", description: line });
  expect(seconds).toBeLessThan(24);
});

/** One MP4 export through the dialog; returns the file and the wall time. */
async function mp4Run(page: Page) {
  const dialog = await configure(page, { format: "mp4", res: "720p" });
  const t0 = Date.now();
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 140_000 }), dialog.getByTestId("export-start").click()]);
  const seconds = (Date.now() - t0) / 1000;
  return { dl, seconds, path: await dl.path(), dialog };
}

test("MP4 Pythagoras 720p30: WebM then ffmpeg.wasm, H.264, 24 s, not blank; first and cached run timed", async ({ page }, info) => {
  test.setTimeout(400_000);
  const logs = await setup(page, "pythagoras");
  const first = await mp4Run(page);
  const bytes = readFileSync(first.path);
  expect(first.dl.suggestedFilename()).toBe("pythagoras-theorem.mp4");
  expect(bytes.subarray(4, 8).toString("latin1")).toBe("ftyp");
  const input = new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS });
  expect(Math.abs((await input.computeDuration()) - 24)).toBeLessThan(0.3);
  const track = await input.getPrimaryVideoTrack();
  expect(track?.codec).toBe("avc");
  expect([track?.displayWidth, track?.displayHeight]).toEqual([1280, 720]);
  try {
    const probe = execFileSync("ffprobe", ["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name,pix_fmt", "-of", "csv=p=0", first.path], { encoding: "utf8" });
    expect(probe.trim()).toBe("h264,yuv420p");
    // decode the frame at 20 s and count pixels that differ from the background
    const raw = execFileSync("ffmpeg", ["-v", "error", "-ss", "20", "-i", first.path, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"], { maxBuffer: 1 << 26 });
    let diff = 0;
    for (const v of raw) if (Math.abs(v - raw[0]) > 20) diff++;
    expect(diff).toBeGreaterThan(5000);
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e; // no ffprobe/ffmpeg installed: mediabunny checked codec and size
  }

  // Cached run: reload the page; the converter now comes from the Cache API.
  await page.reload();
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.getByLabel("Scene", { exact: true }).selectOption("pythagoras");
  await expect(page.locator(".scene-title")).toHaveText("Pythagoras' theorem");
  const second = await mp4Run(page);
  const line = `Pythagoras MP4 720p30 24s: first run (incl. converter download) ${first.seconds.toFixed(1)}s, cached run ${second.seconds.toFixed(1)}s`;
  console.log(`[export-timing] ${line}`);
  info.annotations.push({ type: "export-timing", description: line });
  expect(logs.filter((l) => l.startsWith("pageerror"))).toEqual([]);
});

test("MP4 shows the converter download stage, then the conversion stage", async ({ page }) => {
  test.setTimeout(400_000);
  await setup(page, "derivative-of-sin");
  // Slow the local download a little so the stage is observable.
  await page.route("**/ffmpeg/ffmpeg-core.wasm", async (route) => {
    await new Promise((r) => setTimeout(r, 1500));
    await route.continue();
  });
  const dialog = await configure(page, { format: "mp4", res: "720p", fps: "24" });
  await dialog.getByTestId("export-start").click();
  const bar = dialog.getByRole("progressbar", { name: "Export progress" });
  await expect(dialog.getByText("Downloading converter (~30 MB, one time)…")).toBeVisible({ timeout: 60_000 });
  await expect(dialog.getByText(/Converting to MP4/)).toBeVisible({ timeout: 120_000 });
  await expect(bar).toBeVisible();
  await expect(dialog.getByTestId("export-result")).toHaveAttribute("data-phase", "done", { timeout: 200_000 });
});
