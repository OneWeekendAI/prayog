# 12 - Tool Catalog (MCP)

The tool layer is how any assistant, and later the in-app AI and the drag-and-drop builder, builds a video. Tools go from the simplest (add a dot) to the most complex (build a whole lesson). They are designed to combine in any permutation.

## Design rules
1. **Tiers compose downwards.** A tier-N tool is implemented *only* by calling tier < N tools. A recipe is just a scripted chain of shapes, texts and animations. That way every behaviour exists once and higher tools stay thin.
2. **One engine-agnostic crate.** `crates/prayog-tools` is pure Rust: `(SceneDoc, args) -> Outcome`. `prayog-mcp` exposes it over MCP. The same crate compiles to WASM later, for the in-app AI and drag-and-drop.
3. **Session scene.** The server holds a current scene with an undo stack. Tools edit it and never take the whole scene as JSON. `scene_save` writes it to `path` (repo-relative .json, default `projects/<title-slug>/scene.json`); only `as_sample: true` writes `web/src/scenes/` (then add it to `SAMPLES` in prayog-mcp resources.rs; a test fails until you do).
4. **Every tool returns** `{ created: [ids], changed: [ids], summary: "<one line>", warnings: [] }`. Ids are short and readable (`tri1`, `sq_a`), so tools chain naturally.
5. **Shared argument types**, the same everywhere:
   - **Point**: `[x, y]`, where each value is a number or an expression using variables (`"3*cos(t)"`). Coordinates are in `space`: `"canvas"` (scene units, 720 short side) or an axes id.
   - **Color**: a palette role (`primary`, `accent`, `warn`, `muted`, `a`, `b`, `c`…) or a hex value.
   - **Time**: seconds, or `"after:<id>"`, `"with:<id>"`, `"end"`. Beats and sequences resolve these into seconds.
   - **Anchor**: `center | top | bottom | left | right | start | end | mid | vertex:<i> | at_x:<x>`.
   - **Common optional args**: `id`, `label`, `style{color,width,opacity,fill,fill_opacity,dash}`, `group`.
6. **Toolsets keep context small.** Only `core` is on at start. `toolsets_enable(["shape","anim"])` turns more on, and the server sends `tools/list_changed`. A client that ignores list changes can start the server with `--all`.
7. **Every tool is tested.** There is a unit test per tool, plus one "compose" test per tier that builds something real only from tools, then validates and lints it clean.

## Engine additions the tools need (minimal, generic)
Each one gets ui_schema descriptors, so the editor gains its UI automatically.

| Addition | Unlocks |
|---|---|
| Per-object `transform {translate:[e,e], rotate:e, scale:e, origin:[e,e]}` and `opacity: e` (expressions over variables) | move, rotate, scale, pulse and fade on *any* object, driven by variable tweens |
| `group {children}`, which shares transform and visibility | moving or animating composite shapes as one |
| `parametric {on, x:e(s), y:e(s), s_range}` | circle, ellipse, arc, sector edge, polar curves, curved arrows |
| `arrow: none/end/both` on segment, polyline and parametric | arrows, vectors, jumps |
| `dash` style | asymptotes, construction lines |
| Text templates `"a = {a:.2f}"` | live numbers |
| `create` on text = typewriter reveal | write animation |
| `recolor {target, from, to}` action | colour change |
| `polyline {points, closed:false}` | braces, paths |

## The catalog, from simplest to most complex

### Tier 0 - Core (always on)
| Tool | What it does |
|---|---|
| `scene_new` | New empty scene: title, aspect, background, duration (auto by default) |
| `scene_open` / `scene_save` / `scene_list` | Load or save a scene by repo-relative `path` (or a sample by `name`); save returns the absolute path |
| `scene_summary` | Compact outline: objects, labels, beats, timeline (cheap to read) |
| `scene_settings` | Title, aspect, background, duration |
| `undo` / `redo` | Session history |
| `toolsets_list` / `toolsets_enable` / `toolsets_disable` | Show or hide compartments |
| `help` | Usage and an example for any tool or compartment |
| `validate_scene`, `render_frame`, `render_contact_sheet`, `display_list`, `cas`, `scene_schema`, `scene_save`, `scene_open`, `scene_list` (legacy: `save_scene`, `list_scenes`) | Existing tools; they now default to the session scene |

