# Prayog

[![CI](https://github.com/OneWeekendAI/prayog/actions/workflows/ci.yml/badge.svg)](https://github.com/OneWeekendAI/prayog/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/prayog-mcp.svg)](https://crates.io/crates/prayog-mcp)
[![npm](https://img.shields.io/npm/v/@prayog/mcp.svg)](https://www.npmjs.com/package/@prayog/mcp)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

**Prayog turns a chat with your AI assistant into an animated maths, physics or chemistry explainer video.** It is an open-source engine: you (or an LLM) describe a scene as JSON, and a deterministic Rust engine renders it to frames, MP4 or GIF. It runs locally, with no server and no account.

Website: **https://prayog.meetdev.in** (Prayog is Hindi for "experiment".)

[![A Kepler orbit with equal-area sectors](site/media/orbit-kepler.jpg)](https://prayog.meetdev.in)

Frames from scenes made with Prayog: a Kepler orbit, a Fourier series and a Taylor polynomial. Moving versions are on the [website](https://prayog.meetdev.in).

| | | |
|---|---|---|
| ![Fourier series](site/media/fourier-sum.jpg) | ![Taylor polynomials hugging sin x](site/media/taylor-graph.jpg) | ![Two waves and their sum](site/media/waves-superpose.jpg) |

## Quick start

Prayog is an MCP server. Add it to your assistant and ask for a lesson ("make a 60 second explainer on the derivative"). Pick one install route.

**npx (any MCP client; needs Node 18+).** The launcher downloads the matching release binary on first run, checks its SHA-256 and caches it in `~/.cache/prayog-mcp`.

- Claude Code: `claude mcp add prayog -- npx -y @prayog/mcp`
- Claude Desktop, Cursor and other clients: add this to the client's MCP config (for Claude Desktop, `claude_desktop_config.json`), then restart it.

```json
{ "mcpServers": { "prayog": { "command": "npx", "args": ["-y", "@prayog/mcp"] } } }
```

**Claude Desktop extension (.mcpb).** When a release has `prayog-mcp-<version>-<platform>-<arch>.mcpb` files attached, download the one for your machine and open it (or drag it into Claude Desktop, Settings, Extensions). It asks for a workspace folder (default `~/Prayog`) and optional OpenAI / ElevenLabs keys for cloud narration.

**Direct download.** Each [GitHub release](https://github.com/OneWeekendAI/prayog/releases/latest) has `prayog-mcp-<target>.tar.gz` (`.zip` on Windows) for macOS (arm64, x64), Linux (x64, arm64) and Windows (x64), each with a `.sha256`. Unpack it, keep the `web/` folder next to the binary (the live preview and editor serve it), and point your client at the `prayog-mcp` path. macOS binaries are signed with a Developer ID and notarized by Apple.

**cargo.** `cargo install prayog-mcp` installs the server. It does not include the web app, so the live preview and the editor need the `web/` build (see [Building from source](#building-from-source)) and `PRAYOG_WEB_DIST` pointing at its `dist` folder.

**Standalone editor (no AI client).** `prayog-mcp editor` starts the full browser editor from the binary on `127.0.0.1` and opens it (`--port N` fixes the port, `--no-open` skips the browser). It edits scenes and exports MP4 or GIF with the same native exporter the MCP tools use.

Scenes and exports are saved under `PRAYOG_ROOT` (default `~/Prayog` for an installed binary, the checkout when run from one).

## What you can make

- **Maths (available).** Equations with TeX typesetting and step-by-step checks by a built-in CAS, function graphs, tangents, areas and Riemann sums, geometry constructions, number lines, vectors, transformations, topic recipes and lessons with narration. The tool families:
  - *Charts and statistics:* `chart` (bar, histogram, pie, box, dot, error bars), `scatter_fit` (least squares, residuals), `distribution` (normal, binomial).
  - *Linear algebra:* `matrix_grid`, `matrix_row_op` (animated row operations), `grid_transform` (linear maps, determinant as area).
  - *Fields and ODEs:* `vector_field`, `phase_portrait`, `graph_slope_field`, `sequence` (staircase, cobweb, partial sums).
  - *Algebra and functions:* `inequality_region`, `conic`, `function_map` (composition, inverse), `algebra_tiles`.
  - *Complex, sets, discrete:* `argand`, `venn`, `network` (graphs, Dijkstra, MST), `number_theory`, `combinatorics`, `algo_trace`.
  - *3D:* `world3d`, `solid3d`, `surface3d`, `revolve3d`, `vector3d`, `net3d`, `double_integral3d` (projected to 2D objects, so they play in the editor and export like any scene).
  Sample lessons live in `projects/maths/`.
- **Physics.** A general fixed-step solver (`phys_solve`: damped and driven springs, double pendulum, coupled masses, drag, or your own bodies and force formulas) among 67 `phys_*` tools that cover the school and first-year syllabus: mechanics (projectile, free fall, kinematics, SHM, pendulum, free-body diagrams, energy, work, pulleys, collisions, centre of mass, circular and rotational motion, angular momentum, orbits, relative motion), fluids and Bernoulli, heat, kinetic theory, entropy and heat engines, waves, sound, beats and wave optics, rays, lenses, prisms and polarisation, electrostatics, Gauss's law, capacitors, circuits, RL and LC, induction, magnetic fields and Biot-Savart, AC circuits, electromagnetic waves, semiconductors and logic gates, special relativity, the photoelectric effect, Bohr, de Broglie, uncertainty and nuclear decay, and astronomy, plus 12 physics recipes. Sample scenes are in `projects/physics/`.
- **2.5D look.** Shapes can carry a depth look (shadow, extrusion, gradient, rounded corners; presets `flat`, `soft`, `raised`, `extruded`, `glass`). It is the default for the physics and maths tool groups (a few are skipped: `rearrange`, `math_check_steps`, `math_table_of_values`, `recipe_linear_equation`, and `geo_*` on a bare canvas). Pass `style: "flat"` to get the old flat look.
- **Chemistry.** 19 `chem_*` tools with checked data (118 elements, standard potentials, phase data) cover the school and first-year syllabus: the periodic table and trends, electron configurations and orbitals, atomic and molecular structure (Lewis, VSEPR, hybridisation, polarity, bonding types, intermolecular forces), crystal lattices, stoichiometry, energy profiles and Hess cycles, equilibrium, kinetics, acids, bases and titrations, solutions, electrochemistry, phase diagrams, spectra (emission, IR, mass, NMR), isomerism, functional groups and naming, and reaction mechanisms with curved arrows. Formulas are typeset with `\ce{..}`.

Export is native: MP4 (H.264, no ffmpeg needed), GIF, PNG frames, contact sheets and WebVTT captions.

## How it works

`frame(scene, t)` is a pure function of the scene and a time, so the same scene renders identically in the browser (as WASM) and natively (in the MCP server and exporter).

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
        MCP["prayog-mcp<br/>stdio MCP server, 299 tools"]
        RASTER["prayog-raster<br/>display list → PNG (tiny-skia)"]
        MCP --> RASTER
    end

    LLM(["LLM / Claude Code"]) <-->|validate · cas · render_frame ·<br/>contact sheet · scene_save| MCP
    Core --> WASM
    Core --> MCP
    MCP -->|scene_save as_sample| SCENES
    USER(["User"]) <--> EDITOR
```

An LLM authors scenes through the MCP tools (there is no separate generation step), and a person can edit the same scenes in the editor.

## Driving Prayog from an LLM (MCP)

`prayog-mcp` is a local stdio MCP server. An LLM can author a scene with small editing tools, validate and lint it, check the algebra with the CAS, look at rendered frames and contact sheets, and export video.

Only the `core` toolset (21 tools) is listed at start. `toolsets_enable({"names": [...]})` adds more and sends `tools/list_changed`, or start the server with `--all`. In total there are 299 tools (checked by the registry test in `crates/prayog-tools/tests/tools.rs`); run `toolsets_list` for the current toolsets and counts. They include core, object, style, number, shape, text, layout, group, anim, timeline, graph, geometry, linear, primitives, math, check, icon, recipes, physics, physics recipes, lesson (3: `lesson_storyboard`, `lesson_autofix`, `lesson_retime`) and output (`open_preview`, `preview_status`, `export_png`, `export_contact_sheet`, `export_vtt`, `export_video`, `narrate`, `narration_set`).

Every tool that takes `scene_json` also accepts `scene_name` (a file in `web/src/scenes`). `node scripts/mcp-smoke.mjs` smoke-tests a release build.

```
toolsets_enable({"names":["shape","text","anim","timeline","graph","layout","number","recipes","lesson","output"]})
lesson_storyboard({"title":"What is a derivative?","beats":[{"caption":"The slope of a curve","recipe":{"name":"derivative_slope"}},{"caption":"Zooming in on a limit","recipe":{"name":"limit_approach"}}]})
lesson_autofix({})            // then lint_scene: clean
export_video({"preset":"720p","fps":30})   // exports/<title>.mp4, native H.264, no ffmpeg
export_video({"format":"gif","width":640,"fps":15,"from":2,"to":7})   // exports/<title>.gif
export_vtt({}) ; export_contact_sheet({"frames":12,"path":"exports/img/my-lesson.png"})
```

### Watch it live

Ask your assistant to "open the live preview" (or just "let me watch it live in the browser"). It enables the `output` toolset and calls `open_preview` once; a browser tab opens and redraws itself after every edit, undo or redo, so you watch the scene take shape. It is served on `127.0.0.1` only (nothing leaves your machine) and is read-only. No dev server is needed: `npm run dev` is a contributor tool, not the live preview.

### Live preview

In an MCP session, enable `output`, make sure the web app is built (the release archives and `.mcpb` already include it), then call `open_preview`. A browser tab opens at `http://127.0.0.1:<port>/?live=1` and redraws after every edit, undo or redo. `preview_status` shows the URL and connected tabs. Set `PRAYOG_PREVIEW_PORT` to fix the port. The tab is read-only and never touches the editor autosave.

## Voice-over (narration)

`narrate` speaks each beat's caption (TeX between `$...$` becomes words: `\frac{a}{b}` is "a over b", `x^2` "x squared", `\pi` "pi", `=` "equals") or the beat's optional `narration` text, writes `exports/<title>.wav`, and lengthens any beat shorter than its audio, so a lesson never cuts the voice (`lesson_retime` respects it too). Then `export_video` with `narration: true` writes the MP4 natively and, when `ffmpeg` is on PATH, muxes the audio in as AAC; without ffmpeg you get `video.mp4`, `video.wav` and `video.vtt` side by side. The interactive player plays `<scene>.wav` next to the scene JSON (or `?narration=<url>`) in sync with play, pause, seek and beat jumps.

Backends: `auto` (macOS `say`, else `espeak-ng`; if neither exists it errors with an install hint), `say`, `espeak-ng`, and the cloud backends `openai` and `elevenlabs`. `tone` makes silent audio of a length that follows the text, for tests.

**Privacy.** Speech is made on your machine by default. The cloud backends are never chosen by `auto`: they run only when you pass `backend: "openai"` or `"elevenlabs"` and `OPENAI_API_KEY` / `ELEVENLABS_API_KEY` is set in the environment. Only then is the narration text sent to that service (through `curl`; the key is not put on a command line). Without the key nothing leaves your machine.

## Building from source

Needs Rust (the toolchain is pinned in `rust-toolchain.toml`), Node 18+, the `wasm32-unknown-unknown` target and `wasm-pack` (or `wasm-bindgen-cli`).

```sh
scripts/clean.sh                  # clear old build output first
cargo build --release -p prayog-mcp
scripts/build-wasm.sh             # builds prayog-wasm into web/src/wasm
cd web && npm ci && npm run dev   # contributors only: the editor with hot reload (NOT the live preview)
cd web && npm run build           # type-check and build web/dist (used by the preview and `prayog-mcp editor`)
```

Check everything: `cargo test --workspace && scripts/build-wasm.sh && node scripts/smoke.mjs && (cd web && npm ci && npm run build && npx vitest run)`. The repo's `.mcp.json` registers the server for Claude Code when working in a checkout.

## Layout

- `crates/prayog-core`: IR, tiny CAS (parse, eval, derivative), motion, display list. No wasm deps.
- `crates/prayog-tools`: the tool layer (registry, session with undo, toolsets, lint, autofix, recipes, lesson and output tools, physics tools).
- `crates/prayog-typeset`: TeX-subset math typesetting (OpenType MATH layout to glyph paths).
- `crates/prayog-icons`: SVG to icon path data.
- `crates/prayog-raster`: native-only DisplayList to PNG.
- `crates/prayog-mcp`: the MCP server binary (stdio, live preview, standalone editor, native MP4 export).
- `crates/prayog-wasm`: wasm-bindgen wrapper (`Engine`).
- `web/`: Vite + TypeScript + SolidJS editor and player.
- `scripts/`: wasm build, version sync, Node smoke tests.
- `projects/`: lessons built through MCP, with per-lesson `GAPS.md` and the curriculum scorecards.
- `site/`: the source of the [website](https://prayog.meetdev.in).

All seven crates are on [crates.io](https://crates.io/crates/prayog-mcp) at the same version.

## Contributing, changelog, licence

See [CONTRIBUTING.md](CONTRIBUTING.md), [CHANGELOG.md](CHANGELOG.md) and [RELEASING.md](RELEASING.md). Prayog is licensed under [Apache-2.0](LICENSE).

## Fonts and licences

Prayog bundles STIX Two Math (subset, SIL Open Font License 1.1) and DejaVu Sans (Bitstream Vera / Arev licence). The full notices are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md), which also ships in the release archives, the `.mcpb` bundle, the npm package and the web app.
