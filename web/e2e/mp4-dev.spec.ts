// MP4 export against the Vite DEV server (not the preview build), which is what `npm run dev` users get.
import { expect, test } from "@playwright/test";
import { readFileSync } from "node:fs";

test.setTimeout(240_000);

test("MP4 export works on the dev server (cold cache)", async ({ page }) => {
  const logs: string[] = [];
  page.on("console", (m) => logs.push(`[${m.type()}] ${m.text()}`));
  page.on("pageerror", (e) => logs.push(`[pageerror] ${e}`));
  page.on("requestfailed", (r) => logs.push(`[reqfailed] ${r.url()} ${r.failure()?.errorText}`));
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.getByRole("button", { name: "Export", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Export" });
  await dialog.getByLabel("Format").selectOption("mp4");
  await dialog.getByRole("radio", { name: "720p", exact: true }).click();
  await dialog.getByRole("radio", { name: "30 fps" }).click();
  const start = dialog.getByTestId("export-start").click();
  try {
    const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 200_000 }), start]);
    const bytes = readFileSync(await dl.path());
    expect(bytes.subarray(4, 8).toString("latin1")).toBe("ftyp");
    expect(bytes.length).toBeGreaterThan(50 * 1024);
  } catch (e) {
    console.log(logs.join("\n"));
    console.log("RESULT:", await dialog.getByTestId("export-result").textContent().catch(() => "?"));
    throw e;
  }
});
