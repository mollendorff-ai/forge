# 06 - Interfaces

The four ways into the engine: the command line, the MCP server, the REST API and the browser. Each is a thin layer over the same `*_core` functions ([01](01-COMPONENT-ARCHITECTURE.md#one-core-four-doors)). This page covers the command line, MCP and the browser; the REST API has its own page, [08](08-API-SERVER-ARCHITECTURE.md).

| Door | Started by | Transport | Code | User docs |
| --- | --- | --- | --- | --- |
| Command line | `forge <command>` | arguments, stdout and stderr, exit code | `src/main.rs`, `src/cli/` | `forge --help`, [FEATURES.md](../FEATURES.md) |
| MCP server | `forge mcp [--root DIR \| --any-path]` | MCP (JSON-RPC) over stdio, rmcp | `src/mcp/` | [docs/MCP.md](../MCP.md) |
| REST API | `forge serve [--root DIR] [--token ...]` | HTTP and JSON, axum | `src/api/` | [08](08-API-SERVER-ARCHITECTURE.md) |
| Browser | Forge Studio loads forge-wasm in a worker | `call(tool, request)`, JSON text both ways | `forge-wasm/src/lib.rs`, `studio/` | [studio/README.md](../../studio/README.md) |

## The command line

Its components, at C4 level 3 (the legend is in [00](00-OVERVIEW.md#reading-the-diagrams)):

```mermaid
flowchart TB
    user(["<b>Modeller, agent or program</b><br/>[Person]"]):::person
    subgraph clib["forge [Container: Rust, clap]"]
        main["<b>main</b><br/>[Component: src/main.rs]<br/>a Console on the process's streams;<br/>run_from's u8 as the exit code"]:::component
        run["<b>run_from</b><br/>[Component: src/cli/run.rs]<br/>parses, runs the command, prints a usage error;<br/>starts a server for mcp and serve"]:::component
        args["<b>Arguments</b><br/>[Component: src/cli/args.rs, args/options.rs; clap]<br/>every command, its flags, its --help"]:::component
        console["<b>Console</b><br/>[Component: src/cli/console.rs]<br/>output, messages, an answer,<br/>the width, colours"]:::component
        print["<b>Printing functions</b><br/>[Component: src/cli/commands/]<br/>call their command's core once,<br/>format its result"]:::component
        nocore["<b>Commands with no core</b><br/>[Component: upgrade.rs, update.rs, watch.rs]<br/>print as they work"]:::component
    end
    engine["<b>Engine library</b><br/>[Container, see 01]<br/>the cores; read_write_up for a .md"]:::container
    servers["<b>forge mcp, forge serve</b><br/>[Containers, see below and 08]"]:::container
    files[("<b>Model files</b><br/>[External]")]:::external
    releases["<b>GitHub Releases</b><br/>[External]"]:::external

    user -- "arguments; output and exit code<br/>[process]" --> main
    main -- "run_from(args, console)" --> run
    run -- "Cli::try_parse_from" --> args
    run -- "command.run(console)" --> print
    run -- "runs" --> nocore
    run -- "starts<br/>[in process]" --> servers
    print & nocore -- "outln!, errln!" --> console
    print -- "calls the core<br/>[in process]" --> engine
    nocore -- "watch: parse_model, ArrayCalculator;<br/>upgrade: writer::in_place<br/>[in process]" --> engine
    nocore -- "upgrade, watch read and write<br/>[file system, notify]" --> files
    nocore -- "update asks<br/>[HTTPS]" --> releases
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class clib boundary
```

And one run, in time:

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

- **`run_from` is the whole program.** `main.rs` only builds a `Console` on the process's streams and turns `run_from`'s `u8` into the exit code. A test calls `run_from` with buffers (`cli::forge` in tests, which takes the colour codes out; a test of colours calls `run_from` on a `Console` of its own) and reads what a user would see, exit code included. AGENTS.md requires this: a test of the command line calls the same code in-process.
- **`Console` collects write failures.** A command writes with `outln!` and `errln!` as it would with `println!`; a failed write (a full disk, a closed pipe) is kept, later writes are skipped, and `finish` reports it once. So a command's code has no error path per line.
- **`--help` text is the manual.** Each command's `long_about` holds its examples: in `src/cli/args.rs`, but for `edit`, `game` and `insights`, whose argument types carry their own help (`src/cli/commands/edit.rs`, `game.rs`, `insights/print.rs`); `validation/repo` checks that the README's and docs' commands exist and print what they show.
- **A write-up is an input too.** `forge calculate` and `forge validate` read a file ending `.md` as a write-up and every other file as a model (`src/cli/commands/write_up.rs`, ADR-085); `--scenario` and `--plan` are refused for one, and `forge calculate --studio-link`, which adds Forge Studio links to a write-up, is refused for a model (`src/cli/run.rs`). [01](01-COMPONENT-ARCHITECTURE.md#a-write-up-is-an-input-of-calculate-and-validate) shows the flow.
- **The servers are commands too.** `forge mcp` and `forge serve` are arms of the same `Commands` enum; `starts_a_server` tells `main.rs` not to end quietly when a client disconnects.

## The MCP server

`forge mcp` serves the Model Context Protocol over stdin and stdout with the rmcp SDK (ADR-048). Each tool is a method with `#[tool(name = "forge_...", description = "...")]`; rmcp builds the tool list, the JSON schema of each request type (`src/mcp/types.rs`, `schemars`) and the routing. `ForgeMcpServer::call` (`src/mcp/server.rs`) is a second routing table, a `match` over the 24 names, through which REST runs every tool it serves ([08](08-API-SERVER-ARCHITECTURE.md)); a served tool missing from it fails REST's parity test.

Every path stays in one folder: `--root DIR`, or, without it, the folder the server starts in (`McpArgs::root`, `src/cli/run.rs`); `--any-path` lifts the limit. `tools/list` adds cache hints (`ttlMs`, `cacheScope`) for a client that asks with protocol 2026-07-28 or later.

```mermaid
flowchart TB
    client(["<b>AI agent</b><br/>[Person: through its client, Claude Code, ...]"]):::person
    subgraph mcpb["forge mcp [Container: Rust, rmcp, tokio]"]
        transport["<b>Transport</b><br/>[Component: src/mcp/mod.rs, run_stdio, serve_on]<br/>rmcp's stdio on a tokio runtime;<br/>the root McpArgs::root chose (src/cli/run.rs)"]:::component
        server["<b>ForgeMcpServer</b><br/>[Component: src/mcp/server.rs; rmcp ServerHandler]<br/>initialize with INSTRUCTIONS and the root,<br/>tools/list with cache hints, tools/call"]:::component
        model["<b>Model tools</b><br/>[Component: model_tools.rs]<br/>validate, calculate, edit,<br/>audit, export, import"]:::component
        analysis["<b>Analysis tools</b><br/>[Component: analysis_tools.rs]<br/>sensitivity, goal_seek, break_even, variance,<br/>compare, scenarios, tornado, game, insights"]:::component
        uncertainty["<b>Uncertainty tools</b><br/>[Component: uncertainty_tools.rs]<br/>simulate, decision_tree, real_options,<br/>bootstrap, bayesian"]:::component
        reference["<b>Reference tools</b><br/>[Component: reference_tools.rs]<br/>schema, functions, examples, templates;<br/>no model"]:::component
        writeups["<b>Write-ups</b><br/>[Component: src/mcp/server/write_ups.rs]<br/>calculate and validate on markdown<br/>or a .md file (ADR-085)"]:::component
        types["<b>Request types</b><br/>[Component: src/mcp/types.rs; serde, schemars]<br/>one struct per tool: its input schema"]:::component
        table["<b>Routing table</b><br/>[Component: ForgeMcpServer::call]<br/>a tool by its name, without rmcp"]:::component
    end
    rest["<b>forge serve</b><br/>[Container, see 08]"]:::container
    engine["<b>Engine library</b><br/>[Container, see 01]<br/>the cores; inline_model, path_root, receipts"]:::container
    files[("<b>Model files</b><br/>[External]")]:::external

    client -- "JSON-RPC<br/>[stdin and stdout]" --> transport
    transport -- "requests" --> server
    server -- "tools/call<br/>[rmcp's tool router]" --> model & analysis & uncertainty & reference
    model -- "a write-up" --> writeups
    model & analysis & uncertainty & reference -- "read their arguments as" --> types
    rest -- "a tool by name<br/>[in process, a blocking thread]" --> table
    table -- "calls the tool's method" --> model & analysis & uncertainty & reference
    model & analysis & uncertainty -- "resolve_model_input, then the core;<br/>the result as JSON text<br/>[in process]" --> engine
    reference -- "the core<br/>[in process]" --> engine
    writeups -- "read_write_up_with, inside the root<br/>[in process]" --> engine
    engine -- "reads, writes<br/>[file system]" --> files
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class mcpb boundary
```

A tool that reads a model:

1. turns its request into a path with `resolve_model_input`: `file_path`, which with a root is resolved against it when relative and refused, with every file it includes, when outside it (`Root::model`, `src/path_root.rs`); or `content` and `includes` written to a temporary folder (`inline_model.rs`, ADR-049: a sandboxed client cannot share files with the server), where an include must be a plain relative path, with no `..`, drive or absolute path. Most tools call the field `file_path`; `forge_export` calls it `yaml_path`, and `forge_variance` takes two models, `budget_path` or `budget_content` and `actual_path` or `actual_content`. `forge_import` takes two paths and no model text; the reference tools read no model;
2. calls the command's core (`forge_break_even` is `goal_seek_core` with a target of 0);
3. serializes the result with `serde_json`, rounding numbers to 15 digits (`precision::Rounded`), and for inline content with results written back, adds the calculated file's text as `calculated_content`. Some tools reshape the result first: `forge_bootstrap` gives nine percentiles in place of every resample, `forge_scenarios` and `forge_compare` their own JSON (`scenarios_json`, `comparison_json`), and `forge_insights` takes the temporary folder out of the commands it names.

`forge_simulate` takes `decision`, true unless sent false (a seek sends none), and gives a model's `decision:` figures under `monte_carlo_results.decision` ([09](09-ANALYSIS-ENGINES.md#a-decision-on-the-draws)).

`forge_calculate` and `forge_validate` take a write-up, as `markdown` or a `.md` `file_path` (`src/mcp/server/write_ups.rs`, ADR-085). Their request type gains one field and no tool is added, so `the_tool_list_stays_short` still holds; with `--root`, each model a link names must be inside it too. REST's `/api/v1/calculate` and `/api/v1/validate` are handlers of their own and call the same function, so they take it too.

`forge_decision_tree` takes `vary` (`node.branch`), as `forge decision-tree --vary` does, through `decision_tree_vary_core`; REST has it through the request type, and forge-wasm's `decision_tree`, which Studio's tree card calls, takes it too (ADR-084, [09](09-ANALYSIS-ENGINES.md#section-engines)). `forge_game` takes `plan`, as the what-if tools do (ADR-076, addendum).

A tool that fails answers its error text (`isError`), never a panic or a closed connection. A bug's panic in a call ends that call alone (ADR-089): `ForgeMcpServer::call_tool` runs the tool router's call under `futures-util`'s `catch_unwind`, answers a JSON-RPC `internal_error` that says it stopped on a bug in Forge, with the panic's message and where to report it (`stopped` in `src/mcp/server.rs`), and goes on serving. `forge serve` answers such a request with `500` ([08](08-API-SERVER-ARCHITECTURE.md#endpoints)). The release profile unwinds for this; the engine catches nothing, only each server's edge does. A command still exits on a panic, with code 101. Arguments that are not the tool's request, or a name that is no tool, are a JSON-RPC `invalid_params` error from rmcp. The server's instructions (`INSTRUCTIONS` in `src/mcp/server.rs`) tell an agent how to start a model; a test checks the number of tools it lists, and CI's `mcp-smoke` job runs the built binary over a real stdio session.

## The browser: forge-wasm and Forge Studio

Forge Studio calculates nothing itself: every number on the page is an answer from forge-wasm, which runs the same cores in WebAssembly (ADR-055, ADR-056). Its page and its worker, at C4 level 3, in one diagram since neither does anything without the other:

```mermaid
flowchart TB
    modeller(["<b>Modeller</b><br/>[Person]"]):::person
    subgraph pageb["Studio page [Container: HTML, JavaScript modules]"]
        app["<b>Page</b><br/>[Component: studio/app.js, index.html]<br/>the six views' routing and layout,<br/>the YAML editor, storage, events"]:::component
        state["<b>State</b><br/>[Component: studio/state.js]<br/>the page's state and what every view<br/>reads of it; the function list, the templates"]:::component
        views["<b>Views</b><br/>[Component: answer.js, cards.js, edit.js, chance.js,<br/>newmodel.js, grid.js, analyze.js]<br/>the answer card, the Model view's cards,<br/>a formula edited, an element added or deleted,<br/>a chance asked of a result, a new model's first line,<br/>the grid, the Analyze view"]:::component
        cards["<b>Cards</b><br/>[Component: uncertain.js, games.js, gameedit.js, analyses.js,<br/>bayesscenario.js, insights.js, decision.js, drivers.js, templates.js]<br/>draw a tool's answer; call Forge through<br/>the call the page passes them"]:::component
        tools["<b>Tools view</b><br/>[Component: studio/tools.js]<br/>the MCP tools on the open files"]:::component
        link["<b>Links</b><br/>[Component: studio/link.js]<br/>a model after the # (ADR-080)"]:::component
        guide["<b>Guidance</b><br/>[Component: sets.js, help.js, suggest.js]<br/>a set's questions, help, suggestions"]:::component
        display["<b>Display</b><br/>[Component: format.js, text.js, refusal.js]<br/>rounding for the screen, escaping,<br/>a refusal in a sentence; no number derived"]:::component
        client["<b>Forge client</b><br/>[Component: studio/forge.js]<br/>one promise per call:<br/>the page's only way to a number"]:::component
    end
    subgraph workerb["Forge worker [Container: forge-wasm in a Web Worker]"]
        worker["<b>Worker</b><br/>[Component: studio/worker.js]<br/>loads forge-wasm; {id, tool, request} in,<br/>the JSON text of call out"]:::component
        wcall["<b>call</b><br/>[Component: forge-wasm/src/lib.rs, call, run, run_on_files]<br/>the tool by its name (TOOLS); the request's files<br/>in memory for the call (with_files_in_memory)"]:::component
        own["<b>Tools run their own way</b><br/>[Component: model, edit, import, probability_seek, report]<br/>model, the one browser-only tool (parse_model);<br/>edit and import before the files in memory;<br/>two tools that are not MCP's"]:::component
    end
    engine["<b>Engine library</b><br/>[Container, see 01]<br/>built without cli, with excel"]:::container
    store[("<b>Studio's storage</b><br/>[Container: localStorage]")]:::container
    sw["<b>Offline cache</b><br/>[Container: studio/sw.js]"]:::container
    pages["<b>GitHub Pages</b><br/>[External]"]:::external
    sheet["<b>Spreadsheet</b><br/>[External]"]:::external

    modeller -- "views, edits, opens a link<br/>[browser]" --> app
    app -- "loads its files, offline too<br/>[fetch, Cache API]" --> sw
    sw -- "fetches the page's files<br/>[HTTPS]" --> pages
    app -- "shows, passes call<br/>[in process]" --> cards & tools & link & guide & display
    app -- "draws<br/>[in process]" --> views
    views -- "reads, sets" --> state
    app -- "reads, sets" --> state
    views -- "edit, simulate, the Analyze tools<br/>(edit.js, chance.js, analyze.js)" --> client
    state -- "functions, templates" --> client
    app -- "keeps the open files" --> store
    app -- "call(tool, request)" --> client
    client -- "{id, tool, request}<br/>[postMessage]" --> worker
    worker -- "call(tool, request)<br/>[WebAssembly]" --> wcall
    wcall -- "model, edit, import,<br/>probability_seek, report" --> own
    wcall -- "the cores, files in memory<br/>[in process]" --> engine
    own -- "parse_model, edit_files, the cores<br/>[in process]" --> engine
    app -- "downloads a workbook, opens one<br/>[.xlsx]" --> sheet
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class pageb,workerb boundary
```

And one call, in time:

```mermaid
sequenceDiagram
    participant Page as studio/analyze.js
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

- **One function.** `call(tool, request)` takes the tool's name and JSON text, and returns JSON text. `TOOLS` in `forge-wasm/src/lib.rs` lists them: the MCP tools' names without `forge_`, and two that are not MCP tools, `probability_seek` (MCP's `forge_simulate` with `seek`) and `report` (`report_core`, which Studio shows); `STUDIO_TOOLS` adds `model`, the parsed structure Studio draws its cards from, which reads the model with `parse_model` and no core. Its `outputs` (the scalars `monte_carlo:` asks the simulation about) and `objective` (the scalar `decision:` chooses by) are the rows of the answer card the Model view opens on (`studio/answer.js`, ADR-077's addendum of 2026-12-06).
- **The decision.** `simulate` takes the same `decision` argument (true unless false; a value that is not true or false is refused). Studio's ranges send `decision: false`, and its simulate card draws the figures (`studio/decision.js`).
- **Files in memory, not on disk.** The request's `files` map (the main model and every file it includes, by the path written in `_includes`) is held in a thread-local for the length of the call (`src/parser/memory.rs`). `parse_model` and `read_model_text` read from it, so every core runs unchanged. Nothing is written back: Studio's changes to the YAML text are forge-wasm's `edit` (ADR-075) and calls `calculate` again.
- **A refusal in Forge's words.** A rejected promise carries Forge's message as `edit` words it for a command line (`Validation error: delete assumptions.price_per_dozen: Forge refuses the model with this change: ...`). `studio/refusal.js` drops that wrapping and keeps every other word: the failed formula's message first, the other failures as a list, the names not calculated folded under it, and for a delete which formulas use the name (`months.revenue uses price_per_dozen`), each a link to its card. The formula editor, the Add form, Delete, an input's value and Make uncertain show it; a game's editor shows the message whole. It reads text and derives no number (`studio/tests/refusal.mjs`).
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
| Arguments | `src/cli/args.rs` | `src/mcp/types.rs` | `src/api/handlers.rs` for the five own endpoints; the other 20 take the tool's arguments, made in `src/api/tools.rs` (ADR-081) | `run_on_files` in `forge-wasm/src/lib.rs` | `studio/tools.js` (Tools view) |
| Model from text | no | `content`, `includes` | `content`, `includes` | `files` | the open set |
| Writes the file | `calculate`: yes, unless `--dry-run`, `--scenario` or `--plan`; `edit`: unless `--dry-run` | as the command line for a `file_path`; never for `content`; `export` only with `excel_path`; `import` always | as MCP | never | never (edits text) |
| Listed in | `forge --help` | the tool count test, [MCP.md](../MCP.md) | [08](08-API-SERVER-ARCHITECTURE.md) | `TOOLS` | [studio/README.md](../../studio/README.md) |

[10](10-EXTENDING-FORGE.md#add-a-command) is the checklist.
