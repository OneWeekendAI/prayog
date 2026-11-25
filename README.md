# Lemma

Prototype v0.1 of a math animation engine. A JSON Scene IR is turned into frames by a Rust engine compiled to WASM (`frame(scene, t)` is a pure function), and a SolidJS app plays it on a Canvas2D with play/pause, scrub and speed. The demo scene is "Derivative of sin".

## Run

```
./scripts/build-wasm.sh && cd web && npm i && npm run dev
```

Needs Rust with the `wasm32-unknown-unknown` target and `wasm-pack` (or `wasm-bindgen-cli`), plus Node.

## Check

```
cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs && (cd web && npm install && npm run build)
```

## Layout

- `crates/lemma-core`: IR, tiny CAS (parse, eval, derivative), motion, display list. No wasm deps.
- `crates/lemma-wasm`: wasm-bindgen wrapper (`Engine`).
- `web/`: Vite + TypeScript + SolidJS player; the side panel edits the scene JSON live.
- `scripts/`: wasm build and Node smoke test.

Display lists cross the wasm boundary as JSON for now; a binary path is future work.

Design docs are in [docs/](docs/README.md). License: Apache-2.0.
