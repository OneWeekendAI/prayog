# 18 - Visual upgrade (2.5D styles, icons) and release readiness

Set 2026-11-27. Two targets: **V** = 2.5D styling + bring-your-own icons, **R** = a package a new user can install.
Performance is out of scope for now. Docs / getting-started come after both targets.

## Decisions
- D1. Effects are optional fields; absent = today's output exactly. Existing golden digests must not change.
- D2. Extrusion is geometry built in the core (extra side-face paths), so every renderer gets it for free.
  Gradient, border, shadow are renderer features, implemented in BOTH web Canvas2D (`web/src/render.ts`) and native tiny-skia (`crates/prayog-raster`). Shadow blur in raster = own deterministic box blur.
- D3. Presets (`flat`, `soft`, `raised`, `extruded`, `glass`) expand in the core to explicit values; users pick a preset, fine controls sit under Advanced (no JSON for users).
- D4. Icons: `usvg` turns any SVG into path data. Scenes store the resolved path data, so lessons render offline. Sources: local `.svg` file or Iconify name (`lucide:heart`). Outline icons need stroke on `Shape` items.
- D5. npm package name `prayog-mcp` (`prayog-mcp` belongs to an unrelated package). Binary keeps the name `prayog-mcp`.
- D6. Nothing is published (npm, GitHub release, repo visibility) without the user's explicit OK.

## Gate (every milestone, before commit to main)
`cargo test --workspace --no-fail-fast` · `cargo clippy --workspace --all-targets -- -D warnings` · `scripts/build-wasm.sh` · `cd web && npm run build && npx vitest run`

## Tracker

### V1 - 2.5D styles
- [x] V1a Core + renderers: `style` on shape-like objects (polygon, circle/point, segment, graph area, group children where sensible): border (colour, width), gradient fill (linear angle / radial, 2-3 stops), drop shadow (dx, dy, blur, colour, opacity), extrude (depth, angle, side shade), corner radius (polygon), top highlight; presets. Display-list fields + Canvas2D + tiny-skia. Tests: round trip, goldens unchanged, new showcase scene golden, raster pixel checks for each effect.
- [x] V1b Authoring: ui_schema descriptors -> Inspector "Style" section (preset dropdown + advanced); MCP: `style` accepted by creators + a `style_set` tool; Tween/Recolor can animate numeric style values (shadow, extrude depth) and colours.
- [x] V1c E2E: restyle 3 real lessons (e.g. Pythagoras, circle area, a balance-scale one), export MP4, check frames in browser vs native look the same.

### V2 - Icons
- [x] V2a Core: `icon` object (path data, view box, position, size, fill/stroke colour, stroke width, rotation, style effects from V1). `Shape` items gain stroke. Create/FadeIn/Tween/Recolor/Morph-safe. `usvg` import (file or SVG string) in tools; MCP `icon_add` (file path, SVG text, or Iconify name fetched once and cached into the scene).
- [x] V2b Editor: icon picker in the kit (search Iconify, upload .svg), placed icon edited through the Inspector.
- [x] V2c E2E: a lesson using 4+ icons from 2 libraries plus an uploaded SVG, with 2.5D styles, exported MP4 + GIF.

### R - Release readiness (no publishing)
- [x] R1 Rename npm launcher to `prayog-mcp` (packaging, README, manifest, RELEASING).
- [ ] R2 Standalone editor from the installed binary (`prayog-mcp editor` or equivalent): full editor + export without an AI client.
- [ ] R3 Local release dry run: cargo-dist build (host), `.mcpb`, `npm pack` launcher; install into a clean temp dir with a fresh PRAYOG_ROOT; MCP smoke + export a video; editor opens.
- [ ] R4 Publish blockers list for the user: repo is private (the npx launcher downloads from GitHub releases, so it must be public or hosted elsewhere), macOS signing needs an Apple Developer certificate, STIX font licence check.
- [ ] R5 (user OK required) Publish.

V2a notes: crate `prayog-icons` (usvg, wasm-safe) -> `icon` object (stored paths, `pos`/`size`/`rotate` are tracker expressions, so Tween works) -> `Item::Shape` with optional `stroke`/`evenodd`/`fx`. Create draws outlines then fades fills; style: border/gradient on filled shapes, shadow on any, extrude = stepped silhouette copies, no highlight/corner radius. Tools `icon_add` (svg | file | Iconify name, cached in `PRAYOG_ROOT/.cache/icons`) and `icon_search` in toolset `icon`; the host trait `IconHost` keeps prayog-tools IO-free. Lint: `tiny_icon`, `off_canvas`. Showcase: `projects/v2a-icons`.

## Log
- 2026-11-27: user: build V1+V2 first; R2-R5 wait until building is done. R1 already committed (1faf70e).
- V2a open: gradient/border no-op on outline-only icons; recolor replaces every colour of a multicolour icon.
- V2c: Turn shown in degrees (IR radians); generic visible_if in ui_schema; gradient/border hidden on outline-only icons. Lesson projects/v2c-icons-lesson is a test lesson (labels cramped, coin vanishes without animation).
