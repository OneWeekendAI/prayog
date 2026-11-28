# Fourier transform: building any wave from circles and sines

A 115.8 s, 16:9 explainer built entirely through `prayog-mcp` tool calls (no hand-written scene JSON).

## What the video shows

| Beat | Time (approx.) | Content |
|---|---|---|
| b0 | 0-5 s | Title card |
| b1, b1b | 5-15 s | Hook: a ±1 square wave. Can smooth sines make sharp corners? |
| b2 | 15-23 s | Ingredients: 4/π·sin x, 4/π·sin 3x/3, 4/π·sin 5x/5 over a dashed reference square wave |
| b3, b3b | 23-43 s | One curve `4/π·Σ w_k sin(kx)/k`; weights w1…w15 tween 0→1 one after another, then 12 more terms at once. Live `terms = N` label. Gibbs overshoot note |
| b4, b4b | 43-63 s | Four circles (radii 4/(πk), k = 1, 3, 5, 7) stacked tip to tail and spinning at speed k; the tip's height is traced into a scrolling wave |
| b5, b5b | 63-77 s | Signal → spectrum: bars at k = 1…15 (odd), heights 4/(πk), labelled 1, 1/3, 1/5, 1/7 |
| b6…b6d | 77-104 s | Winding: g(t) = 1 + cos 3t wound at test frequency f (0.8 → 4.4). Centre of mass dot + arrow; on the right its x-coordinate is traced against f, spiking at f = 3 |
| b7, b7b | 104-116 s | Recap with F(ω) = ∫ f(t)·e^(−iωt) dt and three bullet points |

Every beat has a caption (also exported as `exports/fourier.vtt`).

## Maths checked by the tools
`build.mjs` asserts, before building: `math_check_steps` on `d/dx(−cos 3x / 3) = sin 3x`; `cas evaluate` of b_k = (2/π)(1 − cos kπ)/k equal to 4/(πk) for odd k and 0 for even k; the 20-term sum at x = π/2 ≈ 0.984; the closed-form winding centre of mass X(3) = 0.5, X(2) ≈ 0, and X(f) against a numeric midpoint integral at five f values.

## Rebuild
From the repo root (needs `target/release/prayog-mcp`, else `cargo build --release -p prayog-mcp`):

```
node projects/maths/fourier/build.mjs               # scene + checks + lint/autofix + save + contact sheet + VTT + 1080p30 MP4 (~80 s)
node projects/maths/fourier/build.mjs --no-video    # skip the MP4
node projects/maths/fourier/build.mjs --no-video --frames 2.5,44,88   # also write single frames to projects/maths/fourier/frames/
```

Outputs: `projects/maths/fourier/scene.json` (copy of `web/src/scenes/fourier.json`, saved with `scene_save` as `fourier`), `projects/maths/fourier/contact-sheet.png`, `exports/fourier.mp4` (1920x1080, 30 fps, 3474 frames), `exports/fourier.vtt`.

`mcp.mjs` is a small stdio JSON-RPC client that starts the server with `--all`.
