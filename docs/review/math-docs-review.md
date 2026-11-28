# Prayog docs review (read-only, 2026-11-27)

Scope: README.md, docs/01-14, projects/{ftc,fourier,taylor,curl-divergence}/GAPS.md, projects/curriculum{,-v2}/SCORECARD.md, git log (80). Physics ignored. Claims spot-checked with grep; items marked (verified) were checked in code.

Format: **[priority]** source: issue. Action: ...

## A. Doc problems (stale, contradicting, unchecked)

1. **[high]** README.md: says "151 tools in 16 toolsets" (twice, incl. the diagram). The registry now has about 183 `tool!`/`host_tool!` registrations plus the lesson tools, in more toolsets (linear, physics, diagram/field tools inside graph/layout) (verified by grep). Action: generate the count from the registry or say "about 180+" and list toolsets from `toolsets_list`.
2. **[high]** README.md "Layout" section: lists core, raster, mcp, wasm only. `prayog-tools` and `prayog-typeset` are missing (verified: `ls crates`). Action: add both crates with one line each.
3. **[high]** README.md tools list: documents only the 8 legacy tools; `save_scene` writes `web/src/scenes`. The current flow is `scene_save(path)` to `projects/<slug>/scene.json` (CAS pass P20), plus lint, storyboard, autofix, retime, TeX, diagrams, fields. Action: rewrite the tools section around the make_lesson workflow and `scene_save`; mark `save_scene` legacy.
4. **[med]** README.md intro: "Samples: Derivative of sin and Pythagoras". `web/src/scenes` holds 6 (adds engine-features, fourier, ftc, taylor) (verified). Action: update the list or point to `list_scenes`.
5. **[med]** README.md: no mention of the eval results (32/32 pass, avg visual 3.31), the curriculum projects, live preview being done, or TeX support. Action: add a short "Status" section linking the scorecards.
6. **[high]** docs/README.md index: lists 01-11 and 15 only. 12-tool-catalog, 12b-tool-tracker, 13-typeset-tracker, 14-eval-topics (and 16/17) are missing (verified). Action: add rows.
7. **[med]** docs/12-tool-*: two files share the number 12 (catalog and tracker). Action: renumber or name the tracker 12b; fix links.
8. **[high]** docs/08-roadmap.md: the "First two weeks checklist" has 13 unchecked boxes, though much was built (Cargo workspace, Vite app, IR with serde, easing/keyframes, frame(t), Canvas2D renderer, Point/Line/Label, Create/Fade/Tween/Move, player, sample lessons). Some items were never built: CI (no `.github`), WebGL2 + lyon renderer, golden-frame harness for samples, 60 fps benchmark (verified: no webgl/bench/CI hits). Action: tick what's done, mark the rest "not done" or "dropped by MCP-first".
9. **[high]** docs/08-roadmap.md: it still describes Phases 0-4 as the plan. docs/11 (MCP-first, M1-M6) replaced it for the launch path, but 08 has no note saying so and no phase status. Action: add a banner, "superseded for launch by 11; status per phase: ...", plus a table of which phase deliverables exist.
10. **[high]** docs/11-mcp-first-launch.md: no status on M1-M6. From git and the trackers: M1-M4 done, M5 done except the AST-diff equation morph, M6 not started. Action: add a status line per milestone, with links to the tracker sections.
11. **[med]** docs/11 M6 eval gate: "20 topics (algebra, geometry, calculus)". docs/14 made it 32 topics and added a visual score ≥3/5. Action: update M6 to point at docs/14 and record that the gate is met (32/32) while the quality target (avg ≥4) is not.
12. **[med]** docs/09 spikes table: none of spikes 1-6 and 8 has a recorded result. Some are implicitly answered (spike 1 via the typeset golden sheet; wasm size +155 KB gz in 13; the CAS exists) and others were never run (2 WebGL/vello, 3 WebCodecs parallel, 5 LLM DSL, 8 phone). Action: add a result column.
13. **[med]** docs/09: the risk table assumes the in-app LLM pipeline (Haiku repair, cost per lesson, prompt injection via the DSL). It has no rows for MCP-first risks (client tool-list limits, toolset discovery, install friction, user-assistant quality variance). Action: add MCP-first risks.
14. **[med]** docs/02-architecture.md: it describes planner/generator/dsl/compiler/verify/layout-solver/repair/templates modules, a WebGPU/WebGL2 renderer, CodeMirror, TTS and a backend as if they were the design. None of these exist (verified: no planner/dsl/codemirror/webgl/tts/tauri hits). The real architecture (prayog-tools tier layer, MCP host, session/undo, lint/autofix) is only in README and 12. Action: add a "Current implementation" section or a mapping table (planned module → actual crate, or "not built").
15. **[med]** docs/03-scene-dsl-and-ir.md and docs/10 D4: the DSL (braces, `prayog 0.1`, `at "word"`) is specified, but no DSL parser exists; the LLM writes IR through tools (verified: no dsl hits). Action: mark the DSL "deferred; MCP tools replaced it for v1" or delete the claim from the docs/README "novel" list.
16. **[med]** docs/12b-tool-tracker.md "Field graphs": says "the Inspector has no widget for them yet" (number_list/point_list). Commit 7494778 added them (verified: `Inspector.tsx` lines 313, 336). Action: update the note.
17. **[low]** docs/12b-tool-tracker.md: there is no section for the `prim-linear` branch (grid_transform etc.), though the Diagram section mentions the "linear + diagram + field merges", and no section for the curriculum rerun. Action: add a short "Linear primitives (done)" section.
18. **[low]** docs/12-tool-catalog.md line 46: still lists `save_scene` as the save tool. Action: add `scene_save`/`scene_open`.
19. **[med]** docs/13-typeset-tracker.md: all boxes are ticked, but "Next M5 item: equation step morph" is still open and has no tracker anywhere. Action: create the tracker item or move it to the roadmap backlog.
20. **[med]** projects/taylor/GAPS.md: none of the 6 items is marked FIXED, though later passes fixed several: #1 constant folding (CAS pass: 8th derivative of x^7/7! = 0), #2 graph_area clipping (layout pass), #3 π ticks (layout pass), and probably #5 (storyboard `title:false`). #4 text-on-text overlap and #6 `-0` are unverified. Action: mark the fixed ones, re-test #4 and #6.
21. **[low]** projects/curriculum/SCORECARD.md (v1): its "Suggested fix order" was done (pacing, layout, primitives, CAS, scene_save), but v1 doesn't say so. Action: add a one-line "superseded by curriculum-v2" note at the top.
22. **[low]** docs/14-eval-topics.md: the results line points only at the v1 scorecard. Action: link curriculum-v2/SCORECARD.md as the current result.
23. **[low]** docs/01-vision.md "Non-goals" says "Native apps... Phase 4". But native MP4 export and a native MCP binary already exist, and the MCP-first pivot isn't mentioned. Action: add one line pointing to docs/11.

