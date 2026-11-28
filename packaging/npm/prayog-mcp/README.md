# prayog-mcp

Runs the Prayog MCP server. On first run it downloads the prebuilt binary for your platform from the GitHub release
matching this package's version, checks its SHA-256, caches it, and starts it with stdio passed through.

```json
{ "mcpServers": { "prayog": { "command": "npx", "args": ["-y", "@prayog/mcp"] } } }
```

Environment: `PRAYOG_MCP_BINARY` (run this binary, skip the download), `PRAYOG_MCP_RELEASE_BASE` (release download base URL,
`https://` or `file://`), `PRAYOG_MCP_CACHE` (cache directory). Source and docs: https://github.com/OneWeekendAI/prayog
