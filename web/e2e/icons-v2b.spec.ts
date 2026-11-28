import { expect, test, type Page } from "@playwright/test";
import { mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

// Network is mocked with fixture SVGs; the real Iconify API is never contacted.
const FIX = join(process.cwd(), "../crates/prayog-tools/tests/icons");
const svg = (n: string) => readFileSync(join(FIX, n), "utf8");
const SHOT_DIR = process.env.PRAYOG_ICON_SHOTS;
const NO_PICK = process.env.PRAYOG_E2E_DISABLE_EDIT === "1"; // proves the pixel test can fail: the pick never happens

const LIB = {
  lucide: { name: "Lucide", license: { title: "ISC License", spdx: "ISC" } },
  tabler: { name: "Tabler Icons", license: { title: "MIT", spdx: "MIT" } },
};
const ALL = ["lucide:heart", "lucide:rocket", "lucide:atom", "tabler:star-filled", "tabler:bulb-filled"];

async function mockIconify(page: Page, seen: string[] = []) {
  await page.route("https://api.iconify.design/**", async (route) => {
    const u = new URL(route.request().url());
    seen.push(u.pathname + u.search);
    if (u.pathname === "/search") {
      const q = u.searchParams.get("query") ?? "";
      const p = u.searchParams.get("prefix");
      const icons = ALL.filter((i) => (!p || i.startsWith(`${p}:`)) && (q === "all" || i.includes(q) || q === "icon"));
      const prefixes = [...new Set(icons.map((i) => i.split(":")[0]))];
      return route.fulfill({ json: { icons, total: icons.length, limit: 48, start: 0, collections: Object.fromEntries(prefixes.map((x) => [x, LIB[x as keyof typeof LIB]])) } });
    }
    const m = u.pathname.match(/^\/([^/]+)\/([^/]+)\.svg$/);
    if (m) return route.fulfill({ contentType: "image/svg+xml", body: svg(`${m[1]}-${m[2]}.svg`) });
    return route.fulfill({ status: 404, body: "" });
  });
}

const canvasPixels = (page: Page) => page.evaluate(() => (document.querySelector("canvas") as HTMLCanvasElement).toDataURL());
const saved = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem("prayog.scene.v1")!));
const icons = async (page: Page) => (await saved(page)).objects.filter((o: { type: string }) => o.type === "icon");
const seek = async (page: Page, t: number) => {
  await page.getByLabel("Seek").fill(String(t));
  await page.waitForTimeout(250);
};
const openPicker = async (page: Page) => {
  await page.getByRole("button", { name: "Add object" }).click();
  await page.getByRole("menuitem", { name: "Icon" }).click();
  await expect(page.getByRole("dialog", { name: "Add an icon" })).toBeVisible();
};
const search = async (page: Page, q: string) => {
  await page.getByLabel("Search icons").fill(q);
  await expect(page.getByRole("group", { name: "Icon results" })).toBeVisible();
};

test.beforeEach(async ({ page }) => {
  await mockIconify(page);
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
  await page.evaluate(() => localStorage.removeItem("prayog.scene.v1"));
  await page.reload();
  await expect(page.getByRole("navigation", { name: "Outline" })).toBeVisible();
});

test("search -> pick puts a centred icon on the canvas (pixels change) and undo removes it", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await seek(page, 3);
  const before = await canvasPixels(page);
  await seek(page, 2);
  await openPicker(page);
  await search(page, "heart");
  await expect(page.getByText(/Lucide: ISC/)).toBeVisible();
  if (SHOT_DIR) {
    await page.getByLabel("Search icons").fill("icon");
    await expect(page.getByRole("button", { name: "bulb-filled" })).toBeVisible();
    mkdirSync(SHOT_DIR, { recursive: true });
    await page.screenshot({ path: join(SHOT_DIR, "v2b-picker.png") });
    await search(page, "heart");
  }
  if (!NO_PICK) await page.getByRole("button", { name: "heart" }).click();
  else await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await seek(page, 3);
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).not.toBe(before);
  const [ic] = await icons(page);
  expect(ic.source).toBe("lucide:heart");
  expect(ic.licence).toBe("ISC");
  expect(ic.pos).toEqual(["640", "360"]);
  expect(ic.color).toMatch(/^#/);
  expect(ic.paths.length).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Undo" }).click();
  expect(await icons(page)).toHaveLength(0);
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).toBe(before);
  await page.getByRole("button", { name: "Redo" }).click();
  expect(await icons(page)).toHaveLength(1);
  expect(errors).toEqual([]);
});