### Tier 1 - Atomic, one object or action each

**object** (generic): `object_delete`, `object_duplicate`, `object_rename`, `object_set` (any field), `object_find` (by kind/label/region), `object_inspect`.

**icon**: `icon_add` (an SVG as one object: `svg` text, a `.svg` `file`, or an Iconify `name` like `lucide:heart`, fetched once and cached; takes `style`), `icon_search` (Iconify names).

**style**: `style_set` (on many ids; also the 2.5D look: `style` is a preset name `"raised"` (flat, soft, raised, extruded, glass, `none` removes it) or fields preset, border, gradient, shadow, extrude, corner_radius, highlight, where an object merges into the existing look and `null` clears; every creator takes the same `style`), `style_copy`, `palette_set` (theme roles).

**number** (variables): `var_add`, `var_set`, `var_list`.

**shape**: `shape_point`, `shape_segment`, `shape_line` (infinite, clipped), `shape_ray`, `shape_polyline`, `shape_polygon`, `shape_rect`, `shape_square`, `shape_regular_polygon`, `shape_circle`, `shape_ellipse`, `shape_arc`, `shape_sector`, `shape_arrow` (single or double), `shape_vector` (from a point on axes), `shape_right_angle`, `shape_angle_mark` (arc + optional label), `shape_tick_marks` (equal-length marks).

