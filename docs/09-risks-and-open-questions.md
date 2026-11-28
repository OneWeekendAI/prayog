# 09 - Risks and Open Questions

## 1. Risk table

| Risk | Impact | Mitigation |
|---|---|---|
| LLM quality drops on unfamiliar or advanced topics | High: wrong or confusing lessons erode trust | Template retrieval, CAS gate, repair loop, optional Opus for hard topics, easy human edit in DSL or chat ([06-ai-pipeline](06-ai-pipeline.md)) |
| LLM writes math the CAS cannot judge (geometry claims, word reasoning) | Medium: errors slip through | Numeric spot checks, restrict v0 to algebra and calculus claims, flag unverified steps with a badge |
| Own Rust math layout (D1) covers too little notation, or takes longer than planned | Medium: limits notation or delays Phase 1 | Fixed v0 subset (fractions, scripts, radicals, big operators, delimiters, matrices, accents); golden tests against KaTeX renders; subset and lazy-load fonts ([10-decisions](10-decisions.md)) |
| WebGPU unavailable on Safari/Firefox or old devices | Medium: slower or broken rendering | WebGL2 fallback is mandatory; Canvas2D last resort; cross-backend image tests |
| WebCodecs support partial (Firefox/Safari) | Medium: no fast MP4 export | MediaRecorder WebM fallback; clear UI about format; optional lazy ffmpeg.wasm |
| Rust learning curve and slower iteration (D2: Rust-first) | Medium: delays phase 0-1 | Keep scope per phase small; iterate against the language-neutral IR JSON schema and golden-frame tests rather than a throwaway prototype ([10-decisions](10-decisions.md)) |
| Performance on mid phones | Medium: misses 30 fps | Lower tessellation detail and resolution, object-count limits, benchmark on a real mid phone in CI-adjacent routine |
| Bundle bloat over time | Medium: breaks the 1.5 MB promise | CI size gate, lazy loading, viewer-only build ([07-tech-stack](07-tech-stack.md)) |
| Layout solver misses ugly results that only a vision model would catch | Low-medium: clumsy visuals | Good defaults and named regions; optional vision check later; user edits |
| LLM cost per lesson higher than expected | Medium: unsustainable pricing | Prompt caching, Haiku for small work, topic cache, template reuse, rate limits |
| Prompt injection via topic text or imported lessons | Medium | DSL is declarative and sandboxed (no code, no network); validate all input; treat narration as plain text |
| Determinism breaks across platforms (float differences) | Medium: golden tests fail natively | Single Rust implementation, tolerance in tests, no reliance on platform math libraries ([04-animation-engine](04-animation-engine.md)) |
| Licensing or font/TTS terms conflict | Low-medium | Choose permissively licensed fonts and crates; review before launch |
| 3D scope creep | Medium: delays everything | 3D out of v0; keep IR extensible so a 3D node type can be added later |
| Hard to differentiate from Manim and existing explainer tools | Medium | Lead with: no install, instant share link, interactive, AI authoring ([01-vision](01-vision.md)) |

### Status (2026-11-27)

The table above was written for the in-app LLM pipeline. The launch path is MCP-first ([11-mcp-first-launch](11-mcp-first-launch.md)). Status per risk:

