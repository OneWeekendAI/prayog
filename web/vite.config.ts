import { defineConfig } from "vitest/config";
import { fileURLToPath } from "node:url";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  // relative asset URLs so the built pages work from any sub-path (GitHub Pages gallery, release archive, preview server)
  base: "./",
  build: {
    target: "es2022",
    // two pages: the editor (index.html) and the embeddable player (player.html)
    rollupOptions: { input: { main: fileURLToPath(new URL("index.html", import.meta.url)), player: fileURLToPath(new URL("player.html", import.meta.url)) } },
  },
  worker: { format: "es" },
  // ffmpeg.wasm starts its own worker via new URL(..., import.meta.url); pre-bundling moves the file and breaks it in dev.
  optimizeDeps: { exclude: ["@ffmpeg/ffmpeg", "@ffmpeg/util"] },
  resolve: { conditions: ["development", "browser"] },
  test: {
    environment: "jsdom",
    globals: true,
    include: ["src/**/*.test.{ts,tsx}"],
    server: { deps: { inline: [/solid-js/, /@solidjs/] } },
  },
});
