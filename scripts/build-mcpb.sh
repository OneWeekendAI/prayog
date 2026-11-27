#!/usr/bin/env bash
# Assemble a Claude Desktop extension bundle (.mcpb) for ONE platform from a built lemma-mcp binary.
# Usage: scripts/build-mcpb.sh <binary> <platform: darwin|linux|win32> [out-dir=dist-mcpb] [web-dist-dir]
# The bundle is a zip: manifest.json + server/lemma-mcp[.exe] (+ server/web for the preview, when given).
# The manifest lists all three platforms; the one bundled binary only runs on its own, so ship one .mcpb per platform
# and name it lemma-mcp-<version>-<platform>-<arch>.mcpb (RELEASING.md).
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
bin="${1:?binary path}"
plat="${2:?platform: darwin|linux|win32}"
out="${3:-$here/dist-mcpb}"
web="${4:-}"
arch="${MCPB_ARCH:-$(uname -m)}"
[ -f "$bin" ] || { echo "no such binary: $bin" >&2; exit 1; }
ver="$(python3 -c "import json,sys; print(json.load(open('$here/packaging/mcpb/manifest.json'))['version'])")"
cargo_ver="$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/crates/lemma-mcp/Cargo.toml" | head -1)"
[ "$ver" = "$cargo_ver" ] || { echo "manifest version $ver != crates/lemma-mcp version $cargo_ver" >&2; exit 1; }
stage="$(mktemp -d)"; trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/server" "$out"
cp "$here/packaging/mcpb/manifest.json" "$stage/manifest.json"
cp "$here/LICENSE" "$stage/LICENSE"
exe=lemma-mcp; [ "$plat" = win32 ] && exe=lemma-mcp.exe
cp "$bin" "$stage/server/$exe"; chmod +x "$stage/server/$exe"
if [ -n "$web" ]; then cp -R "$web" "$stage/server/web"; rm -rf "$stage/server/web/ffmpeg"; fi
file="$out/lemma-mcp-$ver-$plat-$arch.mcpb"
rm -f "$file"
(cd "$stage" && zip -qr -X "$file" manifest.json LICENSE server)
echo "$file"
