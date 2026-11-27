# lemma-math-mcp

Runs the Lemma MCP server. On first run it downloads the prebuilt binary for your platform from the GitHub release
matching this package's version, checks its SHA-256, caches it, and starts it with stdio passed through.

```json
{ "mcpServers": { "lemma": { "command": "npx", "args": ["-y", "lemma-math-mcp"] } } }
```

Environment: `LEMMA_MCP_BINARY` (run this binary, skip the download), `LEMMA_MCP_RELEASE_BASE` (release download base URL,
`https://` or `file://`), `LEMMA_MCP_CACHE` (cache directory). Source and docs: https://github.com/OneWeekendAI/maths
