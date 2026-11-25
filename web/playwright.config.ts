import { defineConfig, devices } from "@playwright/test";
import { existsSync } from "node:fs";

// Also run the export tests on real Google Chrome (the browser users have) when it is installed.
const chromePaths = ["/Applications/Google Chrome.app", "/usr/bin/google-chrome", "/opt/google/chrome/chrome", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"];
const hasChrome = chromePaths.some((p) => existsSync(p));

export default defineConfig({
  testDir: "e2e",
  timeout: 30_000,
  fullyParallel: false,
  workers: 1,
  reporter: "list",
  use: { baseURL: "http://127.0.0.1:4173", viewport: { width: 1440, height: 900 } },
  projects: [
    { name: "chromium", testIgnore: /mp4-dev/, use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } },
    ...(hasChrome
      ? [{ name: "chrome", testIgnore: /mp4-dev/, grep: /fills the frame|MP4 720p30|export time|export pythagoras|export derivative/, use: { ...devices["Desktop Chrome"], channel: "chrome", viewport: { width: 1440, height: 900 } } }]
      : []),
    // Same MP4 export against `npm run dev` (unbundled modules, dep pre-bundling), not the preview build.
    { name: "dev", testMatch: /mp4-dev/, use: { ...devices["Desktop Chrome"], baseURL: "http://127.0.0.1:5173", viewport: { width: 1440, height: 900 } } },
    ...(hasChrome ? [{ name: "dev-chrome", testMatch: /mp4-dev/, use: { ...devices["Desktop Chrome"], channel: "chrome", baseURL: "http://127.0.0.1:5173", viewport: { width: 1440, height: 900 } } }] : []),
  ],
  webServer: [
    { command: "npm run preview -- --host 127.0.0.1 --port 4173 --strictPort", url: "http://127.0.0.1:4173", reuseExistingServer: false, timeout: 60_000 },
    { command: "npm run dev -- --host 127.0.0.1 --port 5173 --strictPort", url: "http://127.0.0.1:5173", reuseExistingServer: false, timeout: 60_000 },
  ],
});