## B. Open gaps

### GAPS.md items still open
24. **[med]** fourier #11 / ftc #14: there is no CAS integration. Antiderivatives are checked by differentiating (verified: no integrate in cas). Action: add a basic rule-based `integrate` (polynomials, sin/cos/exp, linearity) plus a definite-integral numeric op.
25. **[med]** fourier #13: `text_label` does not follow moving objects (deferred: it needs engine anchoring). Action: anchor labels to an object's position expression in core.
26. **[low]** fourier #13: the OpenH264 stderr warning is still open. Action: silence or filter it.
27. **[med]** taylor #4: lint missed text-on-text overlap (text_math next to text_value). Action: re-test against the current `placed_at` math boxes.
28. **[low]** taylor #6: `cas evaluate` returns `-0`. Action: normalise -0 to 0.
29. **[med]** curl-div #1: there is no `graph_vector_field` (P, Q, grid, normalise, arrowheads, magnitude); the lesson used 66 hand-made arrows (verified: no vector_field). Action: build it as an extension of the `field` IR kind.
30. **[med]** curl-div #2: there is no `flow_particles` (numeric integration); the lesson hand-placed 290 points. Action: add one tool on the field kind.
31. **[med]** curl-div #3: there is no opacity expression or lifetime fade for points. Action: allow an expression for `opacity` on points, or a fade at wrap.
32. **[med]** curl-div #4: `lesson_retime` scales beats by caption length only, so motion-heavy beats get shrunk. Action: add a minimum beat length from action durations, or a `hold` per beat.
33. **[low]** curl-div #5: `anim_rotate` takes a fixed angle, not a variable. Action: accept an expression or tracker.
34. **[low]** curl-div #6: `anim_pulse` pushes right-aligned text off the canvas. Action: scale about the text's anchor.
35. **[low]** curl-div #7: shapes are not clipped to axes (only graphs are). Action: offer an opt-in `clip` on shapes in axes space.
36. **[low]** curl-div #8: the cas derivative keeps `0*x` terms, and evaluate still needs vars in that case. Action: fold `0*expr` in simplify.

