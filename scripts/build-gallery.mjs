// Static gallery: site/gallery/index.html from projects/maths/curriculum-v3/*/result.json + contact sheets (+ short GIF clips).
// Usage: node scripts/build-gallery.mjs [--no-gif] [--max-mb=60]
//   PRAYOG_MCP_BIN (default target/release/prayog-mcp) makes the GIFs through the export_video tool.
//   Needs web/dist (cd web && npm run build) for the interactive player pages. Output (site/) is gitignored.
import { spawn, spawnSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, readdirSync, existsSync, copyFileSync, rmSync, cpSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const srcDir = join(root, "projects/maths/curriculum-v3");
const out = join(root, "site/gallery");
const noGif = process.argv.includes("--no-gif");
const maxMb = Number((process.argv.find((a) => a.startsWith("--max-mb=")) || "--max-mb=60").split("=")[1]);
const bin = process.env.PRAYOG_MCP_BIN || join(root, "target/release/prayog-mcp");
const CLIP_S = 4, CLIP_W = 480;

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const GROUPS = { p: "Primary", m: "Middle school", s: "Secondary", h: "Higher", u: "University" };

const topics = readdirSync(srcDir, { withFileTypes: true })
  .filter((d) => d.isDirectory() && existsSync(join(srcDir, d.name, "result.json")) && existsSync(join(srcDir, d.name, "scene.json")))
  .map((d) => ({ dir: d.name, ...JSON.parse(readFileSync(join(srcDir, d.name, "result.json"), "utf8")) }))
  .sort((a, b) => a.id.localeCompare(b.id));
if (!topics.length) throw new Error(`no topics under ${srcDir}`);

rmSync(out, { recursive: true, force: true });
for (const d of ["sheets", "clips", "scenes"]) mkdirSync(join(out, d), { recursive: true });

// interactive player (the built web app's player.html) with every scene beside it
const dist = join(root, "web/dist");
const havePlayer = existsSync(join(dist, "player.html"));
if (havePlayer) {
  mkdirSync(join(out, "player"), { recursive: true });
  copyFileSync(join(dist, "player.html"), join(out, "player/player.html"));
  cpSync(join(dist, "assets"), join(out, "player/assets"), { recursive: true });
} else console.warn("web/dist missing: gallery will have no interactive player links (run `cd web && npm run build`)");

for (const t of topics) {
  copyFileSync(join(srcDir, t.dir, "scene.json"), join(out, "scenes", `${t.id}.json`));
  const sheet = join(srcDir, t.dir, "contact-sheet.png");
  if (!existsSync(sheet)) continue;
  // full-size sheets are ~2 MB each: shrink to a 1400 px JPEG with sips (macOS) or ImageMagick when present, else ship the PNG
  const jpg = join(out, "sheets", `${t.id}.jpg`);
  const ok = spawnSync("sips", ["-Z", "1400", "-s", "format", "jpeg", "-s", "formatOptions", "70", sheet, "--out", jpg], { stdio: "ignore" }).status === 0
    || spawnSync("convert", [sheet, "-resize", "1400x", "-quality", "70", jpg], { stdio: "ignore" }).status === 0;
  if (!ok) copyFileSync(sheet, join(out, "sheets", `${t.id}.png`));
}

// GIF clips through the MCP export tool
async function makeClips() {
  const child = spawn(bin, ["--all"], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
  let buf = "", nextId = 1;
  const pending = new Map();
  child.stdout.on("data", (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf("\n")) >= 0) {
      const line = buf.slice(0, i).trim();
      buf = buf.slice(i + 1);
      if (!line) continue;
      const m = JSON.parse(line);
      if (m.id !== undefined && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
    }
  });
  const request = (method, params) => new Promise((resolve, reject) => {
    const id = nextId++;
    const timer = setTimeout(() => reject(new Error(`timeout ${method}`)), 300000);
    pending.set(id, (m) => { clearTimeout(timer); m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m.result); });
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
  });
  await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "gallery", version: "0" } });
  child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
  const call = async (name, args) => {
    const r = await request("tools/call", { name, arguments: args });
    if (r.isError) throw new Error(`${name}: ${r.content.map((c) => c.text).join(" ").slice(0, 300)}`);
  };
  for (const fps of [12, 8]) {
    for (const t of topics) {
      const from = Math.max(0, Math.min(t.duration_s * 0.4, t.duration_s - CLIP_S));
      await call("scene_open", { path: `projects/maths/curriculum-v3/${t.dir}/scene.json` });
      await call("export_video", { format: "gif", width: CLIP_W, fps, from, to: from + CLIP_S, path: `site/gallery/clips/${t.id}.gif` });
    }
    const mb = topics.reduce((s, t) => s + statSync(join(out, "clips", `${t.id}.gif`)).size, 0) / 1e6;
    console.log(`clips at ${fps} fps: ${mb.toFixed(1)} MB`);
    if (mb <= maxMb * 0.8) break;
  }
  child.kill();
}
if (!noGif) {
  if (!existsSync(bin)) throw new Error(`${bin} not found (cargo build --release -p prayog-mcp, or set PRAYOG_MCP_BIN, or use --no-gif)`);
  await makeClips();
}

