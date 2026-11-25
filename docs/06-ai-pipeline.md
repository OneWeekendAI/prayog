# 06 - AI Pipeline ("Core")

The AI runs **only at authoring time**. Playback and export need no server compute. The AI writes the small declarative DSL ([03-scene-dsl-and-ir](03-scene-dsl-and-ir.md)), never code.

## 1. Stages

| # | Stage | Input | Output | Model |
|---|---|---|---|---|
| 1 | Plan | Topic text | Lesson plan: goal, prerequisites, 4-8 beats (hook, intuition, formal, example, recap) | Sonnet (Opus for hard topics) |
| 2 | Write | One beat + plan + templates | Scene DSL with narration, primitives only | Sonnet |
| 3 | Compile | DSL text | IR or errors (parse, type, reference checks) | none (Rust) |
| 4 | Verify | IR | CAS pass/fail per math step | none (Rust CAS) |
| 5 | Layout | IR | Overlap/off-screen report and fixes | none (solver) |
| 6 | Repair | Errors + failing snippet | Patched DSL | Haiku |
| 7 | Time | Narration + word timings | Final durations | none (or TTS) |
| 8 | Preview | IR | Playable lesson in browser | none |

Beats are generated and checked **independently**, so the first beat can render while later ones are still being written (target: first beat visible under 5 s).

## 2. Schema-constrained output

- The LLM emits JSON matching the DSL's AST schema (D4, [10-decisions](10-decisions.md)), used with Claude structured outputs or tool use. The model cannot emit malformed structure.
- The schema lists only primitives from the v0 library, with typed arguments (colours from tokens, ranges as numbers, ids that must exist).
- A deterministic printer turns the JSON into the text DSL, so humans see the readable form. The editor parses the text back to the same JSON AST, so the two convert both ways losslessly.
- The compiler still validates everything, since schema validity does not guarantee semantic validity (unknown object id, bad range).

## 3. CAS verification gate

A small built-in CAS (parse, simplify, differentiate, evaluate) checks every algebra step.

- For `step_i -> step_{i+1}`: check `simplify(lhs_i - lhs_{i+1}) == 0` (and the same for right sides, or the equation as a whole).
- If simplification is inconclusive, **numeric spot checks** at random points (seeded, 20 points avoiding singularities) with a tolerance.
- Claims like `derivative(f)` are checked by comparing symbolic derivative and a finite-difference estimate.
- On failure the error names the step and shows a counter-example: `Step 3 invalid: at x=1.7, left=4.2, right=3.9`.
- Each equation step is shown to the viewer as **verified** (CAS-checked) or **unchecked** (claims the CAS cannot judge); lessons carry an "AI-generated" label and a "report an error" button (D10).

Example: `2x + 4 = 10  ->  2x = 6` passes (both sides differ by 4); `2x = 5` fails with a counter-example.

## 4. Layout solver

No vision model. Each object has a bounding box from the layout engine. The solver (Cassowary-style constraints) checks:

- boxes inside the safe area of the screen,
- no overlaps between labels and other objects unless declared,
- minimum font size and spacing.

Fixes in order: nudge a label along allowed anchors, shrink, move to another named region (`top`, `bottom`, `side`), then report to the repair loop. Runs in milliseconds in WASM.

## 5. Repair loop

```
loop up to N (default 3):
    errors = compile + verify + layout
    if none: break
    send Haiku: failing snippet + error messages + schema   (small context)
    apply patch
if still failing: escalate once to Sonnet, then show the beat with a warning badge
```

Only the failing beat is sent, never the whole lesson. Same error three times in a row stops the loop early.

## 6. Narration-driven timing

1. Each beat carries `say "..."` text.
2. A `VoiceProvider` returns audio plus word timestamps (D5). Export uses Azure AI Speech first, with in-browser Kokoro later (Phase 4). The Web Speech preview gives no timestamps, so estimate with a words-per-second rate (about 2.5 wps, adjustable).
3. Animations anchor to words: `create A, T at "Watch"` starts at that word's time; `after 0.5s` and `with previous` cover the rest. Otherwise a beat's animations are stretched to fit the narration length.
4. The beat duration is `max(narration, animation minimum)`. Captions come straight from the same timings ([05-rendering-and-export](05-rendering-and-export.md)).
5. Narration, labels and captions are translatable strings keyed in the IR (D11), so translating means swapping strings and re-timing to the new voice, with no re-generation.

## 7. Chat edits vs deterministic edits

| Request | Path | Cost |
|---|---|---|
| "Make step 3 slower", "change colour to red", "dark theme" | Deterministic DSL edit (pattern or UI control) | zero |
| "Rename label", "shorten narration" | Haiku with the single beat | tiny |
| "Add an example with x=3" | Sonnet with the beat plus plan | normal |
| "Explain this differently" | Re-plan with Sonnet or Opus | higher |

A small intent router (rules first, Haiku fallback) classifies the request. Edits are applied as patches to the DSL, so undo/redo is just history. Deterministic edits also work offline in Phase 4 (D12); new lessons need the network.

## 8. Template library and retrieval

- A lesson becomes a template only after passing automatic gates (compiles, every step passes the CAS, no layout overlaps, motion benchmark within budget), then usage signals, then maintainer approval (D9). Templates that pick up error reports are pulled pending review. Examples: "area under curve", "unit circle", "Pythagoras proof".
- Each template has an embedding of its title and plan. At generation time, retrieve the top 2-3 similar templates and put them in the prompt as few-shot examples.
- Benefits: better layouts, fewer repairs, shorter outputs (the model can say "like template X but with ...").
- Exact-topic reuse: if a near-identical lesson exists, offer it instead of generating.

## 9. Model choice per stage

| Stage | Default | Why |
|---|---|---|
| Plan | `claude-sonnet-5-5` | Good structure at moderate cost |
| Write beats | `claude-sonnet-5-5` | Needs math and layout sense |
| Hard topics (proofs, advanced) | `claude-opus-5-5` (optional) | Higher correctness |
| Repair, titles, intent routing, small edits | `claude-haiku-5-5` | Fast and cheap |

## 10. Prompt caching and cost control

- The large static prefix (DSL spec, primitive library, style guide, few examples) is marked for **prompt caching**. Template examples go after it, so the cached prefix stays identical.
- Beats run in parallel, all hitting the same cache.
- Cost levers: Haiku for anything small, cap tokens per beat, cap repair tries, reuse existing lessons, per-user rate limits at the edge ([07-tech-stack](07-tech-stack.md)).
- Track per-lesson token spend and repair count; both feed template curation.

## 11. Sequence diagram

```mermaid
sequenceDiagram
    participant U as User
    participant W as Web app (WASM)
    participant E as Edge proxy
    participant S as Sonnet
    participant H as Haiku
    U->>W: Topic
    W->>E: Generate(topic)
    E->>S: Plan (cached prefix)
    S-->>W: Lesson plan
    par For each beat
        W->>E: Write beat
        E->>S: Beat to DSL (schema-constrained)
        S-->>W: DSL
        W->>W: Compile, CAS verify, layout
        alt Errors
            W->>E: Repair(errors)
            E->>H: Patch snippet
            H-->>W: Patched DSL
            W->>W: Re-check
        end
        W-->>U: Beat appears in preview
    end
    U->>W: "Slow down step 3"
    W->>W: Deterministic edit
    W-->>U: Updated preview
```
