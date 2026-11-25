# 11 - MCP-first launch plan

Decided 2026-11-25. The first public version of Lemma is **driven by the user's own AI assistant through MCP** (Claude Desktop, Claude Code, Cursor, any MCP client). The in-app editor is for reviewing and tweaking. A drag-and-drop builder and an in-app AI come later.

## Why MCP first
- **Zero AI cost for us.** The user's assistant does the thinking; we ship the engine and the tools. This fits "lightweight, no server".
- **Fast to market.** The engine, the MCP server and the editor already exist.
- **Dogfooding.** Every video made through MCP shows which tools and primitives are missing, and that shapes the later in-app AI.

## The experience we're aiming for
1. Install with one step (no Rust toolchain).
2. Ask: "Make a 30-second video explaining the chain rule."
3. The assistant plans beats, builds the scene, checks math and layout, and looks at frames.
4. A live preview opens in the browser and updates as the assistant edits.
5. The assistant (or the user) exports MP4 natively, with no browser codec issues.
6. The user can open the scene in the editor to adjust by hand.

## Milestones

### M1 - Granular authoring tools (instead of whole-JSON edits)
`new_scene`, `add_object`, `update_object`, `remove_object`, `add_action`, `update_action`, `get_scene` (short summary), `undo`. Smaller edits mean fewer malformed scenes and fewer tokens. Every edit validates and returns a short diff summary.

### M2 - Quality tools
- `lint_scene`: off-canvas items, overlapping labels, text too small, gaps or overlaps in timing, objects never revealed, durations too short to read.
- `check_math`: verify equation steps with the CAS (already partly in `cas`).
- MCP **prompts**: `make_lesson(topic, length, audience)`, a guided workflow: plan beats → build → lint → contact sheet → fix → export.
- MCP **resources**: schema, primitive catalog with examples, the samples, a style guide (colours, pacing, text sizes).

### M3 - Live preview
`lemma-mcp` serves the web player on localhost. `open_preview` opens the browser, and every edit pushes the new scene (server-sent events). The user watches the video take shape.

### M4 - Native export
`export_video(format, resolution, fps)`: lemma-raster renders the frames, and MP4 (H.264) is encoded in Rust (`openh264` + an MP4 muxer) with no system ffmpeg needed. It returns the file path. Also PNG, GIF and VTT.

### M5 - More math to say more things
- Math typesetting (D1: Rust layout via the OpenType MATH table) to replace plain-text "a²".
- Equation step transform (AST-diff morph).
- Number line, vector/arrow, brace, highlight, and moving a group of shapes.

### M6 - Packaging and launch
- Prebuilt binaries via GitHub Releases (macOS, Windows, Linux), built by `cargo-dist`.
- A one-click Claude Desktop extension (`.mcpb`), plus `npx lemma-mcp` for other clients.
- README quickstart per client; a gallery of 10 example videos made only through MCP.
- **Eval set**: 20 topics (algebra, geometry, calculus). We measure how many reach lint-clean, math-verified and exported with no human edits. Launch gate: ≥ 80%.

## Later (Phase B)
- Drag-and-drop builder: a primitive palette, dropping onto the canvas, direct-manipulation handles (move points, resize axes), snapping.
- In-app AI chat using the same tool definitions as MCP (one tool layer, two front-ends).
- Voice-over (TTS) synced to captions.

## Suggested order
M1 → M2 → M3 → M4 makes a usable private beta. M5 broadens topics. M6 is the public launch.
