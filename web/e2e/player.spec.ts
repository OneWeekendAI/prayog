// Interactive player: beat navigation, live var sliders, canvas follows the override.
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const SHOTS = "/Users/ritwiksingh/.claude-yt/jobs/13b81c2a/tmp/player";
const open = (page: Page) => page.goto("/player.html?scene=/samples/interactive-demo.json");
const canvasHash = (page: Page) =>
  page.evaluate(() => {
    const c = document.querySelector("canvas") as HTMLCanvasElement;
    const d = c.getContext("2d")!.getImageData(0, 0, c.width, c.height).data;
    let h = 0;
    for (let i = 0; i < d.length; i += 7) h = (h * 31 + d[i]) | 0;
    return h;
  });

test("player: next beat, keyboard, slider override changes the canvas, play releases it", async ({ page }) => {
  await open(page);
  await expect(page.getByTestId("player")).toBeVisible();
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible();
  await expect(page.getByRole("list", { name: "Beats" }).getByRole("listitem")).toHaveCount(3);

  // next beat: jumps to beat 1's start and shows its caption
  await page.getByRole("button", { name: "Next beat" }).click();
  await page.waitForTimeout(150);
  await expect(page.getByTestId("player-caption")).toContainText("A parabola");
  await page.keyboard.press("ArrowRight");
  await expect(page.getByTestId("player-caption")).toContainText("Watch a grow");
  // a chip jumps to its beat; ArrowLeft restarts / goes back
  await page.getByRole("listitem", { name: /Beat 3/ }).click();
  await page.waitForTimeout(200);
  await expect(page.getByTestId("player-caption")).toContainText("Drag the slider");
  await page.screenshot({ path: `${SHOTS}/beat3.png` });

  // slider: dragging pauses and overrides the variable, the canvas changes
  const before = await canvasHash(page);
  const num = page.getByLabel("a (number)");
  await num.fill("2.5");
  await num.blur();
  await page.waitForTimeout(200);
  expect(await canvasHash(page)).not.toBe(before);
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible(); // still paused
  await page.screenshot({ path: `${SHOTS}/override.png` });
  await expect(page.getByRole("button", { name: "Back to the lesson" })).toBeVisible();

  // playing again hands the variable back to the timeline
  await page.getByRole("button", { name: "Play" }).click();
  await expect(page.getByRole("button", { name: "Back to the lesson" })).toHaveCount(0);
  await page.keyboard.press("Space");
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible();
});

test("player: space toggles play, no scene shows a clear message", async ({ page }) => {
  await open(page);
  await page.getByTestId("canvas").click();
  await page.keyboard.press("Space");
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await page.keyboard.press("Space");
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible();
  await page.goto("/player.html");
  await expect(page.getByRole("alert")).toContainText("?scene=");
});

test("player: quiz pauses at its beat, marks the pick, Continue resumes", async ({ page }) => {
  await page.goto("/player.html?scene=/samples/quiz-demo.json&autoplay=1&t=2");
  const quiz = page.getByTestId("player-quiz");
  await expect(quiz).toBeVisible({ timeout: 5000 });
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible(); // paused at the beat
  await page.getByTestId("quiz-choice").nth(0).click(); // a wrong pick
  await expect(page.getByTestId("quiz-result")).toContainText("Not quite");
  await page.getByTestId("quiz-continue").click();
  await expect(quiz).toBeHidden();
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible(); // playing again
});

test("player: physics quiz q1 (projects/physics/quiz/q1) answered correctly", async ({ page }) => {
  const scene = readFileSync(fileURLToPath(new URL("../../projects/physics/quiz/q1/scene.json", import.meta.url)), "utf8");
  await page.route("**/physics-q1.json", (route) => route.fulfill({ contentType: "application/json", body: scene }));
  await page.goto("/player.html?scene=/physics-q1.json&autoplay=1&t=4");
  const quiz = page.getByTestId("player-quiz");
  await expect(quiz).toBeVisible({ timeout: 8000 });
  await expect(quiz).toContainText("Which ball lands first?");
  await page.getByTestId("quiz-choice").nth(2).click(); // "Both land together"
  await expect(page.getByTestId("quiz-result")).toContainText(/Correct/);
  await page.getByTestId("quiz-continue").click();
  await expect(quiz).toBeHidden();
});
