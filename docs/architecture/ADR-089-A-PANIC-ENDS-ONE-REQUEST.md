# ADR-089: A Panic Ends One Request, Not the Server

**Status:** Proposed (2026-12-05) by the features lane, and built in the same pull request; waits for the maintainer's acceptance
**Date:** 2026-12-05
**For:** roadmap F-SERVERS-SURVIVE-PANIC, filed on the maintainer's decision for E-SC-FUZZING (Forge lets a panic crash and catches none in the engine)

---

## Context

Forge lets a panic crash, the Erlang way: the engine catches none, and a bug ends what met it. In Erlang what crashes is one small process, and a supervisor starts it again. In Forge the release profile had `panic = "abort"`, so a panic ended the whole process:

- a command (`forge calculate`) ends alone, which is right;
- `forge mcp` ends for the rest of the agent's session, and nothing restarts it;
- `forge serve` ends with every request in flight, other clients' too.

The engine keeps no state between requests (each reads its model, calculates and answers), so a request that met a bug can be lost alone without harming the next one.

## Decision

1. **A panic ends one request and never a server.** A command still exits on one, with Rust's exit code 101 and the panic's message. The engine still catches nothing: what catches is each server's edge, the one place that knows what a request is.
2. **The release profile unwinds** (`panic = "unwind"` in `[profile.release]`), so that a panic can be stopped at that edge. Forge is one binary: the commands and the two servers are its subcommands, so the setting is the binary's. The `wasm` profile keeps `panic = "abort"`: the browser's module serves no one else.
3. **`forge serve`** answers a request that panicked with 500 and `{"success": false, "error": ...}`, by tower-http's `CatchPanicLayer` (a library before code of our own), the outermost layer but CORS. Without it hyper would drop that connection and the client would see no answer.
4. **`forge mcp`** answers a `tools/call` that panicked with a JSON-RPC error, and goes on serving. A tool's call is where the engine runs; `initialize` and `tools/list` run none of it (the list is a ready future), so they are not wrapped. rmcp runs each request in a task of its own, so with unwinding the server would survive anyway, but the client would get no answer and wait for its own timeout. `ForgeMcpServer::call_tool` runs the tool router's call under `futures-util`'s `catch_unwind` (already in the tree through tower-http) and turns a panic into `internal_error`.
5. **The message says it is a bug, what the panic said, and where to report it:** `forge_simulate stopped on a bug in Forge (<the panic's message>). The server goes on serving; please report the request at https://github.com/mollendorff-ai/forge/issues`. Over REST the subject is "The request".

## What it costs

Measured on 2026-12-05 on `x86_64-unknown-linux-gnu`, `FORGE_RELEASE=1 cargo build --release --bin forge` of main at e000b203, the binary as the release job packs it (`tar -czf`):

| `panic` | Binary (bytes) | `.tar.gz` (bytes) |
| --- | --- | --- |
| `"abort"` | 16,788,880 | 6,890,510 |
| `"unwind"` | 18,663,488 (+11.2%) | 7,874,697 (+14.3%) |
| `"unwind"`, with this ADR's layer and `call_tool` | 18,678,048 (+11.3%) | 7,879,030 (+14.3%) |

The other four targets of the release job (two musl Linux, two macOS, Windows) were not built here; unwinding tables grow each by a similar share.

Speed: unwinding costs nothing until a panic happens (the tables are read only then).

## Why not the others

- **Keep `abort`, and let the client restart the server.** An MCP client does not restart a server that died (Claude Code reports it failed for the rest of the session), and every REST client in flight loses its request.
- **A supervisor process** (a parent that starts `forge mcp` again): the client's connection is the child's stdin and stdout, so a new child is a new session the client never initialized.
- **`catch_unwind` in the engine.** The engine catches nothing (E-SC-FUZZING): a bug is found where it happens, not hidden where it is called.
- **A profile of its own for the servers.** The servers are subcommands of the one binary; a second binary would be a second download.

## Limits

- A panic while a tool writes a file can leave that file half written, as a crash did before. The `.bak` that `forge_edit` keeps is not touched by this.
- A tool's work that loops forever is not a panic: the client's timeout is still the only end.
- A REST tool runs in `spawn_blocking`; its panic is resumed on the request's task (`resume_unwind`), so the layer reads the panic's own message.
- The message goes to the client, as Forge's other errors do (which name a model's path); behind `--host` and a token it goes to that token's holder.
- A panic in the task that serves the MCP connection itself (rmcp's, not Forge's code) still ends `forge mcp`.
