# 08 - Roadmap

> **Status (2026-11-27).** The launch path is now MCP-first ([11](11-mcp-first-launch.md)), which superseded the original Phases 0-2 below. Phase 0 is mostly built (Rust core, IR, easing and keyframes, `frame(t)`, Canvas2D renderer, player, sample scenes). Not built: WebGL2/lyon renderer (dropped, Canvas2D and a native tiny-skia rasteriser are used), golden-frame harness for the samples, 60 fps benchmark, CI. Phase 1: the editor, own Rust math layout and MP4 export (native, not WebCodecs) are built; the DSL and CodeMirror editor are not (MCP tools replaced them for v1), and the AST-diff equation morph is not done. Phase 2 (in-app AI) is deferred to "Phase B" in doc 11. Phases 3 and 4 not started, though a native MP4 export and a native MCP binary exist.

Five phases. Each ends with a check that can fail, so "done" is not a feeling. Durations are rough estimates. Decisions D1-D12 are in [10-decisions](10-decisions.md).

| Phase | Name | Time |
|---|---|---|
| 0 | Foundations | 2-3 weeks |
| 1 | DSL + Editor | 3-4 weeks |
| 2 | AI Engine | 3-4 weeks |
| 3 | Platform | ongoing |
| 4 | Cross-platform | later |

## Phase 0 - Foundations (2-3 weeks)

**Goal**: prove the pure-time idea end to end with the smallest possible slice.

**Deliverables**
- IR schema v0 ([03-scene-dsl-and-ir](03-scene-dsl-and-ir.md)), versioned.
- Rust Motion core with 5 primitives (Axes, FunctionGraph, Point, Line, Label) and 4 animations (Create, Fade, Tween, Move).
- WebGL2 and Canvas2D renderer ([05-rendering-and-export](05-rendering-and-export.md)).
- Player with play, pause, scrub.
- Hand-written IR sample lessons.

**Done when**
- Golden-frame snapshot tests pass for all sample lessons.
- A benchmark scene holds 60 fps at 1080p on an integrated GPU laptop.
- Scrubbing to any `t` gives the same frame as playing to it.

## Phase 1 - DSL + Editor (3-4 weeks)

**Goal**: a person can write a lesson by hand and export it.

**Deliverables**
- DSL grammar and compiler with good error messages (braces, `//` comments, `prayog 0.1` header, `at "word"` anchors; JSON AST and DSL text convert both ways, D4).
- CodeMirror 6 editor with Lezer grammar, autocomplete, live preview.
- Own Rust math layout (D1): TeX-math subset parsed into the CAS expression tree, laid out with the OpenType MATH table, glyph caching. Covers fractions, scripts, radicals, big operators, delimiters, matrices, accents, Greek and common symbols.
- AST-diff `TransformEquation` ([04-animation-engine](04-animation-engine.md)).
- Trackers and dependent objects.
- MP4 export via WebCodecs with parallel workers; WebM fallback.

**Done when**
- The "Derivative of sin" example compiles and plays from DSL text.
- Spike 1 passes: the math layout subset matches KaTeX reference renders on 50 equations (golden tests).
- The 2x+4=10 to 2x=6 equation corpus passes.
- Exporting 60 s of 1080p takes under 60 s on a laptop.
- Initial bundle is under 1.5 MB gzipped (CI check).

## Phase 2 - AI Engine (3-4 weeks)

**Goal**: topic in, verified lesson out.

**Deliverables**
- Planner and beat writer with schema-constrained output ([06-ai-pipeline](06-ai-pipeline.md)).
- Hand-written CAS verify gate and layout solver.
- Repair loop with Haiku.
- Narration timing through the `VoiceProvider` adapter (Web Speech preview, Azure AI Speech export, D5), WebVTT captions.
- Chat edits plus deterministic edits.
- Edge proxy with rate limiting.

**Done when**
- On a set of 30 benchmark topics, at least 80% produce a lesson that compiles, passes CAS and layout without human edits.
- A deliberately wrong algebra step is caught and repaired in a test.
- First beat visible in under 5 s, full lesson under 20 s.
- Per-lesson LLM cost is recorded and within target.

## Phase 3 - Platform (ongoing)

**Goal**: share and reuse.

**Deliverables**: accounts, share links (IR playback only), template library with retrieval, gallery, interactive embeds, topic-level cache. The public name is chosen before launch (D8).

**Done when**: a shared link opens and plays on a phone in under 3 s on a good connection, and templates measurably reduce repair count on the benchmark set.

## Phase 4 - Cross-platform

**Goal**: native apps from the same Rust core.

**Deliverables**: Tauri 2 desktop, `wgpu` native renderer, iOS/Android builds, offline mode (D12: deterministic edits offline, optional small local model to rephrase narration, new lessons need the network), in-browser Kokoro voice (D5).

**Done when**: the same lesson passes golden-frame tests on web and native, and the desktop app is under about 10 MB.

## First two weeks checklist

**Week 1**
- [x] Create Cargo workspace and Vite app (CI with tests and size check: not done, no `.github`)
- [ ] (not done) Run spike: WebGPU/WebGL2 path rendering of 5k Bezier segments
- [x] Write IR schema v0 with serde (JSON schema export: not checked)
- [x] Implement easing functions and keyframe track evaluation, with property tests
- [x] Implement `frame(t)` returning a draw list for Axes and FunctionGraph
- [x] Canvas2D renderer consuming the draw list (first pixels)

**Week 2**
- [x] Add Point, Line, Label and animations Create, Fade, Tween, Move
- [ ] (dropped) WebGL2 renderer with `lyon` tessellation
- [x] Player: play, pause, scrub (speed: not checked)
- [ ] (not done) Golden-frame test harness with tolerance compare
- [x] Hand-write 3 sample IR lessons (6 samples in `web/src/scenes`)
- [ ] (not done) 60 fps benchmark scene and recorded baseline
- [ ] Review phase 0 check; adjust phase 1 plan (math layout work starts in Phase 1, see D1)