| Risk | Status | Pointer |
|---|---|---|
| LLM quality on advanced topics | Open. Eval 32/32 pass, avg visual 3.31, target 4 not met | [14-eval-topics](14-eval-topics.md), `projects/curriculum-v2/SCORECARD.md` |
| Math the CAS cannot judge | Open. CAS step checks exist; no verified badge in the UI (D10) | [12b-tool-tracker](12b-tool-tracker.md) |
| Own Rust math layout too small or late | Resolved. `prayog-typeset` built, golden sheet of 56 equations; wasm +155 KB gzip, within the 250 KB budget | [13-typeset-tracker](13-typeset-tracker.md) T1, T2, T4 |
| WebGPU unavailable | Not applicable. No WebGPU tier; Canvas2D (web) and `tiny-skia` (native) | [02-architecture](02-architecture.md) |
| WebCodecs support partial | Mitigated. Web export uses a WebM encoder plus lazy `ffmpeg.wasm` for MP4; native MP4 export in `prayog-mcp` | `web/src/export/`, `crates/prayog-mcp/src/export.rs` |
| Rust learning curve | Accepted (D2); the Rust-first build shipped | [10-decisions](10-decisions.md) D2 |
| Performance on mid phones | Open. No benchmark was run | [08-roadmap](08-roadmap.md) |
| Bundle bloat | Open. CI exists (F6, commit 627ce69: tests, clippy, wasm and web build) but has no size gate; wasm was 326 KB gzip after typeset | `.github/workflows/ci.yml` |
| Layout misses ugly results | Partly mitigated. Lint plus `lesson_autofix` (incl. `text_over_curve`, `empty_frame`, Q1/Q1b); no vision check | commits 03f3549, 7aca006 |
| LLM cost per lesson | Not applicable to MCP-first (the user's assistant pays); returns with Phase B | [11-mcp-first-launch](11-mcp-first-launch.md) |
| Prompt injection via DSL | Not applicable (no DSL). Scene JSON is validated, with caps on expression size and depth (F2) and on duration, aspect and raster size (F4) | commits d86b0d5, c9d0002 |
| Determinism across platforms | Partly mitigated. Golden frame digests for project scenes | commit a7d6c35, `crates/prayog-core/tests/golden_frames.rs` |
| Licensing of fonts and TTS | Open for launch. STIX Two Math is OFL (`crates/prayog-typeset/assets/OFL.txt`); no TTS yet | |
| 3D scope creep | Open (3D not started) | |
| Differentiation from Manim | Open | [01-vision](01-vision.md) |

### New MCP-first risks

| Risk | Impact | Mitigation |
|---|---|---|
| Client tool-list limits: the registry has about 180 tools | Some clients cap or slow down on large tool lists | Tiers and toolsets with discovery (`toolsets_list`); keep tier 1 small |
| Install friction (build from source; no release binaries, no `.mcpb`, no `npx`) | Few people get past setup | M6 packaging ([11-mcp-first-launch](11-mcp-first-launch.md)) |
| Quality varies with the user's assistant | Weak models write poor lessons | Lint, autofix, recipes, `make_lesson` prompt; scorecard reruns |
| Tool surface grows faster than ergonomics (workarounds 58 to 64 between scorecards) | Harder authoring | Track workarounds per topic in reruns |

## 2. Open questions

All twelve are settled in [10-decisions](10-decisions.md) (decided 2026-11-25). Revisit only if a spike result contradicts one. D4 (DSL syntax) is settled but the DSL is not built; see [03-scene-dsl-and-ir](03-scene-dsl-and-ir.md).

| Former question | Decision |
|---|---|
| Typesetting engine | [D1](10-decisions.md#d1---math-typesetting-own-layout-in-rust) |
| Prototype language | [D2](10-decisions.md#d2---rust-first) |
| Reactive UI framework | [D3](10-decisions.md#d3---solidjs) |
| DSL syntax details | [D4](10-decisions.md#d4---dsl-syntax) |
| Cloud TTS provider | [D5](10-decisions.md#d5---voice) |
| Licensing model | [D6](10-decisions.md#d6---open-core) |
| Monetisation | [D7](10-decisions.md#d7---monetisation) |
| Naming | [D8](10-decisions.md#d8---naming) |
| Template curation | [D9](10-decisions.md#d9---template-curation) |
| Content safety and accuracy | [D10](10-decisions.md#d10---accuracy-and-labelling) |
| Languages | [D11](10-decisions.md#d11---languages) |
| Offline mode scope | [D12](10-decisions.md#d12---offline-mode) |

## 3. Spikes to run first

Each is small (1-3 days) and has a pass/fail result.

| # | Spike | Question | Pass if | Result (2026-11-27) |
|---|---|---|---|---|
| 1 | Math typesetting | Own Rust math layout subset vs KaTeX reference on 50 equations | Matches the KaTeX reference closely on 50 equations; fits about 250 KB gzipped; each glyph keeps its tree-node id | Answered by building it: 56-equation golden sheet reviewed against KaTeX; wasm +155 KB gzip with a 98 KB gzip font subset ([13](13-typeset-tracker.md)). Glyphs keep node ids. |
| 2 | Path rendering | WebGL2 `lyon` vs WebGPU `vello` with 5k Bezier segments, plus stroke trim | 60 fps at 1080p on an integrated GPU; trim animation without re-tessellation | Not run. No WebGL2/WebGPU tier; Canvas2D and `tiny-skia` are used. |
| 3 | WebCodecs export | Parallel workers with segment concatenation into one MP4 | 60 s 1080p in under 60 s; no seams at segment joins | Not run as specified. Web export uses a WebM encoder and `ffmpeg.wasm`; native MP4 in `prayog-mcp`. |
| 4 | Equation AST diff | Prototype the matching algorithm on 30 before/after pairs | At least 90% give the intended kept/removed/edited classification | Not run. The AST-diff morph is not built. |
| 5 | LLM DSL generation | Schema-constrained output for 10 topics with Sonnet; measure compile and CAS pass rate | At least 60% pass before repair, 80% after | Not run as specified (no DSL). MCP eval: 32/32 pass ([14](14-eval-topics.md)). |
| 6 | CAS size and power | Minimal Rust CAS: simplify, differentiate, numeric check | Under 100 KB gzipped; handles algebra and basic calculus steps | Built: simplify, differentiate, evaluate, expand, solve in `prayog-core`. Size not measured separately. |
| 8 | Mid phone benchmark | Run the Phase 0 benchmark scene on a real mid-range phone | At least 30 fps | Not run. |

Spike 7 (Rust vs TS iteration) was dropped by D2. The number 7 is not reused.

Order: 2 first (it affects size and architecture), then 3, 4 and 6 together, then 5, with 8 running alongside. Spike 1 runs early in Phase 1, when the math layout work starts. Results feed the Phase 0 decisions in [08-roadmap](08-roadmap.md).
