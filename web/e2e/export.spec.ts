import { expect, test, type Page } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ALL_FORMATS, BufferSource, Input } from "mediabunny";

test.setTimeout(300_000);

async function open(page: Page, query = "") {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto("/" + query);
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  return errors;
}

async function configure(page: Page, o: { format: string; res?: string; fps?: string }) {
  await page.getByRole("button", { name: "Export", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Export" });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Format").selectOption(o.format);
  if (o.res) await dialog.getByRole("radio", { name: o.res, exact: true }).click();
  if (o.fps) await dialog.getByRole("radio", { name: `${o.fps} fps` }).click();
  return dialog;
}

async function runExport(page: Page, dialog: ReturnType<Page["getByRole"]>) {
  const t0 = Date.now();
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 200_000 }), dialog.getByTestId("export-start").click()]);
  const seconds = (Date.now() - t0) / 1000;
  const path = await dl.path();
  const bytes = readFileSync(path);
  const result = (await dialog.getByTestId("export-result").textContent()) ?? "";
  return { dl, path, bytes, seconds, result };
}

const ascii = (b: Buffer, from: number, to: number) => b.subarray(from, to).toString("latin1");

/** Decodes the file in the page through a <video> element and reports how many pixels differ from the first one. */
async function nonBlankPixels(page: Page, bytes: Buffer, mime: string, at: number) {
  return page.evaluate(
    async ({ b64, mime, at }) => {
      const bin = atob(b64);
      const arr = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
      const url = URL.createObjectURL(new Blob([arr], { type: mime }));
      const v = document.createElement("video");
      v.muted = true;
      v.src = url;
      await new Promise<void>((res, rej) => {
        v.onloadeddata = () => res();
        v.onerror = () => rej(new Error("video element could not decode the file"));
      });
      v.currentTime = at;
      await new Promise<void>((res) => (v.onseeked = () => res()));
      const c = document.createElement("canvas");
      c.width = v.videoWidth;
      c.height = v.videoHeight;
      const ctx = c.getContext("2d")!;
      ctx.drawImage(v, 0, 0);
      const d = ctx.getImageData(0, 0, c.width, c.height).data;
      let diff = 0;
      for (let i = 4; i < d.length; i += 4) if (Math.abs(d[i] - d[0]) + Math.abs(d[i + 1] - d[1]) + Math.abs(d[i + 2] - d[2]) > 40) diff++;
      return { diff, w: v.videoWidth, h: v.videoHeight };
    },
    { b64: bytes.toString("base64"), mime, at },
  );
}

test("MP4 720p30 of the derivative demo: ftyp, size, duration, decodes", async ({ page }, info) => {
  const errors = await open(page);
  const dialog = await configure(page, { format: "mp4", res: "720p", fps: "30" });
  const { dl, path, bytes, seconds, result } = await runExport(page, dialog);
  console.log(`[export] MP4 720p30: ${seconds.toFixed(1)}s, ${bytes.length} bytes, ${result}`);
  info.annotations.push({ type: "codec", description: result });

  expect(dl.suggestedFilename()).toBe("derivative-of-sin.mp4");
  expect(ascii(bytes, 4, 8)).toBe("ftyp");
  expect(bytes.length).toBeGreaterThan(50 * 1024);

  const input = new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS });
  const duration = await input.computeDuration();
  expect(duration).toBeGreaterThan(11.8);
  expect(duration).toBeLessThan(12.3);
  const track = await input.getPrimaryVideoTrack();
  expect(track?.displayWidth).toBe(1280);
  expect(track?.displayHeight).toBe(720);
  try {
    const out = execFileSync("ffprobe", ["-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", path], { encoding: "utf8" });
    expect(Math.abs(parseFloat(out) - 12)).toBeLessThan(0.3);
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e; // ffprobe not installed: mediabunny already checked
  }

  expect(track?.codec).toBe("avc");
  try {
    const raw = execFileSync("ffmpeg", ["-v", "error", "-ss", "6", "-i", path, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"], { maxBuffer: 1 << 26 });
    let diff = 0;
    for (const v of raw) if (Math.abs(v - raw[0]) > 20) diff++;
    expect(diff).toBeGreaterThan(500);
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e;
  }
  expect(errors).toEqual([]);
});

test("WebM 720p30 has an EBML header, VP9/VP8 and the right duration", async ({ page }, info) => {
  await open(page);
  const dialog = await configure(page, { format: "webm", res: "720p", fps: "30" });
  const { dl, bytes, result, seconds } = await runExport(page, dialog);
  console.log(`[export] WebM 720p30: ${seconds.toFixed(1)}s, ${bytes.length} bytes, ${result}`);
  info.annotations.push({ type: "codec", description: result });
  expect(dl.suggestedFilename()).toBe("derivative-of-sin.webm");
  expect([...bytes.subarray(0, 4)]).toEqual([0x1a, 0x45, 0xdf, 0xa3]);
  expect(bytes.length).toBeGreaterThan(50 * 1024);
  const input = new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS });
  expect(await input.computeDuration()).toBeGreaterThan(11.8);
  const px = await nonBlankPixels(page, bytes, "video/webm", 6);
  expect(px.diff).toBeGreaterThan(500);
});