const card = (t) => {
  const clip = !noGif && existsSync(join(out, "clips", `${t.id}.gif`));
  const sheetFile = ["jpg", "png"].map((e) => `${t.id}.${e}`).find((f) => existsSync(join(out, "sheets", f)));
  const sheet = !!sheetFile;
  const media = clip
    ? `<img src="clips/${t.id}.gif" loading="lazy" alt="${esc(t.topic)} clip">`
    : sheet ? `<img src="sheets/${sheetFile}" loading="lazy" alt="${esc(t.topic)} contact sheet">` : "";
  return `<article class="card" id="${t.id}">
  ${media}
  <div class="body"><h3>${esc(t.topic)}</h3>
  <p class="meta">${Math.round(t.duration_s)} s${t.lint_clean ? " · lint clean" : ""}${t.cas_checked ? " · math checked" : ""}</p>
  <p class="links">${havePlayer ? `<a href="player/player.html?scene=../scenes/${t.id}.json&autoplay=1">Play interactive</a>` : ""}${sheet ? `<a href="sheets/${sheetFile}">Contact sheet</a>` : ""}<a href="scenes/${t.id}.json" download>Scene JSON</a></p></div>
</article>`;
};

const sections = Object.entries(GROUPS)
  .map(([k, name]) => [name, topics.filter((t) => t.id.startsWith(k))])
  .filter(([, ts]) => ts.length)
  .map(([name, ts]) => `<h2>${name}</h2>\n<div class="grid">\n${ts.map(card).join("\n")}\n</div>`)
  .join("\n");

writeFileSync(join(out, "index.html"), `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Prayog gallery</title>
<style>
body{margin:0;background:#12151b;color:#e6e9ef;font:16px/1.5 system-ui,sans-serif}
header,main{max-width:1180px;margin:0 auto;padding:1.2rem}
h1{margin:.4rem 0}h2{margin:2rem 0 .6rem;color:#58c4dd}
.lead{color:#aab2c0;max-width:60ch}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:1rem}
.card{background:#1b2029;border-radius:10px;overflow:hidden;border:1px solid #2a3140}
.card img{display:block;width:100%;aspect-ratio:16/9;object-fit:cover;background:#000}
.body{padding:.7rem .9rem}.body h3{margin:0 0 .2rem;font-size:1rem}
.meta{margin:0;color:#8d97a8;font-size:.85rem}.links{margin:.5rem 0 0;display:flex;gap:.9rem;flex-wrap:wrap;font-size:.9rem}
a{color:#ffb74d}
</style></head><body>
<header><h1>Prayog gallery</h1>
<p class="lead">${topics.length} math lessons, each built by an AI assistant that only used the Prayog MCP tools: scene edits, lint, CAS checks and frame review. Clips are ${CLIP_S}-second excerpts; open a lesson to play it in full with live sliders.</p></header>
<main>
${sections}
</main></body></html>
`);

let total = 0;
const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) e.isDirectory() ? walk(join(d, e.name)) : (total += statSync(join(d, e.name)).size); };
walk(out);
console.log(`gallery: ${topics.length} topics, ${(total / 1e6).toFixed(1)} MB at ${out}/index.html`);
if (total / 1e6 > maxMb) { console.error(`over the ${maxMb} MB budget`); process.exit(1); }
