# 10 - Decision Log

Settles the open questions from [09-risks-and-open-questions](09-risks-and-open-questions.md). Decided 2026-11-25. Each entry: decision, then why. Revisit only if a spike result contradicts it.

| # | Topic | Decision |
|---|---|---|
| D1 | Math typesetting | Own math layout in Rust, driven by the OpenType MATH table |
| D1a | Typesetting build (M5) | Own TeX-math subset parser to a `MathAst` with stable node ids; STIX Two Math via `ttf-parser`; output glyph outlines as vector paths |
| D2 | Prototype language | Rust-first for Core and Motion; no TypeScript prototype |
| D3 | UI framework | SolidJS |
| D4 | DSL syntax | Braces, `//` comments, `prayog 0.1` version header, `at "word"` timing anchors |
| D5 | Voice (TTS) | Adapter interface; Azure AI Speech first; in-browser Kokoro later |
| D6 | Licensing | Open-core: engine open (Apache-2.0), AI service closed |
| D7 | Monetisation | Playback always free; charge for generation volume and export extras |
| D8 | Naming | "Prayog" stays the codename; pick the public name before Phase 3 |
| D9 | Template curation | Automatic gates, then maintainer approval |
| D10 | Accuracy labelling | "AI-generated" label plus a per-step verified/unverified badge and a report button |
| D11 | Languages | English first; all text in the IR is translatable; math stays left-to-right |
| D12 | Offline mode | Phase 4; deterministic edits offline, new lessons need the network |

## D1 - Math typesetting: own layout in Rust
Parse a TeX-math subset into the same expression tree the CAS uses, then lay it out in Rust using the font's OpenType MATH table (`ttf-parser` reads it). Font: an OFL-licensed math font (STIX Two Math or New Computer Modern Math), subset and lazy-loaded.

Why:
- **AST-diff morphing needs it.** Every glyph is born knowing which tree node it belongs to. With KaTeX or MathJax we would have to reverse-map rendered output back to the tree, which is fragile.
- **Size**: about 100 KB of layout code plus a subset font, compared with ~1 MB for MathJax SVG or several MB for Typst in WASM.
- **One code path** for web and native (it's Rust).

v0 coverage: fractions, super- and subscripts, radicals, big operators (sum, integral, limit), delimiters, matrices, accents, Greek letters and common symbols. That covers school and undergraduate material. KaTeX is used only as a **visual reference in golden tests**, never shipped.
Spike 1 changes to: "build the subset and compare 50 equations against KaTeX renders".

## D1a - Typesetting build details (M5, 2026-11-25)
Refines D1 for the M5 build. Not to be re-litigated.
- **Own TeX-math subset parser to a dedicated `MathAst`**, where every node has a stable id. Not the CAS `Expr` tree: it cannot express integral limits, matrices, accents or text runs. A later converter may map CAS `Expr` to `MathAst`.
- **Layout from the OpenType MATH table via `ttf-parser`.** Font: **STIX Two Math** (OFL), vendored with its licence under the `prayog-typeset` crate's `assets/` directory; subset to the glyphs we use when wasm size requires it.
- **Output: positioned glyph outlines as vector paths, plus rules**, each tagged with its `MathAst` node id and emitted into the existing display list. Web and native render identically, and the browser never loads the font.
- **KaTeX is only a visual reference** (golden contact sheet), never shipped.
- Out of scope for this pass: the equation step morph (AST-diff transform), the next M5 item.

## D2 - Rust-first
Rust from day one for the CAS, compiler, Motion and renderer core. The UI stays TypeScript.
Why: the platform's main asset is a single deterministic engine that runs in the browser now and natively later. A TS prototype would be thrown away, and its float behaviour would differ. The IR JSON schema plus golden-frame tests are the contract, so iteration happens against tests rather than a prototype. Spike 7 is dropped.

## D3 - SolidJS
Fine-grained reactivity suits a timeline where one track changes at 60 fps, and the runtime is about 7 KB. Svelte would also work; it isn't worth a bake-off. UI tooling: Vite, CodeMirror 6 with a Lezer grammar for the DSL.

## D4 - DSL syntax
- **Braces, not indentation.** LLMs produce braces more reliably, braces are easier to grammar-constrain, and they survive copy/paste.
- First line `prayog 0.1` is the language version. The compiler migrates older versions.
- `//` line comments.
- Timing anchors: `at "word"` starts an action when the narrator says that word; `after 0.5s` and `with previous` cover the rest.
- The LLM emits JSON matching the DSL's AST schema (structured output), and the editor shows it pretty-printed as DSL text. The two convert both ways losslessly.

## D5 - Voice
A `VoiceProvider` interface that returns audio plus word timestamps.
- Preview: the browser's Web Speech API (free, instant). Timing is estimated from words per second.
- Export, v1: Azure AI Speech. It has word-boundary events, many languages and low cost.
- Phase 4: Kokoro, a small open TTS model running in the browser on WebGPU. It is free and private, and only downloaded when the user asks for offline voice.
- Captions (WebVTT) always come from the same timestamps.

## D6 - Open-core
Open (Apache-2.0): the DSL and its compiler, the CAS, Motion, the renderer, the player and the embed. Closed: the AI planner and its prompts, the template library service, and hosting.
Why: an open player makes embeds and share links trustworthy, and invites community primitives. The AI pipeline and the curated templates are the moat.

## D7 - Monetisation
Rendering happens on the viewer's device, so **playback and share links are always free and unlimited**. The paid costs are LLM tokens and premium voice, so pricing follows them:
- Free: a few generations per month, unlimited manual DSL editing, 1080p export with a browser voice.
- Pro: more generations, premium voices, 4K, no watermark.
- Classroom / team: shared library and seats. Education licensing comes later.

## D8 - Naming
Work continues under the codename "Prayog". Before the public launch in Phase 3, check trademarks and domains for the final name. Nothing technical depends on the name; package names use `prayog-*` until then.

## D9 - Template curation
A lesson becomes a template only if it passes:
1. Automatic gates: it compiles, every step passes the CAS, the layout has no overlaps, and the motion benchmark stays within budget.
2. Usage signals: completion rate, few user corrections, rating.
3. Maintainer approval (a human) in v0. Later, trusted community curators.

Templates that pick up error reports are pulled automatically pending review.

## D10 - Accuracy and labelling
Every AI lesson is labelled "AI-generated". Each equation step shows **verified** (CAS-checked) or **unchecked** (claims the CAS can't judge, such as geometry or prose reasoning). A "report an error" button records the beat and timestamp. Reports feed D9.

## D11 - Languages
v0 is English. Narration, labels and captions are stored as translatable strings keyed in the IR, so translating means swapping strings and re-timing to the new voice, with no re-generation. Math notation stays left-to-right. Localised numerals and right-to-left math are out of scope until there is demand.

## D12 - Offline mode
Phase 4. Offline, deterministic edits need no model: speed, colours, timing, text, reordering beats. A small local model (via WebLLM) may rephrase narration. Generating a new lesson stays online.