test("upload an SVG file inserts it; a multicolour SVG keeps its colours", async ({ page }) => {
  await seek(page, 3);
  const before = await canvasPixels(page);
  await seek(page, 2);
  await openPicker(page);
  await page.getByRole("tab", { name: "Upload SVG" }).click();
  await page.locator('input[type="file"]').setInputFiles(join(FIX, "multicolour-flask.svg"));
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await seek(page, 3);
  await expect.poll(() => canvasPixels(page), { timeout: 5000 }).not.toBe(before);
  const [ic] = await icons(page);
  expect(ic.source).toBe("file:multicolour-flask.svg");
  expect(ic.keep_colors).toBe(true);
  await expect(page.locator('[data-object="icon1"]')).toBeVisible();
  await page.locator('[data-object="icon1"] .outline-row').click();
  await expect(page.getByRole("switch", { name: "Keep original colours" })).toBeChecked();
  await page.getByRole("switch", { name: "Keep original colours" }).click();
  expect((await icons(page))[0].keep_colors).toBe(false);
});

test("drag and drop an SVG onto the upload area", async ({ page }) => {
  await openPicker(page);
  await page.getByRole("tab", { name: "Upload SVG" }).click();
  const data = svg("lucide-atom.svg");
  const dt = await page.evaluateHandle((d) => {
    const t = new DataTransfer();
    t.items.add(new File([d], "atom.svg", { type: "image/svg+xml" }));
    return t;
  }, data);
  await page.getByTestId("file-drop").dispatchEvent("drop", { dataTransfer: dt });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await icons(page))[0].source).toBe("file:atom.svg");
});

test("a bad SVG shows an inline error and adds nothing", async ({ page }) => {
  await openPicker(page);
  await page.getByRole("tab", { name: "Upload SVG" }).click();
  await page.locator('input[type="file"]').setInputFiles({ name: "notes.svg", mimeType: "image/svg+xml", buffer: Buffer.from("this is not a picture") });
  await expect(page.getByRole("alert")).toContainText(/does not look like an SVG/);
  await page.locator('input[type="file"]').setInputFiles({ name: "broken.svg", mimeType: "image/svg+xml", buffer: Buffer.from("<svg xmlns='http://www.w3.org/2000/svg'><path d='M0 0'") });
  await expect(page.getByRole("alert")).toContainText(/could not be used/);
  await expect(page.getByRole("dialog")).toBeVisible();
  expect(await icons(page)).toHaveLength(0);
});

test("offline: a friendly message points to Upload", async ({ page }) => {
  await page.unroute("https://api.iconify.design/**");
  await page.route("https://api.iconify.design/**", (r) => r.abort("internetdisconnected"));
  await openPicker(page);
  await page.getByLabel("Search icons").fill("heart");
  await expect(page.getByRole("alert")).toContainText(/Upload tab/);
  await page.getByRole("button", { name: "Upload an SVG instead" }).click();
  await expect(page.getByTestId("file-drop")).toBeVisible();
});

test("replace keeps position, size and style; the Inspector hides the drawing data", async ({ page }) => {
  await openPicker(page);
  await search(page, "heart");
  await page.getByRole("button", { name: "heart" }).click();
  await page.locator('[data-object="icon1"] .outline-row').click();
  const size = page.locator('[data-field="size"] input');
  await size.fill("150");
  await size.blur();
  // Plain mode: no shapes / view box fields
  await expect(page.locator('[data-field="paths"]')).toHaveCount(0);
  await expect(page.locator('[data-field="view_box"]')).toHaveCount(0);
  if (SHOT_DIR) await page.screenshot({ path: join(SHOT_DIR, "v2b-inspector.png") });
  const [a] = await icons(page);
  await page.getByRole("button", { name: "Replace icon..." }).click();
  await expect(page.getByRole("dialog", { name: "Replace icon" })).toBeVisible();
  await search(page, "rocket");
  await page.getByRole("button", { name: "rocket" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const list = await icons(page);
  expect(list).toHaveLength(1);
  const [b] = list;
  expect(b.id).toBe(a.id);
  expect(b.pos).toEqual(a.pos);
  expect(b.size).toBe("150");
  expect(b.color).toBe(a.color);
  expect(b.source).toBe("lucide:rocket");
  expect(JSON.stringify(b.paths)).not.toBe(JSON.stringify(a.paths));
  await page.getByRole("button", { name: "Undo" }).click();
  expect((await icons(page))[0].source).toBe("lucide:heart");
});

test("library filter narrows results and a reload keeps the icon (autosave)", async ({ page }) => {
  await openPicker(page);
  await page.getByLabel("Search icons").fill("icon");
  await expect(page.getByRole("button", { name: "bulb-filled" })).toBeVisible();
  await page.getByLabel("Library").selectOption("tabler");
  await expect(page.getByRole("button", { name: "heart" })).toHaveCount(0);
  await page.getByRole("button", { name: "star-filled" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await icons(page))[0].licence).toBe("MIT");
  await page.reload();
  await expect(page.locator('[data-object="icon1"]')).toBeVisible();
});
