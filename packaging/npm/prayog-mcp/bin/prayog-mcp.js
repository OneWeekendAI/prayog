#!/usr/bin/env node
"use strict";
// Launcher: fetch (once) the release binary for this platform, verify its sha256, then exec it with stdio passthrough.
const fs = require("fs");
const os = require("os");
const path = require("path");
const crypto = require("crypto");
const https = require("https");
const http = require("http");
const { spawn, spawnSync } = require("child_process");
const { fileURLToPath } = require("url");

const pkg = require("../package.json");
const TRIPLES = {
  "darwin-arm64": "aarch64-apple-darwin",
  "darwin-x64": "x86_64-apple-darwin",
  "linux-arm64": "aarch64-unknown-linux-gnu",
  "linux-x64": "x86_64-unknown-linux-gnu",
  "win32-x64": "x86_64-pc-windows-msvc",
};

const log = (m) => process.stderr.write(`prayog-mcp: ${m}\n`); // stdout is the MCP channel, never write to it
const fail = (m) => {
  log(m);
  process.exit(1);
};

function fetchBuffer(url, redirects = 5) {
  if (url.startsWith("file://")) return Promise.resolve(fs.readFileSync(fileURLToPath(url)));
  return new Promise((resolve, reject) => {
    const mod = url.startsWith("https:") ? https : http;
    mod
      .get(url, { headers: { "user-agent": "prayog-mcp-launcher" } }, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          if (redirects <= 0) return reject(new Error("too many redirects"));
          return resolve(fetchBuffer(new URL(res.headers.location, url).toString(), redirects - 1));
        }
        if (res.statusCode !== 200) {
          res.resume();
          return reject(new Error(`GET ${url} -> HTTP ${res.statusCode}`));
        }
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => resolve(Buffer.concat(chunks)));
        res.on("error", reject);
      })
      .on("error", reject);
  });
}

function findBinary(dir, exe) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isFile() && e.name === exe) return p;
    if (e.isDirectory()) {
      const r = findBinary(p, exe);
      if (r) return r;
    }
  }
  return null;
}

async function ensureBinary() {
  if (process.env.PRAYOG_MCP_BINARY) return process.env.PRAYOG_MCP_BINARY;
  const key = `${process.platform}-${process.arch}`;
  const triple = TRIPLES[key];
  if (!triple) fail(`no prebuilt binary for ${key}; build from source: https://github.com/OneWeekendAI/prayog`);
  const win = process.platform === "win32";
  const exe = win ? "prayog-mcp.exe" : "prayog-mcp";
  const cacheRoot = process.env.PRAYOG_MCP_CACHE || path.join(process.env.XDG_CACHE_HOME || path.join(os.homedir(), ".cache"), "prayog-mcp");
  const dest = path.join(cacheRoot, pkg.version, triple);
  const cached = fs.existsSync(dest) ? findBinary(dest, exe) : null;
  if (cached) return cached;

  const base = (process.env.PRAYOG_MCP_RELEASE_BASE || `https://github.com/OneWeekendAI/prayog/releases/download/v${pkg.version}`).replace(/\/$/, "");
  const asset = `prayog-mcp-${triple}.${win ? "zip" : "tar.gz"}`;
  log(`downloading ${asset} (first run)`);
  let archive, sumText;
  try {
    [archive, sumText] = await Promise.all([fetchBuffer(`${base}/${asset}`), fetchBuffer(`${base}/${asset}.sha256`)]);
  } catch (e) {
    fail(`download failed: ${e.message}`);
  }
  const want = sumText.toString("utf8").trim().split(/\s+/)[0].toLowerCase();
  const got = crypto.createHash("sha256").update(archive).digest("hex");
  if (!/^[0-9a-f]{64}$/.test(want) || want !== got) fail(`checksum mismatch for ${asset}: expected ${want}, got ${got}; not running it`);

  fs.mkdirSync(cacheRoot, { recursive: true });
  const tmp = fs.mkdtempSync(path.join(cacheRoot, "dl-"));
  const file = path.join(tmp, asset);
  fs.writeFileSync(file, archive);
  fs.mkdirSync(path.join(tmp, "x"));
  // bsdtar (macOS, Windows 10+) and GNU tar (Linux) both read what we ship; zip needs bsdtar, which Windows includes.
  const r = spawnSync("tar", ["-xf", file, "-C", path.join(tmp, "x")], { stdio: ["ignore", "ignore", "inherit"] });
  if (r.status !== 0) fail("could not extract the archive (is `tar` installed?)");
  fs.rmSync(dest, { recursive: true, force: true });
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.renameSync(path.join(tmp, "x"), dest);
  fs.rmSync(tmp, { recursive: true, force: true });
  const bin = findBinary(dest, exe);
  if (!bin) fail(`${exe} not found in ${asset}`);
  if (!win) fs.chmodSync(bin, 0o755);
  return bin;
}

ensureBinary().then((bin) => {
  const child = spawn(bin, process.argv.slice(2), { stdio: "inherit" });
  for (const s of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(s, () => child.kill(s));
  child.on("error", (e) => fail(`cannot start ${bin}: ${e.message}`));
  child.on("exit", (code, sig) => process.exit(code === null ? (sig ? 128 : 1) : code));
});
