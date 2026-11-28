#!/usr/bin/env bash
# Remove all build output so the next build starts clean.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo clean
rm -rf web/dist web/src/wasm dist-mcpb release-assets web/test-results web/playwright-report
echo "Clean."
