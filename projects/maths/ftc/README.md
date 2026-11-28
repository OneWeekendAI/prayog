# Fundamental Theorem of Calculus (end-to-end MCP test)

An 82 s lesson for first-year university students, built only through `prayog-mcp` tool calls, as an acceptance test of M1–M4, the M2 prompt and resources, and the M3 live preview. Problems found are in [GAPS.md](GAPS.md).

## Run
```
cargo build -p prayog-mcp --release && ./scripts/build-wasm.sh && (cd web && npm i && npm run build)
node projects/maths/ftc/build.mjs                 # everything: CAS, live preview with Playwright, build, lint loop, sheet, save, VTT, MP4
node projects/maths/ftc/build.mjs --no-video      # skip the MP4
node projects/maths/ftc/build.mjs --no-preview    # skip the browser
```
Outputs:
- `scene.json`, `contact-sheet.png`, `live-*.png` (preview screenshots) in this folder
- `exports/ftc.mp4` and `exports/ftc.vtt` (gitignored)
- the full tool log in `/tmp/ftc-run.json`

`explore.mjs` dumps the `make_lesson` prompt, the resources and the tool schemas to `/tmp/ftc-explore`.

## Lesson
f(t) = ½t² − 2t + 1 (roots 2 ∓ √2), F(t) = t³/6 − t² + t, A(x) = ∫₀ˣ f = F(x).

1. Title card, then a `lesson_storyboard` part: a Riemann-sum recipe on [1, 4] (sums go toward −1.5) and a steps-only "shortcut?" beat.
2. Low-level part (`timeline_beat`, the second beat at `after:L1+0.5`):
   - the area from 0 to x is shaded green or red by sign, with a live x and A(x) readout;
   - A(x) is traced on a second panel;
   - a tangent and slope triangle on A, with a numeric slope next to f(x);
   - A′(x) = f(x);
   - ∫₁⁴ f = F(4) − F(1) = −4/3 − 1/6 = −3/2;
   - recap.
3. Every claim is checked by `math_check_steps` or `cas` (antiderivatives by differentiating) plus a midpoint-rule check.