### Scorecard recurring weaknesses (curriculum-v2: 32/32 pass, avg visual 3.31, target 4 not met)
37. **[high]** The lowest visual scores are all primary topics (p01-p04 at 3.0, none moved from v1), plus m01, m03-m07, s01/s03/s05/s07/s09/s10, h01-h04, u02 and u04, all still at 3. Topics on fixed recipes or plain text didn't move.
38. **[high]** Storyboard steps reject tier-2 tools (anim_highlight, anim_pulse, ui_slider, graph_contour, creators), affecting 18 topics. Still open (verified: `lesson.rs:339` rejects `def.tier != 1`, though `timeline_beat` accepts `anim_*`). The make_lesson prompt says they are allowed. Action: use the same `is_step_tool` rule as timeline_beat.
39. **[high]** `lesson_retime` still leaves 2-7 s dead_time (10 topics). It calls `fix_dead_time` (pacing pass, before v2), yet gaps remain. Action: make retime loop until dead_time lint is clean, with a test from a v2 scene.
40. **[high]** Lint blind spots (9 topics): near-empty frames during mid-lesson fades, a lone glyph at t=0, text over curves, a missing title at t=0, and blank_start autofix only reports. Action: add a `text_over_curve` lint, mid-fade near_empty sampling and a real blank_start fix.
41. **[med]** anim_write shows lone fragments ("(", "y =") on wide TeX (6+ topics). Action: switch to per-term fade for wide TeX by default.
42. **[med]** Inline `$math$` in captions renders smaller and in serif; `\color{role}` renders white; number_line_jump ignores `label_size` for TeX (6 topics). Action: size inline math to the caption, apply role colours.
43. **[med]** Fixed-layout recipes (angle sum, circle area, Pythagoras, limit, derivative slope) leave half-frame content, overlapping captions and long holds. Action: rebuild them on the layout-pass rules.
44. **[med]** Missing primitives still built by hand: grid_of_squares (p02), rearrange/move pieces (m06), balance_scale (m03), function_box (h03), 3D/net (h04) (verified: none registered). Action: add the first four.
45. **[low]** Small tool issues: ui_slider is three objects with no group handle; anim_recolor changes stroke only; tick labels spill off the canvas and autofix can't fix them; cas `solve` gives decimals, not multiples of π; derivatives are unsimplified. Action: batch fix.
46. **[med]** Workarounds rose from 58 to 64 between v1 and v2, and gaps from 120 to 122. Tool surface grows faster than ergonomics. Action: track workarounds per topic as a KPI in the next rerun.
47. **[high]** v2's "Suggested next pass" (7 items) hasn't started. git log after 25d76b0 shows only physics and the curl-div lesson. Action: open a tracker for "v3 quality pass" and rerun the 32 topics after it.

## C. Missing vs the vision / roadmap / architecture

