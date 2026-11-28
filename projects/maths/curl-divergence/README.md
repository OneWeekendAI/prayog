# Curl and divergence: spreading and spinning

A 77 s intuition-first lesson for first-year university students, built only through `prayog-mcp` tool calls (same harness as `projects/maths/taylor`). Problems found are in [GAPS.md](GAPS.md).

## Run
```
cargo build -p prayog-mcp --release
node projects/maths/curl-divergence/build.mjs              # CAS checks, build, lint loop, contact sheet, save, VTT, MP4
node projects/maths/curl-divergence/build.mjs --no-video   # skip the MP4
node projects/maths/curl-divergence/build.mjs --sheet-only # build + contact sheet only
```
Outputs: `scene.json` and `contact-sheet.png` here; `exports/curl-divergence.mp4` (1920x1080, 30 fps) and `exports/curl-divergence.vtt` (gitignored); the tool log in `/tmp/curl-run.json`. `explore.mjs` dumps tool names and schemas.

## Lesson
1. Title card, then a vector field fills the frame, and dye starts flowing in a spiral: does it spread? Does it swirl?
2. Source F = (x, y): dye streams out and a dashed circle shows more leaving than entering (divergence > 0). Then sink (−x, −y) (< 0) and a steady breeze (1.4, 0) (= 0).
3. Whirlpool (−y, x): a pinned paddle wheel spins counter-clockwise (curl > 0). Back in the source the same wheel doesn't turn (curl = 0). Shear (y, 0): the streaks are straight, yet the wheel turns clockwise (curl < 0).
4. Spiral (x − y, x + y): it spreads and spins. Then the one formula moment: ∇·F and the scalar curl, worked out for the spiral (both 2).
5. Recap as two pictures: spreading (source and probe circle) next to spinning (whirlpool and wheel).

## How it's built
- **Field:** 66 `shape_arrow`s in one group. Each endpoint is an expression in the variables `fa…ff`, with F = (fa·x + fb·y + fe, fc·x + fd·y + ff), so tweening those variables morphs one field into the next. The arrows are centred on grid points, and their length is 0.64·|F|/(|F|+1).
- **Dye:** `shape_point`s whose positions are the exact flow lines of each linear field, driven by a clock variable `tc` (r₀eᵗ, R e⁻ᵗ, rotation, x₀ + y₀t, and z₀e^{(1+i)t}). `mod` wraps each dot back to where it starts as it leaves the frame, with the phases staggered.
- **Paddle wheel:** segments and dots placed at angle `wa`. Each beat turns it at curl/2 per unit of `tc`.

Checks: `cas` derivatives give div and curl for all six fields (2/0, −2/0, 0/0, 0/2, 0/−1, 2/2). `equivalent` confirms that d/dt of each particle path equals F along the path (7 checks).
