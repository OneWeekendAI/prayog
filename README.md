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

## Driving Lemma from an LLM (MCP)

`crates/lemma-mcp` is a local stdio MCP server over the same Rust core (`crates/lemma-raster` rasterises display lists to PNG with tiny-skia and a bundled DejaVu Sans). An LLM can author a scene, validate it, CAS-check the math and look at rendered frames, with no server.

Setup (Claude Code): the repo's `.mcp.json` already registers it (`cargo run -q --release -p lemma-mcp`). Or build once with `cargo build --release -p lemma-mcp` and point any MCP client at `target/release/lemma-mcp`. Set `LEMMA_ROOT` if the client does not start in the repo.

Tools:

- `scene_schema()`: the IR in brief, plus the demo scene path.
- `validate_scene(scene_json)`: `ok` with duration, or the list of errors.
- `render_frame(scene_json, t, width=640)`: PNG of one frame.
- `render_contact_sheet(scene_json, frames=6, width=960)`: one labelled PNG grid of evenly spaced frames.
- `display_list(scene_json, t)`: the JSON display list, for precise checks.
- `cas(op, expr, var="x", other?, vars?)`: `derivative`, `simplify`, `evaluate`, `equivalent` (numeric spot-check at ~20 points).
- `save_scene(name, scene_json)`: validate, then write `web/src/scenes/<name>.json` (the web player lists it); `list_scenes()`.

Every tool taking `scene_json` also accepts `scene_name` (a file in `web/src/scenes`). Check: `node scripts/mcp-smoke.mjs` after a release build.

![demo contact sheet](docs/img/demo-contact-sheet.png)

## Layout

- `crates/lemma-core`: IR, tiny CAS (parse, eval, derivative), motion, display list. No wasm deps.
- `crates/lemma-raster`: native-only DisplayList to PNG.
- `crates/lemma-mcp`: the MCP server binary.
- `crates/lemma-wasm`: wasm-bindgen wrapper (`Engine`).
- `web/`: Vite + TypeScript + SolidJS player; the side panel edits the scene JSON live.
- `scripts/`: wasm build and Node smoke test.

Display lists cross the wasm boundary as JSON for now; a binary path is future work.

Design docs are in [docs/](docs/README.md). License: Apache-2.0.
