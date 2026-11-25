#!/usr/bin/env bash
# Build lemma-wasm into web/src/wasm (ES module, --target web).
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
if command -v wasm-pack >/dev/null 2>&1; then
  wasm-pack build crates/lemma-wasm --release --target web --out-dir ../../web/src/wasm --out-name lemma_wasm
else
  cargo build -p lemma-wasm --release --target wasm32-unknown-unknown
  wasm-bindgen --target web --out-dir web/src/wasm --out-name lemma_wasm \
    target/wasm32-unknown-unknown/release/lemma_wasm.wasm
fi
ls -l web/src/wasm/lemma_wasm_bg.wasm
