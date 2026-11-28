# Taylor series: building sin x from derivatives

A 67 s lesson for first-year university students, built only through `prayog-mcp` tool calls (same harness as `projects/maths/ftc`). Problems found are in [GAPS.md](GAPS.md).

## Run
```
cargo build -p prayog-mcp --release
node projects/maths/taylor/build.mjs              # CAS checks, build, lint loop, contact sheet, save, VTT, MP4
node projects/maths/taylor/build.mjs --no-video   # skip the MP4
node projects/maths/taylor/build.mjs --sheet-only # build + contact sheet only
```
Outputs: `scene.json` and `contact-sheet.png` here; `exports/taylor.mp4` (1920x1080, 30 fps) and `exports/taylor.vtt` (gitignored); the tool log in `/tmp/taylor-run.json`. `explore.mjs` dumps tool schemas and the `make_lesson` prompt.

## Lesson
1. Title card, then the question P(x) ≈ sin x near 0 (TeX, written glyph by glyph).
2. f, f′, f″, f‴, f⁽⁴⁾ of sin and their values at 0 (`text_equation`, tex, `align_on "="`), each value highlighted by part; the cycle 0, 1, 0, −1.
3. P_n(x) = Σ f⁽ᵏ⁾(0)/k! xᵏ = x − x³/3! + x⁵/5! − …, coefficient part highlighted, terms recoloured by sign.
4. sin x and P_n on axes over −2π ≤ x ≤ 2π (axes in units of π). One variable N drives P_N: term k fades in as N goes k−2 → k, so the curve grows in place through P₁ … P₁₅ with a live "n = …".
5. The gap between sin and P_n is shaded; dashed lines and a live readout mark where |sin x − P_n| first exceeds 0.1 (precomputed per n, interpolated in N). Caption on the infinite radius of convergence.
6. Recap: sin x = Σ (−1)ᵏ x²ᵏ⁺¹/(2k+1)! for every real x.

Checks: `cas` derivatives of sin (4 steps, `equivalent` against the expected forms) and their values at 0; derivatives 0–7 of P₇ at 0 give 0, 1, 0, −1, 0, 1, 0, −1; the live P_N equals P_n at n = 1, 7, 15 (`equivalent`); |sin − P₁₅| < 1e−12 at x = 1 and 0.093 at 2π.
