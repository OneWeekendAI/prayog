# Prayog

[![CI](https://github.com/OneWeekendAI/prayog/actions/workflows/ci.yml/badge.svg)](https://github.com/OneWeekendAI/prayog/actions/workflows/ci.yml)

Prayog (Hindi: experiment) is a JSON-scene explainer-video engine. You describe a scene as JSON, and a deterministic Rust engine turns it into frames (`frame(scene, t)` is a pure function). The same engine runs as WASM in a SolidJS editor and natively in a local MCP server that an LLM can drive.

Maths is supported today (equations, graphs, geometry, a built-in CAS, narration, MP4/GIF export). Physics and chemistry explainers are planned; some physics tools already exist.

## How it works today

```mermaid
flowchart LR
    subgraph Core["crates/prayog-core (Rust)"]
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
        WASM["prayog-wasm<br/>Engine: frame_json, ui_schema_json,<br/>validate, names"]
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
        MCP["prayog-mcp<br/>stdio MCP server, 189 tools"]
        RASTER["prayog-raster<br/>display list → PNG (tiny-skia)"]
        MCP --> RASTER
    end

    LLM(["LLM / Claude Code"]) <-->|validate · cas · render_frame ·<br/>contact sheet · scene_save| MCP
    Core --> WASM
    Core --> MCP
    MCP -->|scene_save as_sample| SCENES
    USER(["User"]) <--> EDITOR
```

There is no AI-generation step yet. Today an LLM authors scenes through the MCP tools, and a person edits them in the editor.

## Install

Pick one. The MCP server runs locally over stdio; your assistant drives it.

**npx (any MCP client).** Needs Node 18+. The launcher downloads the matching release binary on first run, checks its SHA-256 and caches it in `~/.cache/prayog-mcp`.

```json
{ "mcpServers": { "prayog": { "command": "npx", "args": ["-y", "@prayog/mcp"] } } }
```

**Claude Desktop (.mcpb).** Download `prayog-mcp-<version>-<platform>-<arch>.mcpb` from the latest GitHub release and open it (or drag it into Claude Desktop, Settings, Extensions). It asks for a workspace folder (default `~/Prayog`) and optional OpenAI / ElevenLabs keys for cloud narration.

**Binaries.** Each release has `prayog-mcp-<target>.tar.gz` (`.zip` on Windows) for macOS (arm64, x86_64), Linux (x86_64, arm64) and Windows (x86_64), with a `.sha256` beside it. Unpack it, keep the `web/` folder next to the binary (the live preview serves it), and point your client at the `prayog-mcp` path.

**From source.** `cargo build --release -p prayog-mcp` (add `cd web && npm ci && npm run build` for the live preview), then use `target/release/prayog-mcp`.

Scenes and exports go under `PRAYOG_ROOT` (default `~/Prayog` for an installed binary, the checkout when run from one).

## Run

```
./scripts/build-wasm.sh && cd web && npm install && npm run dev
```

Needs Rust with the `wasm32-unknown-unknown` target and `wasm-pack` (or `wasm-bindgen-cli`), plus Node. `npm run build` type-checks and builds the app; `npm test` runs vitest.

### Live preview

In an MCP session, enable `output`, run `cd web && npm run build` once, then call `open_preview`. A browser tab opens at `http://127.0.0.1:<port>/?live=1` and redraws after every edit, undo or redo.
`preview_status` shows the URL and connected tabs. Set `PRAYOG_PREVIEW_PORT` to fix the port. The tab is read-only and never touches the editor autosave.

## Check

```
cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs && (cd web && npm install && npm run build)
```

## Status

MCP-first launch: M1-M4 done, M5 done except the equation step morph, M6 (packaging) not started. Live preview, native MP4 export and TeX math are built. Curriculum eval: 32 of 32 topics pass, average visual score 3.31 of 5 (target 4); see [projects/maths/curriculum-v2/SCORECARD.md](projects/maths/curriculum-v2/SCORECARD.md).

## Driving Prayog from an LLM (MCP)

`crates/prayog-mcp` is a local stdio MCP server over the same Rust core (`crates/prayog-raster` rasterises display lists to PNG with tiny-skia and a bundled DejaVu Sans). An LLM can author a scene, validate it, CAS-check the math and look at rendered frames, with no server.

Setup (Claude Code): the repo's `.mcp.json` already registers it (`cargo run -q --release -p prayog-mcp`). Or build once with `cargo build --release -p prayog-mcp` and point any MCP client at `target/release/prayog-mcp`. Set `PRAYOG_ROOT` if the client does not start in the repo.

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

The server also exposes the tool layer (`crates/prayog-tools`): 189 tools (checked by the registry test in `crates/prayog-tools/tests/tools.rs`), 25 of them physics tools. Only `core` is listed at start; `toolsets_enable([...])` adds more and sends `tools/list_changed` (or start with `--all`). Run `toolsets_list` for the current toolsets and counts. They include core, object, style, number, shape, text, layout, group, anim, timeline, graph, math, geometry, recipes (topic recipes), lesson (3: `lesson_storyboard`, `lesson_autofix`, `lesson_retime`), output (4: `export_png`, `export_contact_sheet`, `export_vtt`, `export_video`).

```
toolsets_enable({"names":["shape","text","anim","timeline","graph","layout","number","recipes","lesson","output"]})
lesson_storyboard({"title":"What is a derivative?","beats":[{"caption":"The slope of a curve","recipe":{"name":"derivative_slope"}},{"caption":"Zooming in on a limit","recipe":{"name":"limit_approach"}}]})
lesson_autofix({})            // then lint_scene: clean
export_video({"preset":"720p","fps":30})   // exports/<title>.mp4, native H.264, no ffmpeg
export_video({"format":"gif","width":640,"fps":15,"from":2,"to":7})   // exports/<title>.gif, global palette, static holds merged
export_vtt({}) ; export_contact_sheet({"frames":12,"path":"exports/img/my-lesson.png"})
```


## Voice-over (narration)

`narrate` speaks each beat's caption (TeX between `$...$` becomes words: `\frac{a}{b}` is "a over b", `x^2` "x squared", `\pi` "pi", `=` "equals") or the beat's optional `narration` text, writes `exports/<title>.wav`, and lengthens any beat shorter than its audio, so a lesson never cuts the voice (`lesson_retime` respects it too). Then `export_video` with `narration: true` writes the MP4 natively and, when `ffmpeg` is on PATH, muxes the audio in as AAC; without ffmpeg you get `video.mp4`, `video.wav` and `video.vtt` side by side. The interactive player plays `<scene>.wav` next to the scene JSON (or `?narration=<url>`) in sync with play, pause, seek and beat jumps.

Backends: `auto` (macOS `say`, else `espeak-ng`; if neither exists it errors with an install hint), `say`, `espeak-ng`, and the cloud backends `openai` and `elevenlabs`. `tone` makes silent audio of a length that follows the text, for tests.

**Privacy.** Speech is made on your machine by default. The cloud backends are never chosen by `auto`: they run only when you pass `backend: "openai"` or `"elevenlabs"` and `OPENAI_API_KEY` / `ELEVENLABS_API_KEY` is set in the environment. Only then is the narration text sent to that service (through `curl`; the key is not put on a command line). Without the key nothing leaves your machine.

## Layout

- `crates/prayog-core`: IR, tiny CAS (parse, eval, derivative), motion, display list. No wasm deps.
- `crates/prayog-tools`: the tool layer (registry, session with undo, toolsets, lint, autofix, recipes, lesson and output tools, physics tools).
- `crates/prayog-typeset`: TeX-subset math typesetting (OpenType MATH layout to glyph paths).
- `crates/prayog-raster`: native-only DisplayList to PNG.
- `crates/prayog-mcp`: the MCP server binary (stdio, live preview, native MP4 export).
- `crates/prayog-wasm`: wasm-bindgen wrapper (`Engine`).
- `web/`: Vite + TypeScript + SolidJS player; the side panel edits the scene JSON live.
- `scripts/`: wasm build, Node smoke tests, tool-compose scripts.
- `projects/`: lessons built through MCP, with per-lesson `GAPS.md` and the curriculum scorecards.

Display lists cross the wasm boundary as JSON for now; a binary path is future work.

License: Apache-2.0.

## Fonts and licences

Prayog bundles STIX Two Math (subset, SIL Open Font License 1.1) and DejaVu Sans (Bitstream Vera / Arev licence). The full notices are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md), which also ships in the release archives, the `.mcpb` bundle, the npm package and the web app.
