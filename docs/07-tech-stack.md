# 07 - Tech Stack

Guiding rules: small download, low compute, one core codebase that later runs natively. Architecture context is in [02-architecture](02-architecture.md). Choices are settled in [10-decisions](10-decisions.md).

## 1. Choices by layer

| Layer | Choice | Why | Rejected (one-line reason) |
|---|---|---|---|
| Core + Motion | Rust compiled to WebAssembly, Rust-first (D2) | Fast, small, deterministic; same code runs natively on desktop/mobile later | Python/Manim server: heavy, slow, minutes per render. Pyodide + SymPy: 10+ MB download (maybe an optional lazy plugin later). TypeScript-only or a TypeScript prototype first: throwaway work, different float behaviour, no native reuse |
| Geometry | `kurbo` | Mature Bezier math | Hand-rolled: slow to get right |
| Tessellation / GPU 2D | `lyon`, or `vello` on WebGPU | Lyon is small and works on WebGL2; vello is GPU-native | Skia/CanvasKit: about 6-7 MB WASM |
| IR serialisation | `serde` (JSON) | Standard, versionable, small | Protobuf: less hand-readable; JSON is fine at 5-50 KB |
| CAS | Small hand-written Rust CAS (parse, simplify, differentiate, evaluate) | Tiny, no heavy deps, full control | SymPy: too big. Full CAS engine in WASM: size and complexity |
| Math typesetting | Own Rust layout over the OpenType MATH table (`ttf-parser`), OFL font (STIX Two Math or New Computer Modern Math), glyphs to cached vector paths (D1) | Every glyph knows its expression-tree node (needed for AST-diff morphing); about 100 KB of code; one code path for web and native | Real LaTeX: huge and server-bound. MathJax: about 1 MB, DOM-based, output must be reverse-mapped to the tree. KaTeX: used only as a visual reference in golden tests, never shipped. Typst in WASM: several MB |
| Renderer | WebGPU, WebGL2 fallback, Canvas2D last resort | Best speed with full coverage | WebGL2 only: leaves WebGPU gains unused. SVG/DOM: slow with many animated paths |
| Export | WebCodecs `VideoEncoder` + `mp4-muxer`, in workers | Hardware encoding, no server | ffmpeg.wasm as default: about 25 MB and slow |
| Export fallback | `MediaRecorder` to WebM; small GIF encoder | Works where WebCodecs does not | Server-side render: costs money and defeats the design |
| UI | TypeScript + SolidJS + Vite (D3) | About 7 KB runtime; fine-grained reactivity suits a timeline where one track changes at 60 fps | Svelte: would also work, not worth a bake-off. React with heavy libs: bigger bundle and more re-render cost |
| DSL editor | CodeMirror 6 + Lezer grammar | Light, extensible, highlight and autocomplete | Monaco: about 2+ MB and hard to trim |
| Desktop (later) | Tauri 2 | System webview, about 5-10 MB; also targets iOS/Android | Electron: 100+ MB per app |
| Native GPU (later) | `wgpu` reusing the Rust renderer | One renderer codebase | Separate native renderers per platform: duplicate work |
| TTS | `VoiceProvider` adapter returning audio plus word timestamps: Web Speech API for preview, Azure AI Speech for export, Kokoro in-browser on WebGPU later (D5) | Free preview, quality export with word-boundary events | Bundling a local TTS model up front: big download (Kokoro is fetched only on request, Phase 4) |
| LLM | Claude API (Sonnet, Haiku, optional Opus) | Structured outputs, prompt caching, strong at math | Self-hosted models: ops cost and lower quality for now |
| Offline AI (Phase 4, D12) | Deterministic edits need no model; WebLLM small model may rephrase narration | No server for tiny edits | Full offline generation: model too large; new lessons need the network |

## 2. Backend (thin)

The backend exists only to protect keys and store lessons. Nothing renders on the server.

| Part | Choice | Role |
|---|---|---|
| Edge functions | Cloudflare Workers (or equivalent) | LLM proxy, auth checks, rate limiting, streaming relay |
| Object store | R2 or S3 | Lesson IR JSON, templates, thumbnails |
| Database | D1 or Postgres | Users, library, share links, template metadata and embeddings |
| Cache | Topic hash to lesson id | Reuse an existing lesson for the same topic |

Rejected: a long-running app server (more ops and cost than needed), and per-user GPU workers (not needed since rendering is client-side).

Server cost per generated lesson is LLM tokens only ([06-ai-pipeline](06-ai-pipeline.md)).

## 3. Bundle-size budget

Target: **under 1.5 MB gzipped** for the initial download. Everything else loads lazily.

| Piece | Budget (gzipped) |
|---|---|
| Rust core + Motion + CAS (WASM, `opt-level=z`, `wasm-opt`) | 450 KB |
| Tessellation + renderer glue (lyon, WebGL2/WebGPU code) | 250 KB |
| Math layout engine (own Rust subset, D1; font lazy-loaded) | 250 KB (spike 1 checks; see [09](09-risks-and-open-questions.md)) |
| UI (Solid + app code) | 150 KB |
| CodeMirror 6 + Lezer grammar | 200 KB |
| Player, CSS, misc | 50 KB |
| Headroom | 150 KB |
| **Total** | **1.5 MB** |

Lazy-loaded after first paint, not counted: math fonts (subset), export workers and mp4-muxer (loaded on first export), editor (loaded only on edit view; viewers get the player only), optional advanced CAS plugin.

The share-link **viewer** target is much smaller: player + core + renderer, about 0.8 MB, because it needs no editor.

Controls: size check in CI that fails the build on over-budget; `twiggy` for WASM size diffs; avoid `serde_json` features and panics with formatting that bloat WASM.

## 4. Build and tooling

- Cargo workspace: `core`, `motion`, `render`, `cas`, `wasm-bindings`.
- `wasm-bindgen` plus `wasm-opt` in the build.
- Vite for the web app; Vitest for UI tests; `cargo test` for core.
- GitHub Actions: tests, golden frames, size budget, benchmark.

See [08-roadmap](08-roadmap.md) for when each piece is introduced.
