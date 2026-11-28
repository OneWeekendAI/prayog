# 01 Vision

> Working name: Prayog (placeholder).

## The problem

Good math explainer videos exist, but making one is slow and skilled work. The best-known tool, Manim, asks an author (or an LLM) to write Python. That path has real costs:

- It needs a server with Python, LaTeX and ffmpeg.
- A render takes minutes.
- Running LLM-written code is unsafe, and the code is brittle: small mistakes crash the render.
- The result is a fixed MP4. It cannot be edited, re-themed, translated or explored.
- Nothing checks the math. A hallucinated algebra step ends up in the video.

Students and teachers who want "show me why" for an arbitrary topic have no fast, cheap, trustworthy option.

## Who it is for

| Audience | What they want |
|---|---|
| Students | A visual explanation of a topic they are stuck on, now, on a phone. |
| Teachers | A short clip for class, with edits (slower, different colors, their language). |
| Creators | A fast first draft they can polish by chat, DSL or timeline. |
| Learners who like to poke | Pause, drag a slider, see the curve change. |

## Principles

1. **Lightweight.** Runs in a browser on a mid-range laptop or phone. Small download, low compute, no server render.
2. **Video-as-data.** The lesson is a typed scene graph (the IR), not pixels. Everything else (theme, language, resolution, interactivity, accessibility) follows from this.
3. **Correctness.** Math objects keep their meaning. Algebra is verified by a built-in CAS. Layout is checked geometrically. An LLM suggests; the machine checks.
4. **Editable.** Output is a short, readable DSL. People can change it by hand, by chat ("slow down step 3") or on a timeline. Many edits need no LLM at all.

Supporting rules:

- **LLM only at authoring time.** Playback and export cost zero server compute.
- **Pure-time rendering.** `frame(t) = f(IR, t)`. No hidden state.
- **One core.** The same Rust code runs in the browser now and natively later.

## Non-goals for v0

- 3D surfaces and solids. The IR is designed so a 3D node type can be added later, but v0 is 2D only.
- Native desktop and mobile apps. (The MCP-first pivot, see [11](11-mcp-first-launch.md), already ships a native MCP binary and MP4 export.) Web first; Tauri and wgpu come in Phase 4.
- Offline generation with a local model.
- Heavy CAS features (Pyodide + SymPy). Possible later as a lazy-loaded plugin.
- Vision-model layout review. Optional later.
- A general-purpose video editor. We edit math scenes, not footage.
- Accounts, gallery and monetisation (Phase 3 and beyond).
- Public naming and launch pricing. Direction is set in [10-decisions](10-decisions.md) (D6-D8).

## Performance budgets

These are targets. Each one should become an automated benchmark.

| Area | Budget |
|---|---|
| Initial download | < 1.5 MB gzipped (WASM core + UI); math font loaded lazily |
| Playback, desktop | 60 fps at 1080p on an integrated GPU |
| Playback, phone | 30 fps on a mid-range phone |
| Lesson file | < 50 KB typical |
| Topic to first preview | < 20 s total; first beat visible in < 5 s because beats render as they arrive |
| Export | 60 s of 1080p video in < 60 s on a laptop, in the browser |
| Server cost per lesson | LLM tokens only; zero render cost |

## What success looks like

A student types a topic, sees the first beat within five seconds, scrubs freely through a narrated, correct animation, changes a color by a chat message, and shares a link that costs the server nothing to play.
