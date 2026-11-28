#!/usr/bin/env bash
# Set the Prayog version in one place and sync it everywhere.
#   scripts/set-version.sh 0.3.0     set a new version
#   scripts/set-version.sh --check   fail if any file disagrees with Cargo.toml
# Source of truth: [workspace.package] version in the root Cargo.toml.
set -euo pipefail
cd "$(dirname "$0")/.."
JSON_FILES=(packaging/npm/prayog-mcp/package.json packaging/mcpb/manifest.json web/package.json)
current() { python3 -c 'import tomllib;print(tomllib.load(open("Cargo.toml","rb"))["workspace"]["package"]["version"])'; }

if [ "${1:-}" = "--check" ]; then
  v=$(current); bad=0
  for f in "${JSON_FILES[@]}"; do
    got=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["version"])' "$f")
    [ "$got" = "$v" ] || { echo "$f has $got, Cargo.toml has $v"; bad=1; }
  done
  grep -q "^## $v\$" CHANGELOG.md || { echo "CHANGELOG.md has no '## $v' section"; bad=1; }
  [ $bad = 0 ] && echo "All versions are $v"; exit $bad
fi

new="${1:?usage: scripts/set-version.sh <version> | --check}"
[[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "not a semver: $new"; exit 1; }
python3 - "$new" <<'PY'
import re, sys
new = sys.argv[1]
s = open("Cargo.toml").read()
s = re.sub(r'(\[workspace\.package\][^\[]*?\nversion = ")[^"]+(")', r'\g<1>' + new + r'\2', s, count=1)
s = re.sub(r'(\{ path = "crates/prayog-[a-z]+", version = ")[^"]+(" \})', r'\g<1>' + new + r'\2', s)
open("Cargo.toml", "w").write(s)
PY
for f in "${JSON_FILES[@]}"; do
  python3 - "$f" "$new" <<'PY'
import json, sys
p, new = sys.argv[1], sys.argv[2]
import re
s = open(p).read()
s, n = re.subn(r'("version"\s*:\s*")[^"]+(")', lambda m: m.group(1) + new + m.group(2), s, count=1)
assert n == 1, p + ": no version field"
open(p, "w").write(s)
PY
done
(cd web && npm install --package-lock-only --silent >/dev/null 2>&1) || true
cargo update -w -q 2>/dev/null || true
echo "Version set to $new. Add a '## $new' section to CHANGELOG.md, then run scripts/set-version.sh --check."
