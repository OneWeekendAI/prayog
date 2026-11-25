# 02 Architecture

> Working name: Lemma (codename, D8 in [10-decisions](10-decisions.md)).

## Overview

Three layers, one data contract between them. The Scene IR (typed JSON) is the boundary between "deciding what to show" and "drawing it".

```mermaid
flowchart TB
  subgraph Core["Layer 1: Core (the brain)"]
    PL[Lesson planner] --> GEN[DSL generator]
    GEN --> CMP[Parser and compiler]
    CMP --> VAL[Validator: types, CAS, layout]
    VAL -->|errors| GEN
  end
  subgraph Motion["Layer 2: Motion"]
    TL[Timeline builder] --> EV["Evaluator: frame(t)"]
  end
  subgraph Stage["Layer 3: Stage"]
    RN[Renderer] --> PLY[Player]
    RN --> EXP[Exporter]
    ED[Editor and chat] --> GEN
  end
  VAL -->|Scene IR| TL
  EV -->|draw list| RN
```

## Layer 1: Core

**Responsibility:** turn a topic into a correct Scene Script, then into a validated IR. Core owns math correctness.

| Module | Role |
|---|---|
| `planner` | Topic to lesson plan (goal, prerequisites, 4-8 beats). Calls the LLM. |
| `generator` | Beat to Scene DSL with narration, using only the primitive library. Calls the LLM. |
| `dsl` | Lexer, parser, formatter for the DSL. Converts JSON AST to DSL text and back, losslessly (D4). |
| `compiler` | DSL to IR; resolves names, checks types. |
| `cas` | Small hand-written CAS: parse, simplify, differentiate, evaluate. |
| `verify` | Checks each algebra step (`simplify(lhs_i - lhs_{i+1}) == 0` or random-point numeric checks). |
| `layout` | Bounding boxes plus a Cassowary-style constraint solver for overlap and off-screen checks. |
| `repair` | Sends errors back to a cheap model, up to N tries. |
| `templates` | Stores and retrieves reusable lessons as few-shot examples. |

**Boundary:** Core never draws and never evaluates time. Its only output is IR (and diagnostics). The LLM-facing parts (`planner`, `generator`, `repair`) live behind a thin network adapter; the rest is pure Rust.

## Layer 2: Motion

**Responsibility:** answer "what does frame t look like?" as a pure function of IR and time.

| Module | Role |
|---|---|
| `timeline` | Resolves beats, groups (sequence, parallel, stagger) and narration timings into absolute start and end times. |
| `keyframes` | Tracks per property, with easing curves. |
| `eval` | `frame(IR, t)` returns a resolved scene state. No hidden state, so random access and scrubbing are free. |
| `params` | Value trackers and parameter tweens; recomputes graphs when `a` in `y = a*sin(x)` changes. |
| `morph` | AST-diff for equation steps: match sub-terms, move matches, fade the rest. |
| `geom` | Bezier geometry (`kurbo`), stroke trimming for Create and Write. |

**Boundary:** Motion reads IR and a time value. It outputs a draw list (paths, glyph paths, colors, transforms). It knows nothing about GPUs, the DOM or the network.

## Layer 3: Stage

**Responsibility:** everything the user sees and touches.

| Module | Role |
|---|---|
| `render` | Draw list to pixels. WebGPU, WebGL2 fallback, Canvas2D last resort. |
| `typeset` | Own Rust math layout (OpenType MATH table via `ttf-parser`, D1) to vector glyph paths tagged with expression-tree node ids, cached. Lazy-loaded OFL math font. |
| `player` | Play, pause, scrub, speed, captions, theme switch. |
| `editor` | CodeMirror 6 with a Lezer grammar for the DSL, plus timeline view and chat panel. |
| `export` | WebCodecs `VideoEncoder` plus an MP4 muxer; WebM and GIF options; parallel frame ranges in Web Workers. |
| `tts` | `VoiceProvider` adapter (D5): Web Speech API for preview, Azure AI Speech for export, in-browser Kokoro later (Phase 4). |
| `api-client` | Talks to the thin backend. |

**Boundary:** Stage may hold UI state, but never scene state. To change the scene it edits the DSL or IR and lets Motion re-evaluate.

## Backend (thin)

Serverless edge functions act as an LLM proxy with auth and rate limiting. Lesson JSON lives in an object store; users and library in a small SQL database. An optional cache maps a topic to an existing lesson. Playback of a shared link only fetches a static JSON file.

## Same Rust core, web now, native later

```mermaid
flowchart LR
  RUST["Rust crates: core, motion, geom, cas"]
  RUST -->|wasm32 + wasm-bindgen| WEB[Web app: TypeScript + SolidJS]
  RUST -->|native build| TAURI[Tauri 2 desktop and mobile]
  WEB --> WGPU1[WebGPU / WebGL2 / Canvas2D]
  TAURI --> WGPU2[wgpu native renderer]
```

- Core and Motion are pure Rust with no platform dependencies, so they compile to WebAssembly today and to native targets later without changes.
- The renderer sits behind a small trait that takes a draw list. Today the implementation is a TypeScript/WebGL layer (or `vello`/`lyon` in WASM). Later a native `wgpu` implementation reuses the same draw list.
- The Tauri 2 shell loads the same web UI in the system webview (about 5-10 MB app) and can call the native Rust directly.
- Rust-first (D2): Core and Motion are written in Rust from day one, with no TypeScript prototype. The IR JSON schema and golden-frame tests are the contract ([10-decisions](10-decisions.md)). The UI stays TypeScript with SolidJS (D3).

## Data contracts

| Boundary | Format |
|---|---|
| LLM to Core | JSON matching the DSL's AST schema (structured output); printed as DSL text for humans |
| Core to Motion | Scene IR JSON (see [03-scene-dsl-and-ir.md](03-scene-dsl-and-ir.md)) |
| Motion to Stage | Draw list (in-memory, per frame) |
| Stage to Core | DSL edits and chat requests |

## Design rules

1. Everything between layers is data, never callbacks into hidden state.
2. `frame(t)` is pure; caches are allowed but must never change results.
3. Every layer can be tested alone: Core with DSL fixtures, Motion with golden-frame snapshots, Stage with screenshot tests.
