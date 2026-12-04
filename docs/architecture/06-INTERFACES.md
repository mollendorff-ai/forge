# 06 - Interfaces

The four ways into the engine: the command line, the MCP server, the REST API and the browser. Each is a thin layer over the same `*_core` functions ([01](01-COMPONENT-ARCHITECTURE.md#one-core-four-doors)). This page covers the command line, MCP and the browser; the REST API has its own page, [08](08-API-SERVER-ARCHITECTURE.md).

| Door | Started by | Transport | Code | User docs |
| --- | --- | --- | --- | --- |
| Command line | `forge <command>` | arguments, stdout and stderr, exit code | `src/main.rs`, `src/cli/` | `forge --help`, [FEATURES.md](../FEATURES.md) |
| MCP server | `forge mcp [--root DIR \| --any-path]` | MCP (JSON-RPC) over stdio, rmcp | `src/mcp/` | [docs/MCP.md](../MCP.md) |
| REST API | `forge serve [--root DIR] [--token ...]` | HTTP and JSON, axum | `src/api/` | [08](08-API-SERVER-ARCHITECTURE.md) |
| Browser | Forge Studio loads forge-wasm in a worker | `call(tool, request)`, JSON text both ways | `forge-wasm/src/lib.rs`, `studio/` | [studio/README.md](../../studio/README.md) |

## The command line

```mermaid
sequenceDiagram
    participant OS as the process
    participant Main as main.rs
    participant Run as cli::run_from (run.rs)
    participant Clap as cli::args (clap)
    participant Cmd as cli::commands::<command>
    participant C as Console

    OS->>Main: args, stdin, stdout, stderr
    Main->>C: Console::new(stdout, stderr, stdin), width, colours
    Main->>Run: run_from(args, console)
    Run->>Clap: Cli::try_parse_from(args)
    alt wrong arguments, --help, --version
        Clap-->>Run: clap error
        Run->>C: usage or help
        Run-->>Main: exit code 2 (0 for help and version)
    else parsed
        Run->>Cmd: command.run(console)
        Cmd->>C: outln!, errln!
        Cmd-->>Run: Ok or Err
        Run->>C: "Error: ..." on Err
        Run->>C: finish(): did every write succeed?
        Run-->>Main: exit code 0 or 1
    end
```

The parts that make the command line testable without starting a process:

- **`run_from` is the whole program.** `main.rs` only builds a `Console` on the process's streams and turns `run_from`'s `u8` into the exit code. A test calls `run_from` with buffers (`cli::forge` in tests) and reads exactly what a user would see, colours and exit code included. CLAUDE.md requires this: a test of the command line calls the same code in-process.
- **`Console` collects write failures.** A command writes with `outln!` and `errln!` as it would with `println!`; a failed write (a full disk, a closed pipe) is kept, later writes are skipped, and `finish` reports it once. So a command's code has no error path per line.
- **`--help` text is the manual.** Each command's `long_about` holds its examples: in `src/cli/args.rs`, but for `edit`, `game` and `insights`, whose argument types carry their own help (`src/cli/commands/edit.rs`, `game.rs`, `insights/print.rs`); `validation/repo` checks that the README's and docs' commands exist and print what they show.
- **A write-up is an input too.** `forge calculate` and `forge validate` read a file ending `.md` as a write-up and every other file as a model (`src/cli/commands/write_up.rs`, ADR-085); `--scenario` and `--plan` are refused for one, and `forge calculate --studio-link`, which adds Forge Studio links to a write-up, is refused for a model (`src/cli/run.rs`). [01](01-COMPONENT-ARCHITECTURE.md#a-write-up-is-an-input-of-calculate-and-validate) shows the flow.
- **The servers are commands too.** `forge mcp` and `forge serve` are arms of the same `Commands` enum; `starts_a_server` tells `main.rs` not to end quietly when a client disconnects.

## The MCP server

`forge mcp` serves the Model Context Protocol over stdin and stdout with the rmcp SDK (ADR-048). Each tool is a method with `#[tool(name = "forge_...", description = "...")]`; rmcp builds the tool list, the JSON schema of each request type (`src/mcp/types.rs`, `schemars`) and the routing. `ForgeMcpServer::call` (`src/mcp/server.rs`) is a second routing table, a `match` over the 24 names, through which REST runs every tool it serves ([08](08-API-SERVER-ARCHITECTURE.md)); a served tool missing from it fails REST's parity test.

Every path stays in one folder: `--root DIR`, or, without it, the folder the server starts in (`McpArgs::root`, `src/cli/run.rs`); `--any-path` lifts the limit. `tools/list` adds cache hints (`ttlMs`, `cacheScope`) for a client that asks with protocol 2026-07-28 or later.

```mermaid
flowchart LR
    client["AI client<br/>(Claude Code, Claude Desktop, ...)"] -- "JSON-RPC over stdio" --> rmcp["rmcp: tools/list,<br/>tools/call"]
    rmcp --> server["ForgeMcpServer<br/>(src/mcp/server.rs)"]
    server --> m["model_tools.rs<br/>validate, calculate, edit,<br/>audit, export, import"]
    server --> a["analysis_tools.rs<br/>sensitivity, goal_seek, break_even,<br/>variance, compare, scenarios,<br/>tornado, game, insights"]
    server --> u["uncertainty_tools.rs<br/>simulate, decision_tree,<br/>real_options, bootstrap, bayesian"]
    server --> r["reference_tools.rs<br/>schema, functions, examples,<br/>templates"]
    m & a & u --> resolve["resolve_model_input<br/>file_path, or content + includes<br/>(inline_model.rs, path_root.rs)"]
    resolve --> cores["*_core functions"]
    m -- "import: two paths,<br/>each checked against the root" --> cores
    r -- "no model" --> cores
```

A tool that reads a model:

1. turns its request into a path with `resolve_model_input`: `file_path`, which with a root is resolved against it when relative and refused, with every file it includes, when outside it (`Root::model`, `src/path_root.rs`); or `content` and `includes` written to a temporary folder (`inline_model.rs`, ADR-049: a sandboxed client cannot share files with the server), where an include must be a plain relative path, with no `..`, drive or absolute path. Most tools call the field `file_path`; `forge_export` calls it `yaml_path`, and `forge_variance` takes two models, `budget_path` or `budget_content` and `actual_path` or `actual_content`. `forge_import` takes two paths and no model text; the reference tools read no model;
2. calls the command's core (`forge_break_even` is `goal_seek_core` with a target of 0);
3. serializes the result with `serde_json`, rounding numbers to 15 digits (`precision::Rounded`), and for inline content with results written back, adds the calculated file's text as `calculated_content`. Some tools reshape the result first: `forge_bootstrap` gives nine percentiles in place of every resample, `forge_scenarios` and `forge_compare` their own JSON (`scenarios_json`, `comparison_json`), and `forge_insights` takes the temporary folder out of the commands it names.

`forge_simulate` takes `decision`, true unless sent false (a seek sends none), and gives a model's `decision:` figures under `monte_carlo_results.decision` ([09](09-ANALYSIS-ENGINES.md#a-decision-on-the-draws)).

`forge_calculate` and `forge_validate` take a write-up, as `markdown` or a `.md` `file_path` (`src/mcp/server/write_ups.rs`, ADR-085). Their request type gains one field and no tool is added, so `the_tool_list_stays_short` still holds; with `--root`, each model a link names must be inside it too. REST's `/api/v1/calculate` and `/api/v1/validate` are handlers of their own and call the same function, so they take it too.

`forge_decision_tree` takes `vary` (`node.branch`), as `forge decision-tree --vary` does, through `decision_tree_vary_core`; REST has it through the request type, and forge-wasm's `decision_tree`, which Studio's tree card calls, takes it too (ADR-084, [09](09-ANALYSIS-ENGINES.md#section-engines)). `forge_game` takes `plan`, as the what-if tools do (ADR-076, addendum).

A tool that fails answers its error text (`isError`), never a panic or a closed connection; arguments that are not the tool's request, or a name that is no tool, are a JSON-RPC `invalid_params` error from rmcp. The server's instructions (`INSTRUCTIONS` in `src/mcp/server.rs`) tell an agent how to start a model; a test checks the number of tools it lists, and CI's `mcp-smoke` job runs the built binary over a real stdio session.

## The browser: forge-wasm and Forge Studio

Forge Studio calculates nothing itself: every number on the page is an answer from forge-wasm, which runs the same cores in WebAssembly (ADR-055, ADR-056).

```mermaid
sequenceDiagram
    participant Page as studio/app.js
    participant F as studio/forge.js
    participant W as studio/worker.js
    participant Wasm as forge-wasm call()
    participant Mem as parser::with_files_in_memory
    participant Core as *_core

    Page->>F: call("simulate", {files, main, iterations, seed})
    F->>W: postMessage({id, tool, request: JSON text})
    W->>Wasm: call(tool, request)
    Wasm->>Wasm: parse JSON, check the tool name and main
    Wasm->>Mem: run with files as a map
    Mem->>Core: simulate_core(Path::new(main), ...)
    Core-->>Mem: SimulationResult
    Mem-->>Wasm: (files cleared)
    Wasm-->>W: {"ok": result} or {"error": message}, as JSON text
    W-->>F: postMessage({id, answer})
    F-->>Page: Promise resolved with result, or rejected with Forge's message
```

- **One function.** `call(tool, request)` takes the tool's name and JSON text, and returns JSON text. `TOOLS` in `forge-wasm/src/lib.rs` lists them: the MCP tools' names without `forge_`, and two that are not MCP tools, `probability_seek` (MCP's `forge_simulate` with `seek`) and `report` (`report_core`, which Studio shows); `STUDIO_TOOLS` adds `model`, the parsed structure Studio draws its cards from, which reads the model with `parse_model` and no core.
- **The decision.** `simulate` takes the same `decision` argument (true unless false; a value that is not true or false is refused). Studio's ranges send `decision: false`, and its simulate card draws the figures (`studio/decision.js`).
- **Files in memory, not on disk.** The request's `files` map (the main model and every file it includes, by the path written in `_includes`) is held in a thread-local for the length of the call (`src/parser/memory.rs`). `parse_model` and `read_model_text` read from it, so every core runs unchanged. Nothing is written back: Studio's changes to the YAML text are forge-wasm's `edit` (ADR-075) and calls `calculate` again.
- **A worker.** A long simulation runs off the page's thread; `forge.js` matches answers to requests by `id`.
- **The same answers.** CI's `forge-wasm` job runs every case of `forge-wasm/tests/cases.json` through the WebAssembly module in Node and natively, and fails on any difference; Studio's screen tests compare what the page shows with `forge calculate` run natively ([07](07-TESTING-ARCHITECTURE.md#webassembly-and-studio)).
- **A budget.** The gzipped module must stay under the ceiling of ADR-070; the CI summary prints its size.

- **A model in a link.** `studio/link.js` opens a model from the part of an address after `#`: `name=`, `yaml=` (percent-encoded text) and `gzip=` (gzipped, base64url), the first file the main one (ADR-080). A fragment never reaches a server, so the model stays in the tab; the query carries only `?example=` and `&model=`. A fragment is read whole or not at all, and Studio asks before it replaces files that are the person's own. `studio/tests/link.mjs` fails if any request carries part of a model.
- **A policy.** `studio/index.html` has a Content Security Policy that limits scripts, workers and every request to the page's own address, so a missed escape cannot run a script or send a model elsewhere. A feature that needs another origin changes the policy in an ADR.

What the page itself owns (views, editing a line of YAML, suggestions, offline caching) is in [studio/README.md](../../studio/README.md#how-it-is-built).

## Keeping the doors in step

A change to a command touches each door that exposes it. The table says what each door has, so nothing is left behind:

| Concern | Command line | MCP | REST | forge-wasm | Studio |
| --- | --- | --- | --- | --- | --- |
| Arguments | `src/cli/args.rs` | `src/mcp/types.rs` | `src/api/handlers.rs` for the five own endpoints; the other 19 take the tool's arguments, made in `src/api/tools.rs` (ADR-081) | `run_on_files` in `forge-wasm/src/lib.rs` | `studio/tools.js` (Tools view) |
| Model from text | no | `content`, `includes` | `content`, `includes` | `files` | the open set |
| Writes the file | `calculate`: yes, unless `--dry-run`, `--scenario` or `--plan`; `edit`: unless `--dry-run` | as the command line for a `file_path`; never for `content`; `export` only with `excel_path`; `import` always | as MCP | never | never (edits text) |
| Listed in | `forge --help` | the tool count test, [MCP.md](../MCP.md) | [08](08-API-SERVER-ARCHITECTURE.md) | `TOOLS` | [studio/README.md](../../studio/README.md) |

[10](10-EXTENDING-FORGE.md#add-a-command) is the checklist.
