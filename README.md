# Lemma

Prototype (v0.2) of a math animation platform. A scene (JSON IR) is turned into frames by a Rust engine (`frame(scene, t)` is a pure function). The same engine runs as WASM in a SolidJS editor and natively in a local MCP server that an LLM can drive. Samples: "Derivative of sin" and "Pythagoras' theorem".

## How it works today

```mermaid
flowchart LR
    subgraph Core["crates/lemma-core (Rust)"]
        IR["ir.rs<br/>Scene IR: objects, timeline, trackers"]
        EXPR["expr.rs<br/>tiny CAS: parse, eval, derivative, simplify"]
        MOTION["motion.rs<br/>Compiled scene → frame(t)<br/>(pure, deterministic)"]
        DL["display.rs<br/>Display list: paths, circles, text + object ids"]
        UIS["ui_schema.rs<br/>field descriptors per object/action kind"]
        NAMES["names.rs<br/>friendly object names"]
        IR --> MOTION
        EXPR --> MOTION
        MOTION --> DL
    end

    subgraph Web["Browser: web/ (SolidJS)"]
        WASM["lemma-wasm<br/>Engine: frame_json, ui_schema_json,<br/>validate, names"]
        STORE["editor/store.ts<br/>scene store + undo/redo + autosave"]
        EDITOR["Editor UI (web/src/ui kit)<br/>Outline · Inspector (generated) · Timeline · Advanced JSON"]
        CANVAS["render.ts<br/>Canvas2D renderer + player"]
        SCENES[("web/src/scenes/*.json<br/>samples")]
        SCENES --> STORE
        EDITOR <--> STORE
        STORE -->|scene JSON| WASM
        WASM -->|display list| CANVAS
        WASM -->|ui schema + names| EDITOR
        CANVAS -->|click selects object| EDITOR
    end

    subgraph Native["Local / native"]
        MCP["lemma-mcp<br/>stdio MCP server, 151 tools"]
        RASTER["lemma-raster<br/>display list → PNG (tiny-skia)"]
        MCP --> RASTER
    end

    LLM(["LLM / Claude Code"]) <-->|validate · cas · render_frame ·<br/>contact sheet · save_scene| MCP
    Core --> WASM
    Core --> MCP
    MCP -->|save_scene| SCENES
    USER(["User"]) <--> EDITOR
```

There is no AI-generation step yet. Today an LLM authors scenes through the MCP tools, and a person edits them in the editor. See [docs/](docs/README.md) for the full design.

## Run

```
./scripts/build-wasm.sh && cd web && npm i && npm run dev
```

Needs Rust with the `wasm32-unknown-unknown` target and `wasm-pack` (or `wasm-bindgen-cli`), plus Node.

### Live preview

In an MCP session, enable `output`, run `cd web && npm run build` once, then call `open_preview`. A browser tab opens at `http://127.0.0.1:<port>/?live=1` and redraws after every edit, undo or redo.
`preview_status` shows the URL and connected tabs. Set `LEMMA_PREVIEW_PORT` to fix the port. The tab is read-only and never touches the editor autosave.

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

### Toolsets and quickstart

The server also exposes the tool layer (`crates/lemma-tools`): 151 tools in 16 toolsets. Only `core` (21 tools) is listed at start; `toolsets_enable([...])` adds more and sends `tools/list_changed` (or start with `--all`). Toolsets: core, object, style, number, shape, text, layout, group, anim, timeline, graph, math, geometry, recipes (12 topic recipes), lesson (3: `lesson_storyboard`, `lesson_autofix`, `lesson_retime`), output (4: `export_png`, `export_contact_sheet`, `export_vtt`, `export_video`). See [docs/12-tool-catalog.md](docs/12-tool-catalog.md).

```
toolsets_enable({"names":["shape","text","anim","timeline","graph","layout","number","recipes","lesson","output"]})
lesson_storyboard({"title":"What is a derivative?","beats":[{"caption":"The slope of a curve","recipe":{"name":"derivative_slope"}},{"caption":"Zooming in on a limit","recipe":{"name":"limit_approach"}}]})
lesson_autofix({})            // then lint_scene: clean
export_video({"preset":"720p","fps":30})   // exports/<title>.mp4, native H.264, no ffmpeg
export_vtt({}) ; export_contact_sheet({"frames":12,"path":"docs/img/my-lesson.png"})
```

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
