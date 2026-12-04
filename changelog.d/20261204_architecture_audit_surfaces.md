### Changed

- **The architecture pages say what Forge does on every surface.** Each page was read against the code of the command line, MCP, REST, forge-wasm and Studio; what no longer held is corrected: among it, `forge mcp` keeps paths in the folder it starts in unless `--any-path`, the REST token guards `/api/` only, `forge calculate` writes nothing under `--scenario` or `--plan`, and forge-wasm has two tools MCP has not. Two wrong answers it found are filed for the engine: two includes with the same `as`, and a multi-document file's `expect:` and `decision:`.
