#!/usr/bin/env bash
# Assemble a Claude Desktop extension bundle (.mcpb) for ONE platform from a built prayog-mcp binary.
# Usage: scripts/build-mcpb.sh <binary> <platform: darwin|linux|win32> [out-dir=dist-mcpb] [web-dist-dir]
# The bundle is a zip: manifest.json + server/prayog-mcp[.exe] (+ server/web for the preview, when given).
# The manifest lists all three platforms; the one bundled binary only runs on its own, so ship one .mcpb per platform
# and name it prayog-mcp-<version>-<platform>-<arch>.mcpb (RELEASING.md).
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
bin="${1:?binary path}"
plat="${2:?platform: darwin|linux|win32}"
out="${3:-$here/dist-mcpb}"
web="${4:-}"
arch="${MCPB_ARCH:-$(uname -m)}"
[ -f "$bin" ] || { echo "no such binary: $bin" >&2; exit 1; }
ver="$(python3 -c "import json,sys; print(json.load(open('$here/packaging/mcpb/manifest.json'))['version'])")"
cargo_ver="$(python3 -c "import tomllib; print(tomllib.load(open('$here/Cargo.toml','rb'))['workspace']['package']['version'])")"
[ -n "$cargo_ver" ] && [ "$ver" = "$cargo_ver" ] || { echo "manifest version $ver != workspace version '$cargo_ver' (run scripts/set-version.sh --check)" >&2; exit 1; }
stage="$(mktemp -d)"; trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/server" "$out"
out="$(cd "$out" && pwd)" # absolute: the zip step below runs from the stage dir
cp "$here/packaging/mcpb/manifest.json" "$stage/manifest.json"
cp "$here/LICENSE" "$stage/LICENSE"
cp "$here/THIRD_PARTY_LICENSES.md" "$stage/THIRD_PARTY_LICENSES.md"
exe=prayog-mcp; [ "$plat" = win32 ] && exe=prayog-mcp.exe
cp "$bin" "$stage/server/$exe"; chmod +x "$stage/server/$exe"
if [ -n "$web" ]; then cp -R "$web" "$stage/server/web"; rm -rf "$stage/server/web/ffmpeg"; fi
file="$out/prayog-mcp-$ver-$plat-$arch.mcpb"
rm -f "$file"
(cd "$stage" && zip -qr -X "$file" manifest.json LICENSE THIRD_PARTY_LICENSES.md server)
echo "$file"
