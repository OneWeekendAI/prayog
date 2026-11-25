// Copies the ffmpeg.wasm core into public/ffmpeg/ so dev and prod serve the same self-hosted files (no CDN).
import { copyFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "node_modules/@ffmpeg/core/dist/esm");
const to = join(root, "public/ffmpeg");
if (!existsSync(from)) {
  console.warn("copy-ffmpeg-core: @ffmpeg/core is not installed yet, skipping");
  process.exit(0);
}
mkdirSync(to, { recursive: true });
for (const f of ["ffmpeg-core.js", "ffmpeg-core.wasm"]) copyFileSync(join(from, f), join(to, f));
