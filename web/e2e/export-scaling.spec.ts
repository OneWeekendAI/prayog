// Exported frames must fill the frame exactly like the player: same scene bounding box, any size and aspect ratio.
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

test.setTimeout(120_000);

const ASPECTS = [
  { label: "16:9 (1280 x 720)", vw: 1280, vh: 720 },
  { label: "Vertical 9:16 (720 x 1280)", vw: 720, vh: 1280 },
  { label: "Square (1080 x 1080)", vw: 1080, vh: 1080 },
];
const RES = [
  { id: "720p", short: 720 },
  { id: "1080p", short: 1080 },
  { id: "4K", short: 2160 },
];
type Box = { x0: number; y0: number; x1: number; y1: number };

/** Runs in the page: bounding box (fractions) of pixels that differ from the frame's own background, inside `crop`. */
const BBOX = `(src, sw, sh, crop) => {
  const c = document.createElement("canvas");
  c.width = crop.w; c.height = crop.h;
  const ctx = c.getContext("2d");
  ctx.drawImage(src, crop.x, crop.y, crop.w, crop.h, 0, 0, crop.w, crop.h);
  const d = ctx.getImageData(0, 0, crop.w, crop.h).data;
  const bg = [d[0], d[1], d[2]];
  let x0 = 1e9, y0 = 1e9, x1 = -1, y1 = -1;
  for (let y = 0; y < crop.h; y++) for (let x = 0; x < crop.w; x++) {
    const i = (y * crop.w + x) * 4;
    if (Math.abs(d[i] - bg[0]) + Math.abs(d[i + 1] - bg[1]) + Math.abs(d[i + 2] - bg[2]) > 40) {
      if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
    }
  }
  return { x0: x0 / crop.w, y0: y0 / crop.h, x1: (x1 + 1) / crop.w, y1: (y1 + 1) / crop.h, w: crop.w, h: crop.h };
}`;

async function playerBox(page: Page, vw: number, vh: number): Promise<Box> {
  return page.evaluate(
    ([fn, vw, vh]) => {
      const canvas = document.querySelector("canvas")!;
      const s = Math.min(canvas.width / vw, canvas.height / vh);
      const crop = { x: Math.round((canvas.width - vw * s) / 2), y: Math.round((canvas.height - vh * s) / 2), w: Math.round(vw * s), h: Math.round(vh * s) };
      return (0, eval)(fn as string)(canvas, canvas.width, canvas.height, crop);
    },
    [BBOX, vw, vh] as const,
  );
}

async function fileBox(page: Page, bytes: Buffer, kind: "png" | "webm") {
  return page.evaluate(
    async ([fn, b64, kind]) => {
      const bin = atob(b64 as string);
      const arr = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
      let src: CanvasImageSource, w: number, h: number;
      if (kind === "png") {
        const bmp = await createImageBitmap(new Blob([arr], { type: "image/png" }));
        src = bmp; w = bmp.width; h = bmp.height;
      } else {
        const v = document.createElement("video");
        v.muted = true;
        v.src = URL.createObjectURL(new Blob([arr], { type: "video/webm" }));
        await new Promise<void>((res, rej) => { v.onloadeddata = () => res(); v.onerror = () => rej(new Error("cannot decode")); });
        v.currentTime = 0.01;
        await new Promise<void>((res) => (v.onseeked = () => res()));
        src = v; w = v.videoWidth; h = v.videoHeight;
      }
      return (0, eval)(fn as string)(src, w, h, { x: 0, y: 0, w, h });
    },
    [BBOX, bytes.toString("base64"), kind] as const,
  );
}

async function download(page: Page, dialog: ReturnType<Page["getByRole"]>) {
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 100_000 }), dialog.getByTestId("export-start").click()]);
  return readFileSync(await dl.path());
}

const near = (a: number, b: number) => expect(Math.abs(a - b), `${a} vs ${b}`).toBeLessThan(0.03);

for (const a of ASPECTS) {
  test(`export fills the frame like the player: ${a.label}`, async ({ page }) => {
    await page.goto("/");
    await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
    await page.locator(".outline-row.scene-row").click();
    await page.getByLabel("Canvas size").selectOption({ label: a.label });
    const end = 12;
    await page.getByLabel("Seek").fill(String(end - 0.1));
    await page.waitForTimeout(300);
    const ref = await playerBox(page, a.vw, a.vh);
    expect(ref.x1 - ref.x0, "player draws something").toBeGreaterThan(0.3);

    for (const r of RES) {
      await page.getByRole("button", { name: "Export", exact: true }).click();
      const dialog = page.getByRole("dialog", { name: "Export" });
      await dialog.getByRole("radio", { name: r.id, exact: true }).click();
      const want = a.vw >= a.vh ? [Math.round((r.short * a.vw) / a.vh), r.short] : [r.short, Math.round((r.short * a.vh) / a.vw)];

      await dialog.getByLabel("Format").selectOption("png");
      const png = await fileBox(page, await download(page, dialog), "png");
      expect([png.w, png.h]).toEqual(want);

      await dialog.getByLabel("Format").selectOption("webm");
      await dialog.getByRole("radio", { name: "24 fps" }).click();
      await dialog.getByRole("radio", { name: "Custom" }).click();
      await dialog.getByLabel("Start (s)").fill(String(end - 0.1));
      await dialog.getByLabel("Start (s)").press("Enter");
      const webm = await fileBox(page, await download(page, dialog), "webm");
      expect([webm.w, webm.h]).toEqual(want);

      for (const [name, got] of [["png", png], ["webm", webm]] as const) {
        for (const k of ["x0", "y0", "x1", "y1"] as const) {
          near(got[k], ref[k]);
        }
        expect(got.x1, `${name} ${r.id} reaches the right edge of the preview`).toBeGreaterThan(ref.x1 - 0.03);
        expect(got.y1, `${name} ${r.id} reaches the bottom edge of the preview`).toBeGreaterThan(ref.y1 - 0.03);
      }
      await page.keyboard.press("Escape");
    }
  });
}
