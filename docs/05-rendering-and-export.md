# 05 - Rendering and Export ("Stage")

Stage takes the draw list from Motion (see [04-animation-engine](04-animation-engine.md)) and puts pixels on screen or into a video file. Overall layout is in [02-architecture](02-architecture.md).

## 1. Renderer tiers

One renderer interface, three backends. Detect at startup, pick the best.

| Tier | API | When used | Notes |
|---|---|---|---|
| 1 | WebGPU | Chrome/Edge now, Safari and Firefox as they ship | Best for many paths; compute-based path rendering possible (vello) |
| 2 | WebGL2 | Mandatory fallback | Tessellated triangles via `lyon`; widest coverage |
| 3 | Canvas2D | Last resort | Slowest but always works; also used for tests and tiny thumbnails |

All three consume the same draw list, so output must look the same up to anti-aliasing differences. A cross-backend image test enforces this with a tolerance.

## 2. Vector path rendering

- **Input**: filled and stroked Bezier paths, glyph outlines as paths, gradients, opacity, clip rectangles.
- **WebGL2 tier**: flatten curves, tessellate fills and strokes with `lyon` in WASM, upload vertex buffers. Anti-aliasing via MSAA, or a thin feathered edge in the vertex data when MSAA is unavailable.
- **WebGPU tier**: either the same tessellation path on WebGPU, or `vello` for GPU-side path rasterisation.
- **Resolution independence**: tessellation tolerance is set in device pixels, so zooming in re-tessellates instead of blurring.
- **Static vs moving**: geometry that does not change between frames (axes, grid) keeps its GPU buffers. Only changed objects are re-tessellated.
- **Stroke-draw animation** (`create`, `write`): a shader parameter (`progress`) trims the stroke by arc length, so no re-tessellation per frame.

## 3. Text and math glyph caching

Math typesetting runs without LaTeX. We use our own Rust math layout, driven by the OpenType MATH table (D1, see [10-decisions](10-decisions.md)). KaTeX is only a visual reference in golden tests and is never shipped. Every glyph keeps the id of the expression-tree node it came from, which AST-diff morphing relies on.

1. Layout produces a list of (glyph id, font, position, size, node id).
2. Each glyph outline is converted to a vector path **once** and stored in a glyph cache keyed by (font, glyph id).
3. Tessellated meshes are cached per glyph at a normalised size, and scaled by transform.
4. Write animation uses stroke order data (or outline order as a fallback) with the trim shader.

The math font (an OFL font, subset) is lazy-loaded after first paint so it stays out of the 1.5 MB initial budget. Plain text uses the same path with a small UI font subset.

## 4. Theming

- Colours in the IR are **semantic tokens** (`primary`, `accent`, `muted`, `background`, `grid`), plus optional literal colours.
- A theme maps tokens to colours (dark, light, high-contrast, colour-blind-safe).
- Switching theme changes a uniform table; no re-layout and no re-tessellation.
- Exports take a theme as an option, so one lesson gives both dark and light videos.

## 5. Player

| Feature | How |
|---|---|
| Play / pause | Drive `t` from `requestAnimationFrame`, using audio time as the master clock when narration plays |
| Scrub | Set `t` from the slider; render one frame; pure-time model makes it instant |
| Speed | 0.25x to 2x; multiply clock delta; audio uses `playbackRate` with pitch preserved |
| Beat navigation | Jump to beat start times; keyboard arrows |
| Interactive pause (built: `web/player.html?scene=URL`, `wasm Engine.frame_json_with`) | When paused, trackers marked `interactive` show a slider or draggable handle; dragging overrides the tracker and dependents recompute live |
| Captions | WebVTT cues from narration timings, shown as DOM text (selectable, translatable) |
| Accessibility | Narration text as real text, reduced-motion option that cuts transitions, keyboard control |

Frame pacing: render only when `t` changed or something is interactive, so a paused lesson costs nothing.

## 6. Export

### Primary: WebCodecs + MP4 mux

```
for each frame range (in parallel workers):
    OffscreenCanvas render frame(t)  ->  VideoFrame  ->  VideoEncoder (H.264/AV1)
                                                     -> encoded chunks
main: merge chunks in order -> mp4-muxer -> .mp4 (with audio track if narration)
```

- **Parallelism**: split the timeline into N segments (N = workers, around `hardwareConcurrency - 1`). Each worker owns an `OffscreenCanvas`, a WASM Motion instance, and an encoder. Segments start on keyframes (IDR), so the main thread simply concatenates them.
- **Audio**: narration is encoded with `AudioEncoder` (AAC or Opus) and muxed as a second track.
- **Back-pressure**: check `encoder.encodeQueueSize` and wait when it grows, to keep memory flat.
- **Determinism**: because frames are pure, any worker count gives the same video.

### Fallbacks

| Case | Fallback |
|---|---|
| No WebCodecs (older Safari/Firefox) | Play the lesson on a canvas and record with `MediaRecorder` to WebM; real-time speed only |
| Need a GIF | Small palette-quantising encoder in a worker, short clips only |
| Heavy format needs | ffmpeg.wasm as an optional lazy plugin, never default (about 25 MB) |

## 7. Captions (WebVTT)

Beats carry narration text and timings (see [06-ai-pipeline](06-ai-pipeline.md)). Export writes a `.vtt` file:

```
WEBVTT

00:00:00.000 --> 00:00:02.400
Here is sin of x.

00:00:02.400 --> 00:00:08.900
Watch the slope of the tangent as we move.
```

Long lines are split at about 42 characters. The same cues drive the on-screen caption in the player. Optionally burn captions into the MP4 by drawing them as text in the draw list.

## 8. Performance budgets

| Budget | Target |
|---|---|
| Initial download | under 1.5 MB gzipped |
| Playback | 60 fps at 1080p on integrated GPU; 30 fps on a mid phone |
| Draw-list build | under 2 ms per frame (200 objects) |
| Frame render (GPU) | under 8 ms at 1080p |
| Export | 60 s of 1080p in under 60 s on a laptop |
| GPU memory | under 256 MB (glyph meshes and buffers) |

How to hit them: reuse buffers, batch by material, keep per-frame allocation at zero in hot loops, lower resolution and tessellation tolerance on phones, and drop to Canvas2D only when needed. Costs are tracked by a benchmark scene in CI ([08-roadmap](08-roadmap.md)).
