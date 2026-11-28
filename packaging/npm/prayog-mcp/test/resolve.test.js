"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { resolveTarget, cachePath } = require("../bin/resolve");

test("win32-x64 resolves prayog-mcp.exe from the msvc zip", () => {
  assert.deepEqual(resolveTarget("win32", "x64"), {
    triple: "x86_64-pc-windows-msvc",
    win: true,
    exe: "prayog-mcp.exe",
    asset: "prayog-mcp-x86_64-pc-windows-msvc.zip",
  });
});
test("unix targets use the bare binary and tar.gz", () => {
  for (const [p, a, t] of [["darwin", "arm64", "aarch64-apple-darwin"], ["darwin", "x64", "x86_64-apple-darwin"], ["linux", "x64", "x86_64-unknown-linux-gnu"], ["linux", "arm64", "aarch64-unknown-linux-gnu"]]) {
    const r = resolveTarget(p, a);
    assert.equal(r.exe, "prayog-mcp");
    assert.equal(r.win, false);
    assert.equal(r.asset, `prayog-mcp-${t}.tar.gz`);
  }
});
test("unsupported platforms return null", () => {
  assert.equal(resolveTarget("win32", "arm64"), null);
  assert.equal(resolveTarget("freebsd", "x64"), null);
});
test("every launcher target matches a dist-workspace.toml target", () => {
  const toml = require("fs").readFileSync(require("path").join(__dirname, "../../../../dist-workspace.toml"), "utf8");
  for (const t of Object.values(require("../bin/resolve").TRIPLES)) assert.ok(toml.includes(`"${t}"`), t);
});
test("cache path is version/triple", () => {
  assert.equal(cachePath("/c", "1.0.0", "x"), require("path").join("/c", "1.0.0", "x"));
});