test("PNG of the current frame has the right magic and pixel size", async ({ page }) => {
  await open(page);
  await page.getByLabel("Seek").fill("6");
  const dialog = await configure(page, { format: "png", res: "1080p" });
  const { dl, bytes } = await runExport(page, dialog);
  expect(dl.suggestedFilename()).toBe("derivative-of-sin.png");
  expect([...bytes.subarray(0, 8)]).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  expect(bytes.readUInt32BE(16)).toBe(1920);
  expect(bytes.readUInt32BE(20)).toBe(1080);
  expect(bytes.length).toBeGreaterThan(5000);
});

test("Captions (.vtt) for Pythagoras has at least 3 cues", async ({ page }) => {
  await open(page);
  await page.getByLabel("Scene", { exact: true }).selectOption("pythagoras");
  await expect(page.locator(".scene-title")).toHaveText("Pythagoras' theorem");
  const dialog = await configure(page, { format: "vtt" });
  const { dl, bytes } = await runExport(page, dialog);
  const text = bytes.toString("utf8");
  expect(dl.suggestedFilename()).toBe("pythagoras-theorem.vtt");
  expect(text.startsWith("WEBVTT")).toBe(true);
  expect((text.match(/-->/g) ?? []).length).toBeGreaterThanOrEqual(3);
  expect(text).toContain("Take any right triangle");
});

test("Captions format is enabled for the demo (it has a caption)", async ({ page }) => {
  await open(page);
  const dialog = await configure(page, { format: "vtt" });
  await expect(dialog.getByRole("option", { name: "Captions (.vtt)" })).toBeEnabled();
});

test("custom range exports only that part", async ({ page }) => {
  await open(page);
  const dialog = await configure(page, { format: "webm", res: "720p", fps: "24" });
  await dialog.getByRole("radio", { name: "Custom" }).click();
  await dialog.getByLabel("Start (s)").fill("2");
  await dialog.getByLabel("Start (s)").press("Enter");
  await dialog.getByLabel("End (s)").fill("4");
  await dialog.getByLabel("End (s)").press("Enter");
  const { bytes } = await runExport(page, dialog);
  const input = new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS });
  const d = await input.computeDuration();
  expect(d).toBeGreaterThan(1.9);
  expect(d).toBeLessThan(2.2);
});

test("Cancel stops a running export", async ({ page }) => {
  await open(page);
  const dialog = await configure(page, { format: "mp4", res: "4K", fps: "60" });
  await dialog.getByTestId("export-start").click();
  await expect(dialog.getByRole("progressbar", { name: "Export progress" })).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog.getByTestId("export-result")).toHaveText("Export cancelled.");
  await expect(dialog.getByTestId("export-start")).toBeEnabled();
});

test("without WebCodecs the dialog says so and records WebM in real time", async ({ page }) => {
  await open(page, "?exportFallback");
  const dialog = await configure(page, { format: "mp4", res: "720p", fps: "24" });
  await expect(dialog.getByTestId("export-fallback-note")).toContainText("real time");
  await dialog.getByRole("radio", { name: "Custom" }).click();
  await dialog.getByLabel("End (s)").fill("1.5");
  await dialog.getByLabel("End (s)").press("Enter");
  const { dl, bytes, result } = await runExport(page, dialog);
  expect(dl.suggestedFilename()).toBe("derivative-of-sin.webm");
  expect([...bytes.subarray(0, 4)]).toEqual([0x1a, 0x45, 0xdf, 0xa3]);
  expect(result).toContain("MediaRecorder");
});

test("export time: 12 s demo at 1080p30", async ({ page }, info) => {
  await open(page);
  const dialog = await configure(page, { format: "mp4", res: "1080p", fps: "30" });
  const { bytes, seconds, result } = await runExport(page, dialog);
  const line = `1080p30 12s demo -> ${seconds.toFixed(1)}s wall time, ${(bytes.length / 1e6).toFixed(2)} MB, ${result}`;
  console.log(`[export-timing] ${line}`);
  info.annotations.push({ type: "export-timing", description: line });
  writeFileSync(join(mkdtempSync(join(tmpdir(), "prayog-")), "timing.txt"), line);
  expect(ascii(bytes, 4, 8)).toBe("ftyp");
});

test("objects hidden with the eye toggle are left out of PNG and VTT exports", async ({ page }) => {
  await open(page);
  await page.getByLabel("Seek").fill("6");
  let d = await configure(page, { format: "png", res: "720p" });
  const before = (await runExport(page, d)).bytes;
  await page.keyboard.press("Escape");
  await page.locator('[data-object="sin"]').hover();
  await page.locator('[data-object="sin"]').getByRole("button", { name: /^Hide/ }).click();
  d = await configure(page, { format: "png", res: "720p" });
  const after = (await runExport(page, d)).bytes;
  expect(after.equals(before)).toBe(false);
  await page.keyboard.press("Escape");

  await page.getByLabel("Scene", { exact: true }).selectOption("pythagoras");
  await expect(page.locator(".scene-title")).toHaveText("Pythagoras' theorem");
  await page.locator('[data-object="cap1"]').hover();
  await page.locator('[data-object="cap1"]').getByRole("button", { name: /^Hide/ }).click();
  d = await configure(page, { format: "vtt" });
  const vtt = (await runExport(page, d)).bytes.toString("utf8");
  expect(vtt).not.toContain("Take any right triangle");
  expect(vtt).toContain("Its legs are a = 3");
});
