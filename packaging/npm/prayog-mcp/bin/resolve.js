"use strict";
// Pure platform -> release asset resolution for the launcher (unit-tested in test/resolve.test.js).
const path = require("path");

const TRIPLES = {
  "darwin-arm64": "aarch64-apple-darwin",
  "darwin-x64": "x86_64-apple-darwin",
  "linux-arm64": "aarch64-unknown-linux-gnu",
  "linux-x64": "x86_64-unknown-linux-gnu",
  "win32-x64": "x86_64-pc-windows-msvc",
};

function resolveTarget(platform, arch) {
  const triple = TRIPLES[`${platform}-${arch}`];
  if (!triple) return null;
  const win = platform === "win32";
  return {
    triple,
    win,
    exe: win ? "prayog-mcp.exe" : "prayog-mcp",
    asset: `prayog-mcp-${triple}.${win ? "zip" : "tar.gz"}`,
  };
}

function cachePath(cacheRoot, version, triple) {
  return path.join(cacheRoot, version, triple);
}

module.exports = { TRIPLES, resolveTarget, cachePath };
