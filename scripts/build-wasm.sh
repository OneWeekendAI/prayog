#!/usr/bin/env bash
# Build prayog-wasm into web/src/wasm (ES module, --target web).
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
if command -v wasm-pack >/dev/null 2>&1; then
  wasm-pack build crates/prayog-wasm --release --target web --out-dir ../../web/src/wasm --out-name prayog_wasm
else
  cargo build -p prayog-wasm --release --target wasm32-unknown-unknown
  wasm-bindgen --target web --out-dir web/src/wasm --out-name prayog_wasm \
    target/wasm32-unknown-unknown/release/prayog_wasm.wasm
fi
ls -l web/src/wasm/prayog_wasm_bg.wasm
