# 03 Scene DSL and IR

> Working name: Prayog (codename). Syntax decisions are settled in D4 ([10-decisions](10-decisions.md)): braces, `//` comments, a `prayog 0.1` version header, and `at "word"` timing anchors. The language stays small and declarative.

> **Status (2026-11-27).** The DSL below is a design that was never built: there is no lexer, parser or compiler, and no `prayog 0.1` text format. The MCP tools ([12-tool-catalog](12-tool-catalog.md)) write the IR directly, so the DSL is deferred (Phase B or dropped; see [10-decisions](10-decisions.md) D4). The "Scene IR" section is a design sketch too; the implemented IR is in "Current IR (as built)" at the end.

## DSL design goals

| Goal | Meaning |
|---|---|
| Declarative | Say what exists and what happens, not how to draw it. No loops, no functions, no user code. |
| Small | A handful of keywords; the whole spec fits in a cached LLM system prompt. |
| Grammar-constrained | Can be enforced with structured output or a JSON schema, so output always parses. |
| Safe | Cannot execute anything. Math expressions are parsed by our own CAS, not evaluated as code. |
| Hand-editable | Readable by a teacher; friendly diffs; good error messages. |
| Narration-first | Each beat carries narration text that drives timing. |
| Compiles to IR | One-way, deterministic. The IR is the truth; the DSL is the authoring view. |
| Round-trips with the JSON AST | The LLM emits JSON matching the DSL's AST schema; the editor shows it pretty-printed as DSL text. The two convert both ways losslessly. |

## Syntax rules (D4)

- **Braces, not indentation.** LLMs produce braces more reliably, braces are easier to grammar-constrain, and they survive copy/paste.
- The first line is `prayog 0.1`, the language version. The compiler migrates older versions.
- `//` starts a line comment.
- Timing anchors: `at "word"` starts an action when the narrator says that word; `after 0.5s` and `with previous` cover the rest.

## Example

```
prayog 0.1

// Derivative of sin: slope of the tangent traces cos.
scene "Derivative of sin" {
  theme dark
  plane P { x: -2pi..2pi, y: -1.5..1.5 }
  graph f on P = sin(x) color blue
  tracker a = 0
  point A on f at x = a
  tangent T to f at A color yellow

  beat "intro" say "Here is sin of x." {
    create P; create f
  }
  beat "slope" say "Watch the slope of the tangent as we move." {
    create A, T at "Watch"          // starts when the narrator says "Watch"
    tween a 0 -> 2pi over 6s ease linear after 0.5s
  }
  beat "reveal" say "The slope traces out cos x." {
    graph g on P = derivative(f) color yellow trace
    write eq "\frac{d}{dx}\sin x = \cos x" at top
  }
}
```

Reading it: the top of the scene declares objects (they exist but are not yet visible). Each beat says a line of narration and lists animations. A beat lasts as long as its narration or its longest animation, whichever is longer.

## Grammar sketch (EBNF-ish)

```
file       = "prayog" VERSION { scene } ;
scene      = "scene" STRING "{" { decl | beat } "}" ;
decl       = theme | object ;
theme      = "theme" ("dark" | "light") ;

object     = kind IDENT [ "on" IDENT ] [ "=" expr | block | "to" IDENT [ "at" ref ] ]
             { prop } ;
kind       = "plane" | "numberline" | "graph" | "curve" | "point" | "vector"
           | "line" | "circle" | "arc" | "polygon" | "angle" | "brace"
           | "label" | "table" | "area" | "riemann" | "tangent" | "tracker" ;
prop       = "color" COLOR | "at" ref | "trace" | "width" NUMBER | "label" STRING ;

beat       = "beat" STRING [ "say" STRING ] "{" { action } "}" ;
action     = verb target_list { option } | object | group ;
verb       = "create" | "fade" ("in"|"out") | "write" | "transform" | "morph"
           | "step" | "move" | "highlight" | "camera" | "tween" ;
group      = ("par" | "seq" | "stagger" NUMBER) "{" { action } "}" ;
option     = "over" DURATION | "ease" EASING | "delay" DURATION | "at" ref
           | "at" STRING | "after" DURATION | "with" "previous" ;

tween      = "tween" IDENT NUMBER "->" NUMBER "over" DURATION [ "ease" EASING ] ;
expr       = math expression (parsed by the built-in CAS) ;
ref        = IDENT | "top" | "bottom" | "left" | "right" | "center" | "(" expr "," expr ")" ;
DURATION   = NUMBER ("s" | "ms") ;
EASING     = "linear" | "in" | "out" | "inout" | "cubic" | "spring" | ... ;
comment    = "//" { any character except newline } ;
```

