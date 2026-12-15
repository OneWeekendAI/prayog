# @prayog/mcp

[Prayog](https://prayog.meetdev.in) is an open-source engine that turns JSON scenes into animated explainer videos for maths, physics and chemistry. This package launches its local MCP server, so an AI assistant (Claude Desktop, Claude Code or any MCP client) can author, check and render those videos.

On first run it downloads the prebuilt `prayog-mcp` binary for your platform from the GitHub release matching this package's version, checks its SHA-256, caches it in `~/.cache/prayog-mcp` and starts it with stdio passed through. It needs Node 18 or newer. Nothing runs on a server and no account is needed.

## Use

Add it to your MCP client config:

```json
{ "mcpServers": { "prayog": { "command": "npx", "args": ["-y", "@prayog/mcp"] } } }
```

For Claude Code: `claude mcp add prayog -- npx -y @prayog/mcp`.

Scenes and exports are saved under `PRAYOG_ROOT` (default `~/Prayog`).

## Environment

- `PRAYOG_MCP_BINARY`: run this binary and skip the download.
- `PRAYOG_MCP_RELEASE_BASE`: release download base URL (`https://` or `file://`).
- `PRAYOG_MCP_CACHE`: cache directory.

## Links

- Website: https://prayog.meetdev.in
- Source, full documentation and issues: https://github.com/OneWeekendAI/prayog
- Licence: Apache-2.0 (see `THIRD_PARTY_LICENSES.md` for bundled fonts)