48. **[high]** In-app AI pipeline (docs/06, roadmap Phase 2): the planner, beat writer, schema-constrained generation, repair loop, model routing, prompt caching, cost tracking and edge proxy do not exist (verified: no planner hits). docs/11 deliberately defers this to "Phase B", so it's expected, but docs 02/06/08 don't say so. Action: mark it as Phase B everywhere.
49. **[high]** M6 packaging/launch: there are no cargo-dist release binaries, no `.mcpb` Claude Desktop extension, no `npx prayog-mcp`, no per-client quickstart and no public gallery of 10 videos (verified: no cargo-dist/mcpb hits; no `.github`). This is the next milestone for the chosen launch path. Action: start M6.
50. **[high]** Voice-over/TTS (D5, docs/05 player, docs/11 Phase B): there is no VoiceProvider, Web Speech or Azure, and no audio track in the MP4 (verified: no tts hits). Captions come from reading-time estimates, not word timestamps. Action: add a VoiceProvider stub, and add audio to export_video.
51. **[med]** AST-diff equation transform (docs/04 §6, roadmap Phase 1, M5): not built. `anim_morph` is a polygon morph only. The "2x+4=10 → 2x=6 corpus" check doesn't exist. Action: build it on MathAst node ids (prayog-typeset already tags glyphs).
52. **[med]** DSL + CodeMirror/Lezer editor (D4, Phase 1): not built. The editor is Outline/Inspector/Timeline/Advanced JSON. Action: decide whether to keep or drop it (the user memory rule "no JSON for users" favours the generated forms; the DSL may be dropped), then record that as a D13.
53. **[med]** Renderer tiers (docs/05): only Canvas2D (web) and tiny-skia (native) exist. There is no WebGPU/vello or WebGL2/lyon (verified). The 60 fps at 1080p budget was never benchmarked. Action: add the benchmark scene first, then build a GPU tier only if it fails.
54. **[med]** Export formats: the native side has MP4, PNG, contact sheet and VTT; the web side has WebCodecs MP4/WebM. There is no GIF on either side (docs/05 fallback, M4 "Also PNG, GIF and VTT"; verified: no gif in the export code). Action: add `export_gif` (native, short clips).
55. **[med]** Player features (docs/05 §5): no beat navigation, no interactive pause (tracker sliders/handles), no reduced-motion option, no DOM captions found (no `interactive` in core or web). Action: build beat navigation and interactive trackers; these are central to the "poke" audience in the vision.
56. **[med]** Drag-and-drop builder and in-app chat (docs/11 Phase B, docs/06 §7 chat edits): not built. The editor has no direct-manipulation handles or palette. Action: keep as Phase B; list in the roadmap.
57. **[med]** Platform (Phase 3): no share links, embeds, accounts, gallery, template library/retrieval (D9) or topic cache. Action: Phase 3 backlog; the share-link-plays-IR idea is cheap and high-value given the pure-time engine.
58. **[med]** Accuracy labelling (D10): there are no "AI-generated" labels, no per-step verified/unchecked badge and no report button in the UI. Action: add a `verified` flag to equation steps from `math_check_steps` and show it in the player.
59. **[med]** Performance/size gates (docs/01, 07, roadmap Phase 1): there is no CI and no bundle-size check (wasm grew to 326 KB gz after typeset, per doc 13), and no benchmarks. Action: add GitHub Actions running the README check command plus a gzip size gate.
60. **[low]** i18n (D11): IR strings are not keyed for translation. Action: low priority until there is demand.
61. **[low]** Layout solver (Cassowary, docs/02/06): not built. Heuristic lint plus autofix replaced it. Action: record as a decision and update docs.
62. **[low]** Native apps/Tauri/wgpu/offline (Phase 4): not started, as expected.

## Not verified
- Whether taylor #4 and #6 and curl-div #8 still reproduce (no tests run).
- Exact tool count (grep heuristic; the lesson tools use a different macro).
- docs/03, 04, 06 and 07 were skimmed by heading, not read in full.