`at STRING` is a word anchor (a word in the beat's `say` text); `at ref` is a position. The two cannot be confused because one is a string literal.

Rules the compiler enforces:

- Every name used in a beat must be declared earlier in the scene (or inside the same beat).
- Types are checked: `graph ... on P` needs a plane; `tangent ... to f` needs a graph; `tween` needs a tracker.
- A word anchor must match a word in the beat's `say` text.
- Several actions in one beat run in sequence by default; use `par` or `with previous` for parallel.
- `;` and newlines both separate actions.

### Equation steps

An algebra derivation is written as a list of steps. Each pair is CAS-checked and morphed with AST diff:

```
beat "expand" say "Expand the square." {
  step eq E ["(a+b)^2", "(a+b)(a+b)", "a^2 + 2ab + b^2"] over 3s
}
```

## Scene IR

The IR is a typed JSON graph. It has no syntax sugar, every reference is resolved to an id, and all durations are absolute seconds. Motion consumes only this.

### Example IR (small scene)

```json
{
  "ir_version": "0.1.0",
  "meta": { "title": "Slope of sin", "lang": "en", "theme": "dark", "duration": 8.5 },
  "objects": [
    { "id": "P", "type": "plane",
      "x": [-6.283, 6.283], "y": [-1.5, 1.5], "visible": false },
    { "id": "f", "type": "graph", "on": "P",
      "expr": { "op": "sin", "args": [{ "var": "x" }] },
      "style": { "color": "#4aa3ff", "width": 3 }, "visible": false },
    { "id": "a", "type": "tracker", "value": 0 },
    { "id": "A", "type": "point", "on": "f",
      "x": { "ref": "a" }, "visible": false }
  ],
  "timeline": [
    { "beat": "intro", "start": 0.0, "end": 2.5,
      "narration": { "text": "Here is sin of x.", "words": [] },
      "actions": [
        { "kind": "create", "target": "P", "start": 0.0, "dur": 1.0, "ease": "out" },
        { "kind": "create", "target": "f", "start": 1.0, "dur": 1.5, "ease": "inout" }
      ] },
    { "beat": "slope", "start": 2.5, "end": 8.5,
      "narration": { "text": "Watch the slope as we move.", "words": [] },
      "actions": [
        { "kind": "create", "target": "A", "start": 2.5, "dur": 0.5, "ease": "out" },
        { "kind": "tween", "target": "a", "from": 0, "to": 6.283,
          "start": 2.5, "dur": 6.0, "ease": "linear" }
      ] }
  ]
}
```

Key points:

- `objects` holds everything that can exist; `visible` is the initial state. Actions change it over time.
- Math is stored as expression trees (`op` / `args` / `var` / `ref`), not strings, so Motion can recompute graphs and diff equations.
- `narration.words` is filled by the `VoiceProvider`'s word timestamps (D5), or by a words-per-second estimate when none exist. `at "word"` anchors are resolved against it, and timings are then baked into `start` and `dur`.
- Narration, labels and captions are translatable strings keyed in the IR (D11).
- Colors can be theme tokens (such as `"$accent"`) so dark and light work without edits.

## Primitive catalog (v0)

| Group | Primitives |
|---|---|
| Space | Axes / NumberPlane, NumberLine |
| Curves | FunctionGraph, ParametricCurve |
| Geometry | Point, Vector, Line, Arc / Circle / Polygon, Angle marker, Brace |
| Text and math | Label / MathTex, Table |
| Calculus | Area-under-curve, Riemann rectangles, Tangent line |
| Control | Slider / ValueTracker |

## Animation catalog (v0)

| Animation | Effect |
|---|---|
| Create | Draw the stroke progressively |
| Fade | Fade in or out |
| Write | Handwriting-style stroke order for text and math |
| Transform / Morph | Shape-to-shape interpolation |
| TransformEquation | AST-diff morph: matched sub-terms move, the rest fade |
| MoveAlong | Move an object along a path |
| Highlight / Indicate | Pulse or color flash |
| Camera pan / zoom | Move the view |
| Parameter tween | Animate a tracker; dependent objects recompute |

Also: easing curves (linear, in, out, inout, cubic, spring) and group modes: sequence, parallel, stagger.

## Versioning the IR

| Rule | Detail |
|---|---|
| Field | `ir_version` uses semver (`major.minor.patch`). |
| Patch | Clarifications only; no shape change. |
| Minor | Additive: new optional fields, new object or animation types. Old players ignore unknown optional fields; unknown required types show a placeholder and a warning. |
| Major | Breaking change. The player ships a migrator that upgrades older major versions on load. |
| Storage | Lessons are stored as written; migration happens on read, never in place. |
| Reserved | A `3d` object family is reserved so surfaces and solids can be added as a minor release. |
| Schema | A JSON Schema per version is published and used both for validation and for constraining LLM output. |
| DSL | The DSL's first line, `prayog 0.1`, is its own version header; the compiler migrates older DSL versions and targets a specific IR version. |

## Current IR (as built)

Source of truth: `crates/prayog-core/src/ir.rs` (serde types, `Scene::validate`). It differs from the sketch above: there are no `ir_version`, `meta` or `beat` records; the timeline is a flat list of timed actions.

`Scene` fields: `version` (must be `"0.1"`), `title`, `duration` (seconds), `background` (default `#0f1117`), `viewport {w, h}` (default 1280x720), `objects`, `timeline`, `trackers` (name to initial value), optional `audience` (primary, middle, secondary, higher, university; scales default text sizes).

`Object` fields: `id`, optional `label`, `color`, `width`, `dash`, `opacity` (expression over trackers), `transform` (translate, rotate, scale, origin; expressions), `helper`, `anchored_to`, plus a `type`-tagged kind. Range ends are a number or an expression string (`Bound`).

Object kinds (`type`): `axes`, `graph`, `derivative_graph`, `point`, `tangent`, `trace`, `text`, `math`, `polygon`, `segment`, `group`, `parametric`, `polyline`, `field`, `right_angle`.

Actions (`action`, each with `start`, `duration`, `ease`): `create` (optional `mode`: glyph, term, fade), `fade_in`, `fade_out`, `tween` (tracker, from, to), `recolor` (from, to, optional `parts`), `morph` (math target; `to_tex` or `to`; optional `path` line or arc, `map`). Easing: `linear` or `smooth` (default). Higher-level `anim_*`, `lesson_*` and recipe tools compile down to these.

Validation bounds (F4, `ir.rs`): duration at most 600 s; viewport aspect w/h within 0.1 to 10; raster and export at most 7680 px per side (`prayog-raster`); expression length and depth capped (F2).

Not in the current IR: narration word timestamps, `at "word"` anchors, theme tokens, i18n keys, equation-step morph and 3D. The IR version is a plain `"0.1"` string, not semver, and there is no migrator.
