# Lemma

[![CI](https://github.com/OneWeekendAI/maths/actions/workflows/ci.yml/badge.svg)](https://github.com/OneWeekendAI/maths/actions/workflows/ci.yml)

Prototype (v0.2) of a math animation platform. A scene (JSON IR) is turned into frames by a Rust engine (`frame(scene, t)` is a pure function). The same engine runs as WASM in a SolidJS editor and natively in a local MCP server that an LLM can drive. Built-in samples live in `web/src/scenes` (derivative of sin, Pythagoras, engine features, Fourier, FTC, Taylor); `scene_list` shows them.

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
        MCP["lemma-mcp<br/>stdio MCP server, 189 tools"]
        RASTER["lemma-raster<br/>display list → PNG (tiny-skia)"]
        MCP --> RASTER
    end

    LLM(["LLM / Claude Code"]) <-->|validate · cas · render_frame ·<br/>contact sheet · scene_save| MCP
    Core --> WASM
    Core --> MCP
    MCP -->|scene_save as_sample| SCENES
    USER(["User"]) <--> EDITOR
```

There is no AI-generation step yet. Today an LLM authors scenes through the MCP tools, and a person edits them in the editor. See [docs/](docs/README.md) for the full design.

## Install

Pick one. The MCP server runs locally over stdio; your assistant drives it.

**npx (any MCP client).** Needs Node 18+. The launcher downloads the matching release binary on first run, checks its SHA-256 and caches it in `~/.cache/lemma-mcp`.

```json
{ "mcpServers": { "lemma": { "command": "npx", "args": ["-y", "lemma-math-mcp"] } } }
```

**Claude Desktop (.mcpb).** Download `lemma-mcp-<version>-<platform>-<arch>.mcpb` from the latest GitHub release and open it (or drag it into Claude Desktop, Settings, Extensions). It asks for a workspace folder (default `~/Lemma`) and optional OpenAI / ElevenLabs keys for cloud narration.

**Binaries.** Each release has `lemma-mcp-<target>.tar.gz` (`.zip` on Windows) for macOS (arm64, x86_64), Linux (x86_64, arm64) and Windows (x86_64), with a `.sha256` beside it. Unpack it, keep the `web/` folder next to the binary (the live preview serves it), and point your client at the `lemma-mcp` path.

**From source.** `cargo build --release -p lemma-mcp` (add `cd web && npm ci && npm run build` for the live preview), then use `target/release/lemma-mcp`.

Scenes and exports go under `LEMMA_ROOT` (default `~/Lemma` for an installed binary, the checkout when run from one).

## Run

```
./scripts/build-wasm.sh && cd web && npm install && npm run dev
```

Needs Rust with the `wasm32-unknown-unknown` target and `wasm-pack` (or `wasm-bindgen-cli`), plus Node. `npm run build` type-checks and builds the app; `npm test` runs vitest.

### Live preview

In an MCP session, enable `output`, run `cd web && npm run build` once, then call `open_preview`. A browser tab opens at `http://127.0.0.1:<port>/?live=1` and redraws after every edit, undo or redo.
`preview_status` shows the URL and connected tabs. Set `LEMMA_PREVIEW_PORT` to fix the port. The tab is read-only and never touches the editor autosave.

## Check

```
cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs && (cd web && npm install && npm run build)
```

## Status

MCP-first launch (see [docs/11](docs/11-mcp-first-launch.md)): M1-M4 done, M5 done except the equation step morph, M6 (packaging) not started. Live preview, native MP4 export and TeX math are built. Curriculum eval: 32 of 32 topics pass, average visual score 3.31 of 5 (target 4); see [projects/curriculum-v2/SCORECARD.md](projects/curriculum-v2/SCORECARD.md).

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
- `scene_save(path?, as_sample?)`: validate, then write the session scene to `path` (default `projects/<title-slug>/scene.json`; only `as_sample: true` writes `web/src/scenes`). `scene_open(path | name)` loads one; `scene_list()` lists the built-in samples.
- `save_scene(name, scene_json)` and `list_scenes()` are legacy: they still exist and write `web/src/scenes/<name>.json`.

Every tool taking `scene_json` also accepts `scene_name` (a file in `web/src/scenes`). Check: `node scripts/mcp-smoke.mjs` after a release build.

### Toolsets and quickstart

The server also exposes the tool layer (`crates/lemma-tools`): 189 tools (checked by the registry test in `crates/lemma-tools/tests/tools.rs`), 25 of them physics tools. Only `core` is listed at start; `toolsets_enable([...])` adds more and sends `tools/list_changed` (or start with `--all`). Run `toolsets_list` for the current toolsets and counts. They include core, object, style, number, shape, text, layout, group, anim, timeline, graph, math, geometry, recipes (topic recipes), lesson (3: `lesson_storyboard`, `lesson_autofix`, `lesson_retime`), output (4: `export_png`, `export_contact_sheet`, `export_vtt`, `export_video`). See [docs/12-tool-catalog.md](docs/12-tool-catalog.md).

```
toolsets_enable({"names":["shape","text","anim","timeline","graph","layout","number","recipes","lesson","output"]})
lesson_storyboard({"title":"What is a derivative?","beats":[{"caption":"The slope of a curve","recipe":{"name":"derivative_slope"}},{"caption":"Zooming in on a limit","recipe":{"name":"limit_approach"}}]})
lesson_autofix({})            // then lint_scene: clean
export_video({"preset":"720p","fps":30})   // exports/<title>.mp4, native H.264, no ffmpeg
export_video({"format":"gif","width":640,"fps":15,"from":2,"to":7})   // exports/<title>.gif, global palette, static holds merged
export_vtt({}) ; export_contact_sheet({"frames":12,"path":"docs/img/my-lesson.png"})
```

![demo contact sheet](docs/img/demo-contact-sheet.png)

## Voice-over (narration)

`narrate` speaks each beat's caption (TeX between `$...$` becomes words: `\frac{a}{b}` is "a over b", `x^2` "x squared", `\pi` "pi", `=` "equals") or the beat's optional `narration` text, writes `exports/<title>.wav`, and lengthens any beat shorter than its audio, so a lesson never cuts the voice (`lesson_retime` respects it too). Then `export_video` with `narration: true` writes the MP4 natively and, when `ffmpeg` is on PATH, muxes the audio in as AAC; without ffmpeg you get `video.mp4`, `video.wav` and `video.vtt` side by side. The interactive player plays `<scene>.wav` next to the scene JSON (or `?narration=<url>`) in sync with play, pause, seek and beat jumps.

Backends: `auto` (macOS `say`, else `espeak-ng`; if neither exists it errors with an install hint), `say`, `espeak-ng`, and the cloud backends `openai` and `elevenlabs`. `tone` makes silent audio of a length that follows the text, for tests.

**Privacy.** Speech is made on your machine by default. The cloud backends are never chosen by `auto`: they run only when you pass `backend: "openai"` or `"elevenlabs"` and `OPENAI_API_KEY` / `ELEVENLABS_API_KEY` is set in the environment. Only then is the narration text sent to that service (through `curl`; the key is not put on a command line). Without the key nothing leaves your machine.

## Layout

- `crates/lemma-core`: IR, tiny CAS (parse, eval, derivative), motion, display list. No wasm deps.
- `crates/lemma-tools`: the tool layer (registry, session with undo, toolsets, lint, autofix, recipes, lesson and output tools, physics tools).
- `crates/lemma-typeset`: TeX-subset math typesetting (OpenType MATH layout to glyph paths).
- `crates/lemma-raster`: native-only DisplayList to PNG.
- `crates/lemma-mcp`: the MCP server binary (stdio, live preview, native MP4 export).
- `crates/lemma-wasm`: wasm-bindgen wrapper (`Engine`).
- `web/`: Vite + TypeScript + SolidJS player; the side panel edits the scene JSON live.
- `scripts/`: wasm build, Node smoke tests, tool-compose scripts.
- `projects/`: lessons built through MCP, with per-lesson `GAPS.md` and the curriculum scorecards.

Display lists cross the wasm boundary as JSON for now; a binary path is future work.

Design docs are in [docs/](docs/README.md). License: Apache-2.0.
