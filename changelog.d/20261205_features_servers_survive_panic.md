### Changed

- **A bug in Forge ends one request of `forge mcp` or `forge serve`, not the server.** The release build ended the whole process on a panic, so `forge mcp` was gone for the rest of the agent's session and `forge serve` dropped every request in flight. Now `forge mcp` answers that `tools/call` with an error that says it is a bug, what went wrong and where to report it, and `forge serve` answers 500 with the same message; each goes on serving. A command still exits on a bug. The download is about 1 MB larger (ADR-089).
