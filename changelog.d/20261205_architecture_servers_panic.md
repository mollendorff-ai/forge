### Changed

- **The architecture pages and EMBEDDING.md say what a client gets when Forge meets a bug.** `forge serve` answers that request with `500` and `success: false`, `forge mcp` answers that call with a JSON-RPC `internal_error`, and both go on serving (ADR-089).