**text**: `text_math` (typeset TeX as a `math` object; use for every formula), `text_add` (canvas or math coords), `text_title`, `text_caption` (caption role), `text_value` (live template), `text_label` (attached to an object's anchor, side and offset).

**layout** (frames): `layout_axes` (visible or invisible frame), `layout_number_line`, `layout_grid` (plane with grid lines), `diagram_tree` (probability/decision tree from nested branches; ids `<id>_n/t/e/p/x<path>`, reply `data.levels` and `data.paths`), `number_line_jump` (tangent-aligned hop arc, ids `<id>` and `<id>_label`), `layout_columns_addition` (column + or - with carry/borrow marks; ids `<id>_a/b/r/c/l<k>`, `_op`, `_rule`, reply `data.columns`).

**anim** (one action each): `anim_draw`, `anim_fade_in`, `anim_fade_out`, `anim_write`, `anim_tween_var`, `anim_move` (to or by), `anim_rotate`, `anim_scale`, `anim_recolor` (`prop`: border, shadow or highlight recolours a style colour), `anim_style` (one numeric 2.5D value: shadow.dx/dy/blur/opacity, extrude.depth/angle/side_shade, corner_radius, border.width, highlight.opacity/width, gradient.angle; as one `style_tween` action), `anim_wait`, `anim_morph_math` (equation morph: a math object turns into new TeX `to_tex`, or into another math object `to`, as ONE `morph` action; the engine matches glyphs at compile time: explicit `map` first, then `\id{k}{..}` tags present on both sides (moved as units), then identical AST sub-expressions largest first in reading order, then identical glyphs by nearest position; staged by default (`stage:false` = all at once): unmatched old pieces fade out first (0-30%), matched ones travel (20-80%; on an `arc` a piece whose straight way would cross another goes over the top, 0.8 em above the formula, or underneath when moving left) with size and colour blended, unmatched new pieces fade in last (75-100%); default 1.2 s; chained morphs continue from each other; use it for algebra steps in `lesson_storyboard` beats).

### Tier 2 - Composites (built from tier 1)
**shape+**: `shape_triangle` (by vertices, SSS, or right triangle by legs, with optional side labels and right angle), `shape_brace` (polyline + label), `shape_dot_grid`.

**text+**: `text_equation` (splits into addressable parts `eq1.p0..pn`, so parts can be coloured or animated; with `tex: true` each line is a typeset math object `eq1.l0..`, and `align_on: "="` aligns the lines), `text_table` (rows × cols), `text_list` (bullets).

**layout+**: `layout_place` (anchor on canvas, or `above/below/left_of/right_of` another object with a gap), `layout_align`, `layout_distribute`, `layout_row` / `layout_column`, `layout_fit` (fit content to canvas).

**group**: `group_create`, `group_ungroup`, `group_array` (n copies along a line or circle), `group_reflect`, `group_rotate_copy`.

**anim+**: `anim_pulse` (indicate: scale up and back), `anim_highlight` (flash box or underline), `anim_morph` (polygon → polygon via a variable lerp, resampled to equal points), `anim_trace_path` (dot travels along a curve), `anim_count` (live number counts from a to b).

**timeline** (composition): `timeline_list`, `timeline_retime`, `timeline_remove`, `timeline_sequence` (steps back to back, with a gap), `timeline_parallel`, `timeline_stagger` (same action over many targets with a lag), `timeline_insert_time` (shift everything after t), `timeline_beat` (caption + steps; duration ≥ reading time; steps follow the same rule as `lesson_storyboard` steps, see below).

**linear** (tier 2): `grid_transform` (the plane's grid mapped by a 2x2 matrix; entries may be expressions; `t` morphs I + t(A - I), so tween that tracker 0 to 1; basis vectors, unit-square image, `eigen_lines` for the real eigenvector spans), `ui_slider` (slider on the canvas: track, knob that follows a tracker linearly, live "name = value" label; sizes follow the audience; display-only unless `interactive: true`, which also records the variable in the scene's optional `interactive` list `[{var, min, max, step?, label?, beat?}]` so the interactive player (`web/player.html?scene=<url>`) shows a real slider that overrides the variable while paused, with `beat` = the beat id at whose end playback pauses to offer it; `step` sets the slider step; playing again returns to the timeline value).

**primitives** (tier 2; the pictures builders used to fake by hand): `grid_of_squares` (rows x cols unit squares for multiplication as area, arrays and fractions of a whole; cells `<id>_r<i>c<j>`, rows `<id>_row<i>`, optional highlighted sub-rectangle, per-cell fills, row/column labels; returns the cell ids as a matrix), `rearrange` (existing pieces glide to explicit targets with turns, or to a `row` / `stack` / `grid` layout, staggered; works on shapes, polygons, text and groups, built from anim_move and anim_rotate), `balance_scale` (two pans of unit weights, unknown boxes and labelled boxes; the beam tilts by the weight difference through the variables `<id>_wl`, `<id>_wr`, at least about 11 degrees for a difference of one unit; `steps` add or remove items, `both` for equal operations so the beam stays level, and `group: {side, into}` glides one pan's items into n equal clusters, the divide step of 3x = 12. Q3d: `scale` / `width` size the figure (default about 1100 px wide, items at least 36 px, labels at least 28 px); up to 80 items per pan, packed in rows that widen toward the dish and shrunk to fit; the remaining items re-pack (centre) after removals; hidden until `reveal: true` shows it at `start` (default the end of the timeline) or you fade the group `<id>` in, which shows every part), `function_box` (a machine with input and output arrows; inputs slide in, the box pulses and the output computed from `expression` by the evaluator, or given in `outputs`, slides out. Q3d: the box fills the frame by default (rule text at least 40 px), `scale` / `width` resize it; `chain: [{expression | rule | outputs}, ...]` puts up to 5 machines in series (every value passes through each, the intermediate value `<id>_mid<k>_<j>` travels between boxes, `<id>_box<j>`, `<id>_machine<j>`, `<id>_link<j>`); `after: <box id>` builds the machine below an earlier one and takes its outputs as the default inputs; an output fades when the next input enters unless `keep_outputs: true` (kept outputs stand side by side); `animate: false` shows the pairs in a column; hidden until `reveal: true` at `start`).

**graph**: `graph_function`, `graph_parametric`, `graph_polar`, `graph_derivative`, `graph_point_on`, `graph_tangent`, `graph_secant`, `graph_trace`, `graph_vline` / `graph_hline`, `graph_area` (under a curve or between two; bounds may be variables), `graph_riemann` (n rectangles; left/right/mid), `graph_slope_triangle`, `graph_intersections` (numeric; marks points), `graph_asymptote` (dashed), `graph_slope_field` (segments of y' = dy(x, y) plus an optional RK4 solution curve; one object), `graph_contour` (marching-squares contour lines at levels or a count, optional labels and gradient arrows; one object), `graph_implicit` (one level of `lhs = rhs`).

**math**: `math_check_steps` (a chain of equal expressions, verified by the CAS), `math_roots`, `math_extrema`, `math_table_of_values`.

### Tier 3 - Constructions (geometry, built from tiers 1-2)
`geo_midpoint`, `geo_perpendicular`, `geo_parallel`, `geo_perp_bisector`, `geo_angle_bisector`, `geo_foot`, `geo_circumcircle`, `geo_incircle`, `geo_squares_on_sides`, `geo_reflect`, `geo_rotate`, `geo_translate`, `geo_dilate`, `geo_measure` (length, angle or area, returned as numbers with an optional live label).

### Tier 4 - Recipes (topic building blocks; each returns a group and its beats)
`recipe_derivative_slope`, `recipe_pythagoras`, `recipe_unit_circle` (sin/cos projections from an angle variable), `recipe_riemann_convergence` (n grows, area approaches the integral), `recipe_function_transform` (a·f(b(x−c))+d, animated one parameter at a time), `recipe_vector_addition` (tip-to-tail), `recipe_number_line_arithmetic` (jumps for a ± b), `recipe_fraction_compare` (bars or pies), `recipe_linear_equation` (CAS-checked steps with highlighted moves), `recipe_angle_sum_triangle`, `recipe_limit_approach` (x → a with a table of values), `recipe_area_of_circle` (slices rearranged into a near-rectangle).

### Tier 5 - Lesson (whole video)
`lesson_storyboard` (title + beats; each beat = caption + recipe call or tool steps; builds the full scene with timing. A step may be any tier-1 or tier-2 tool that creates or animates scene objects: shape, text, layout, graph, linear, primitives (`rearrange`, `function_box`, `balance_scale`, `grid_of_squares`) and `anim_*`. Not allowed: scene, help, lint and output tools, `lesson_*`, `timeline_*` and recipes (tier 3+; use the beat's `recipe`). A step's actions start at the beat start plus its `at`, also for tools without a `start` argument (their whole action block is shifted), so they sit inside the beat and `lesson_retime` scales them; creator steps (any tool with a `reveal` argument) show what they create at the step's time by default, `reveal: false` opts out, and a later `anim_fade_in`/`anim_draw`/`anim_write` step on the same id replaces the automatic reveal. Q3b: the scene is no longer reset: existing objects and variables are kept (an empty scene is created fresh; `aspect`/`audience` then apply, otherwise they are ignored with a warning); existing objects no step reveals are shown from the first beat (`reveal_existing: false` or `keep_hidden: [ids]` hides them; they fade out before the recap); `append: true` only means "start the beats after the current end (or `start`), title card and recap off by default" and stays accepted; what a beat creates fades out when the beat ends unless its `persist: true` (or the storyboard's `persist: true`, overridable per beat) keeps it on screen, clearing before the recap or staying on the final frame without one), `lesson_autofix` (fixes lint issues: nudges overlapping labels, lengthens short beats, clamps off-canvas items), `lesson_retime` (to a reading or speaking speed).

### Output
`export_png`, `export_contact_sheet`, `export_vtt`, `export_video` (native MP4: prayog-raster frames → openh264 → MP4 muxer; no browser, no system ffmpeg; `format:"gif"` writes an animated GIF with `fps` (default 15), `width` (default 640), `from`/`to` clip, `loop` (0 = forever) and `dither`: one global NeuQuant palette, identical consecutive frames merged, refuses > 1500 frames or ~50 MB).

### Voice-over (toolset `output`)
`narrate` (host tool): speaks every captioned beat and writes `<path>.wav` (default `exports/<title>.wav`; mono 16-bit PCM, 22050 Hz, written with `hound`, each line placed at its beat start). Spoken text = the beat's `narration` field if it has one, else the caption with `$...$` TeX turned into words (`\frac{a}{b}` "a over b", `^2` "squared", `^3` "cubed", `\pi` "pi", `=` "equals", `\sqrt{x}` "square root of x", `_i` "sub i", `\id{n}{x}` "x"). Arguments: `backend` (`auto` = `say`, then `espeak-ng`, else an error with an install hint; `say`, `espeak-ng`, `elevenlabs`, `openai` (cloud, only with `ELEVENLABS_API_KEY` / `OPENAI_API_KEY` set; they send the text to that service), `tone` = silent PCM of chars/15 s for tests), `voice`, `wpm`, `path`, `retime` (default true). It stores each beat's audio length in the scene (`narration: [{caption, text?, duration?}]`; optional, old scenes parse) and lengthens every beat that is shorter than its audio plus 0.35 s. Returns the per-beat start, end, audio seconds and text.
`narration_set` (same toolset, tier 5): set `text` and/or `duration` per caption id for audio made elsewhere, then stretch beats the same way.
`timeline_beat` and `lesson_storyboard` beats take an optional `narration` string. A beat is never shorter than its audio: `lesson_retime` and the `dead_time` / `caption_too_short` lint count the audio length like reading time, and `export_vtt` ends a narrated cue when its audio ends. `export_video` with `narration: true` (mp4) writes the native MP4 and then, if `ffmpeg` is on PATH, muxes the WAV in as AAC (`-c:v copy -c:a aac -shortest`) into one file; without ffmpeg it leaves `<name>.mp4`, `<name>.wav` and `<name>.vtt` side by side and the result says so. It refuses a WAV whose length differs from the scene (run `narrate` again after editing). The web player plays `<scene>.wav` (or `?narration=<url>`) in sync with play, pause, seek and beat jumps.

### Inspect (quality)
`lint_scene` (off-canvas, overlaps, tiny text, unrevealed objects, beats too short to read, dangling references) sits in core, since everything else relies on it.
`check_geometry` (toolset `check`, tier 2; Q3f). CAS only checks written equations; this checks what is drawn. The builder states facts, the engine verifies them against the computed frames (`frame_compiled`), in axes data space when `space` is an axes id. `checks` is an array; each has `kind` and optional `at` time(s) (a number, `end`, `reveal`, `beat:<id>`, `beat_start:<id>`, `beat_mid:<id>`; default: end of the object's reveal, which must be visible, and the final frame, skipped if the object is gone by then). Kinds: `on_line` (tip / point / segment ends on the line through `p`,`q`, on any of `lines`, or on `y = expr`), `parallel` (direction vs `vector`, tol in degrees, `sign_agnostic`), `at` (tip or centre equals `point`), `in_view` (visible, opacity above `threshold`, inside the `within` axes rect or the 5% safe frame; a point clipped off its plot is not drawn and fails), `visible_count` (visible selected objects equal `n`), `visible_during` (visible through a `beat` or `t0`..`t1`, ignoring `grace` seconds at each end), `color_of` (colour equals `color`: hex, name or palette role; `tex` = a math object whose drawn TeX must contain that colour), `length_ratio` (`object` / `other` equals `ratio`). Select objects with `object`, `objects`, `prefix`, `group` (+ `of_type`) or `changing_in` (objects a beat moves or pulses). The result lists pass/fail with measured and expected values; failures are also lint issues (`geometry_check`, error). By default the checks are stored in the scene (`checks`, an optional field that older scenes lack), so `lint_scene` re-runs them after retime and autofix; `replace: true` swaps the stored list, `store: false` only reports. The make_lesson prompt asks for 3 to 6 key facts after retime.

## Build plan
| Phase | Scope | Done when |
|---|---|---|
| P1 | Engine additions (table above), in core, raster, canvas and ui_schema | cargo + web checks; new kinds render the same in raster and canvas |
| P2 | `prayog-tools` foundation: registry, schemas, session + undo, shared types, toolsets with list_changed, core + object + style + number + lint | mcp-smoke covers toolsets, undo, lint |
| P3 | shape, text, layout, group (tiers 1-2) | compose test: Pythagoras figure built only from tools, lint clean |
| P4 | anim, timeline, graph, math | compose test: derivative demo rebuilt only from tools |
| P5 | geometry, recipes | each recipe renders lint clean; contact sheets saved |
| P6 | lesson, output (native MP4) | a 3-beat lesson from one `lesson_storyboard` call, exported to MP4 |

P1 and P2 run in parallel (different crates). P3 to P6 run in order.
Progress is tracked in `docs/12b-tool-tracker.md`.
