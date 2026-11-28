# Prayog: Math Animation Platform

> Working name: Prayog (codename). The public name is picked before Phase 3 ([D8](10-decisions.md)).

## Vision in three sentences

Anyone types a math topic, such as "why the derivative of sin is cos" or "Pythagoras proof", and gets an animated explainer video in seconds. The video is not pixels. It is a small, typed scene description (about 5-50 KB of JSON) that plays on the viewer's own device. An AI writes the lesson once, a built-in math checker verifies it, and from then on playback, sharing and export cost no server compute.

## The three layers

| Layer | Nickname | Job |
|---|---|---|
| 1. Engine | **Core** | Topic to lesson plan to Scene Script. Owns math correctness (compiler, validator, CAS, layout solver). |
| 2. Animation engine | **Motion** | Scene Script (as IR) to a timeline of keyframed math objects. Answers "what does frame t look like?" |
| 3. Animation / UI | **Stage** | Renders frames, player, editor, export. |

## Data flow

```mermaid
flowchart LR
  P[Prompt] --> AI[AI Planner]
  AI --> DSL[Scene DSL text]
  DSL --> C[Compiler and validator]
  C -->|errors| AI
  C --> IR[Scene IR typed JSON graph]
  IR --> M["Motion: frame(t) pure function"]
  M --> R[Renderer GPU]
  R --> PL[Player]
  R --> EX[MP4 export]
```

Core covers Prompt through IR. Motion is the pure function. Stage is the renderer, player and export.

## What makes it novel

- **AI writes a small declarative DSL, never code.** Output is grammar-constrained, so it always parses, is safe, tiny and hand-editable.
- **The video is the IR.** A lesson is data rendered on the viewer's device. Sharing is a link. It is resolution independent, re-themable, translatable, interactive and accessible.
- **Pure-time rendering.** `frame(t) = f(IR, t)` with no hidden state gives instant scrubbing and parallel export.
- **Math-aware objects.** Graphs know `y = f(x)`. Equations are expression trees. This enables AST-diff equation morphing and live parameter animation.
- **CAS verification gate.** Every algebra step the LLM writes is checked by a tiny built-in CAS before it reaches the viewer.
- **Geometric layout solver instead of a vision model.** Bounding boxes plus a constraint solver run in milliseconds with no GPU.
- **Narration drives timing.** TTS word timestamps set animation durations; captions come for free.
- **LLM only at authoring time.** Playback costs nothing on the server.
- **No LaTeX install.** Math is typeset by our own Rust layout engine, driven by the OpenType MATH table, converted to cached vector paths.

## Document index

| Doc | Contents |
|---|---|
| [01-vision.md](01-vision.md) | Problem, audience, principles, non-goals, performance budgets |
| [02-architecture.md](02-architecture.md) | Core / Motion / Stage, modules, diagrams, web now and native later |
| [03-scene-dsl-and-ir.md](03-scene-dsl-and-ir.md) | DSL grammar, example, IR JSON, primitive and animation catalog, versioning |
| [04-animation-engine.md](04-animation-engine.md) | Motion: timeline, keyframes, easing, AST-diff morphing |
| [05-rendering-and-export.md](05-rendering-and-export.md) | Renderers, typesetting, player, MP4/WebM/GIF export |
| [06-ai-pipeline.md](06-ai-pipeline.md) | Planner, DSL generation, verification, repair loop, templates |
| [07-tech-stack.md](07-tech-stack.md) | Recommended stack and rejected alternatives |
| [08-roadmap.md](08-roadmap.md) | Phases 0 to 4 |
| [09-risks-and-open-questions.md](09-risks-and-open-questions.md) | Risks, mitigations, spikes; open questions now settled |
| [10-decisions.md](10-decisions.md) | Decision log D1-D12 that settles the open questions |
| [11-mcp-first-launch.md](11-mcp-first-launch.md) | MCP-first launch plan: milestones M1-M6, then drag-and-drop | 
| [12-tool-catalog.md](12-tool-catalog.md) | Tool catalog: tiers, toolsets, every tool |
| [12b-tool-tracker.md](12b-tool-tracker.md) | Tracker and handovers for the tool layer (P1-P6, M2, M3, passes) |
| [13-typeset-tracker.md](13-typeset-tracker.md) | Tracker for the Rust math typesetting (M5 T1-T3) |
| [14-eval-topics.md](14-eval-topics.md) | The 32-topic eval set, primary school to university |
| [15-physics-plan.md](15-physics-plan.md) | Physics toolset plan (branch `physics`); progress in [16-physics-tracker.md](16-physics-tracker.md) |
| [16-physics-tracker.md](16-physics-tracker.md) | Physics tracker (phases and handovers) |
| [17-physics-eval-topics.md](17-physics-eval-topics.md) | Physics eval topics |
| [review/](review/TRACKER.md) | Math code and docs reviews ([docs](review/math-docs-review.md), [code](review/math-code-review.md)) and the fix tracker |
