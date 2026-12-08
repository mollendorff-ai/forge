# ADR-087: The C4 Diagrams: Four Surfaces Around One Engine, Each Drawn to Level 3

**Status:** Accepted (2026-12-04) by the architecture lane, as the design roadmap A-C4-PAGES draws from; the maintainer may revise it. Built 2026-12-05 (A-C4-PAGES): the seven diagrams of section 5 and the legend are on pages 00, 01, 06 and 08
**Date:** 2026-12-04
**Decided by:** the maintainer asked for the C4 levels 1 to 3, with a level 3 for each surface and the engine drawn once (roadmap A-C4-DESIGN, 2026-12-04); the boundaries and the notation are Claude's, in a session configured for Opus 5.5
**For:** roadmap A-C4-DESIGN and A-C4-PAGES. It changes no decision of ADR-047 (one core under every surface), ADR-055 (forge-wasm) or ADR-081 (every tool over REST): it draws them

---

## Context

[00 - Overview](00-OVERVIEW.md) has C4 level 1 (system context) and level 2 (containers) in Mermaid's C4 notation (`C4Context`, `C4Container`). [01 - Components](01-COMPONENT-ARCHITECTURE.md) has a flowchart of the engine's modules with the four surfaces on top, which is level 3 for the engine and nothing for the surfaces. A reader of [06](06-INTERFACES.md) or [08](08-API-SERVER-ARCHITECTURE.md) learns what each surface adds to the engine from prose alone: the command line's arguments and console, the MCP server's tool groups and its routing table, the REST server's guards and its two kinds of endpoint, Studio's page and its worker.

Two things make the boundaries less obvious than the folders suggest:

- **The commands' cores live beside the printing functions.** `calculate_core`, `simulate_core` and the others are in `src/cli/commands/`, next to the functions that print them, but they build without the `cli` feature and run in all four surfaces (ADR-047, ADR-055). The folder `src/cli/` is not the command line's boundary.
- **One surface runs another's code.** `forge serve` serves every tool that has no endpoint of its own through `ForgeMcpServer::call` (`src/mcp/server.rs`, ADR-081), so the MCP server's tools run in the REST server's process. And `receipts`, `inline_model` and `path_root` are in the crate under the `cli` feature, shared by three surfaces but not by the browser.

C4 draws what runs where, not how folders are arranged, so these decisions are about which element each piece of code is.

## Decision

### 1. The notation: Mermaid flowcharts in C4's shapes, not Mermaid's C4 diagrams

Every C4 diagram is a `flowchart` with C4's element kinds as `classDef`s, the same on every diagram:

| Kind | Shape | Class (fill, text) |
| --- | --- | --- |
| Person | stadium `(["..."])` | `person`: `#08427b`, white |
| Software system (Forge, at level 1) | rectangle | `system`: `#1168bd`, white |
| Container | rectangle; a store is a cylinder `[("...")]` | `container`: `#438dd5`, white |
| Component | rectangle | `component`: `#85bbf0`, black |
| Outside Forge (a system, a store, a person's tool) | rectangle or cylinder | `external`: `#999999`, white |
| Boundary (Forge, a container) | `subgraph` | `boundary`: no fill, dashed grey border |

Each element's label is C4's three lines: `<b>Name</b><br/>[Kind: technology]<br/>what it does`. Each arrow's label is what passes and, in brackets, how: `"calls calculate_core<br/>[in process]"`. An arrow between two components of one container may leave out the brackets: it is in process. Arrows point from the caller to what it calls, as in 01.

**Why not `C4Context` and `C4Container`.** Mermaid marks its C4 diagrams experimental; their layout is fixed (`UpdateLayoutConfig` only sets how many shapes a row holds), relations cross elements, and page 00 already leaves Studio's arrow out "to keep them readable". A flowchart lays out by its edges, takes `subgraph` boundaries, and is the notation of every other diagram in these pages, so one reader and one checker (`validation/mermaid/check.mjs`) cover them all. The cost is that the kinds are a convention rather than syntax: the legend says it once (decision 6). A sample in this notation renders in Mermaid 12.3.0, the version the checker pins.

### 2. Level 1, the system context

Forge is one software system. Around it:

- **People**: a modeller (writes and reads models, at a terminal or in Studio); an AI agent (writes models and asks questions, through MCP or the command line, started by its client); a program (a scheduled job, CI, or a service over HTTP); a Rust developer who embeds the crate (`docs/EMBEDDING.md`).
- **Outside systems**: the model files in a git working tree (YAML models, Markdown write-ups, `.xlsx` workbooks); a spreadsheet application (opens what Forge exports, gives what Forge imports); GitHub Releases (the binaries, `install.sh`, what `forge update` downloads) and GitHub Pages (Forge Studio, at <https://forge.mollendorff.ai/>); crates.io (the crate).

Forge holds no state of its own, as page 00 says, so there is no database at this level.

### 3. Level 2, the containers

A container runs, or ships, on its own. Inside Forge's boundary:

| Container | Technology | Code | Runs |
| --- | --- | --- | --- |
| `forge` command line | Rust, clap | `src/main.rs`, `src/cli/` (arguments, `run_from`, the console, the printing functions) | one process per command |
| `forge mcp` | Rust, rmcp, tokio; JSON-RPC over stdio | `src/mcp/` | a process the AI client starts and talks to until it ends |
| `forge serve` | Rust, axum, tokio; HTTP | `src/api/` | a process that listens until stopped |
| Forge Studio page | HTML, JavaScript modules | `studio/*.js`, `studio/index.html` | a browser tab |
| Forge worker | forge-wasm (WebAssembly) in a Web Worker | `studio/worker.js`, `forge-wasm/src/lib.rs` | a background thread of the tab |
| Offline cache | a service worker | `studio/sw.js` | the browser, between visits |
| Studio's storage | `localStorage` (store) | `studio/app.js` (its modules keep none) | the browser |
| Engine library | Rust crate `mollendorff-forge` | `src/` less the command line's, MCP's and REST's own code | compiled into the four Rust containers; on crates.io on its own |

The three native containers are one binary: `run_from` starts the servers for `forge mcp` and `forge serve` (`starts_a_server`, `src/cli/run.rs`). The diagram says so on their boundary, as "one binary, `forge`", and draws them as three containers because each runs on its own, for a different user, over a different channel.

**The engine is a container here, though C4 calls a library a component.** It ships on its own (crates.io, `docs/EMBEDDING.md`) and an embedding program runs it in its own process, and drawing it once at level 2 is what lets each level 3 draw it as one box. Its arrows from the four Rust containers say "compiled in; calls the cores [in process]".

Relations: the modeller runs the command line and opens Studio; the agent's client starts `forge mcp` (and an agent may run commands); a program runs commands or calls `forge serve`; a Rust program calls the engine; the command line, `forge mcp` and `forge serve` call the engine; the engine reads and writes the model files (native builds; in the worker the files are in memory); Studio's page posts `{tool, request}` to the worker, which calls forge-wasm's `call`, which calls the engine; the page keeps its files in Studio's storage; the offline cache serves the page's files; GitHub Pages serves Studio, GitHub Releases delivers the binary (and `forge update` asks it); the spreadsheet opens and gives workbooks.

### 4. Level 3, one diagram for each surface and one for the engine

Each surface's level 3 draws its own components inside its container's boundary and the engine as **one box**, `Engine library (see 01)`, with each arrow to it naming the functions called. The engine's own components are drawn once, in 01. A component another surface owns is drawn as a box outside the boundary, named with its owner, never with its insides.

#### 4a. The command line (page 06)

| Component | Code | What it does |
| --- | --- | --- |
| `main` | `src/main.rs` | Builds a `Console` on the process's streams, turns `run_from`'s `u8` into the exit code |
| `run_from` | `src/cli/run.rs` | Parses the arguments, runs the command, prints a usage error; starts a server for `mcp` and `serve` |
| Arguments | `src/cli/args.rs`, `src/cli/args/options.rs` (clap) | Every command, its flags and its `--help` |
| Console | `src/cli/console.rs` | Output, messages, the answer to a question, the terminal's width, colours |
| Printing functions | `src/cli/commands/` (`calculate`, `simulate`, `game`, ...) | Call their command's core once and format its result on the console |
| Commands with no core | `upgrade.rs`, `update.rs`, `watch.rs` in `src/cli/commands/` | Print as they work; `update` asks GitHub Releases, `watch` watches the files (notify) |

Outside the boundary: the engine (the cores; `read_write_up` of `receipts` for a `.md`); `forge mcp` and `forge serve` (started by `run_from`); the model files; GitHub Releases. The person is the modeller, the agent or the program.

#### 4b. The MCP server (page 06)

| Component | Code | What it does |
| --- | --- | --- |
| Transport | `src/mcp/mod.rs` (`run_stdio`, `serve_on`) | rmcp's stdio transport on a tokio runtime; the root that `McpArgs::root` (`src/cli/run.rs`) chose: `--root`, the starting folder, or none with `--any-path` |
| `ForgeMcpServer` | `src/mcp/server.rs` | rmcp's `ServerHandler`: `get_info` (what `initialize` answers) with `INSTRUCTIONS` and the root, `tools/list` from the tool router (with cache hints from protocol 2026-07-28), `tools/call` |
| Tool groups | `src/mcp/server/model_tools.rs`, `analysis_tools.rs`, `uncertainty_tools.rs`, `reference_tools.rs` | Each tool a `#[tool]` method: arguments to a core's, the core's result to JSON text, a failure as tool text |
| Request types | `src/mcp/types.rs` | One struct per tool, `serde` and `schemars`: what `tools/list` gives as each input schema |
| Write-ups | `src/mcp/server/write_ups.rs` | `forge_calculate` and `forge_validate` on `markdown` or a `.md` file (ADR-085) |
| Routing table | `ForgeMcpServer::call` in `src/mcp/server.rs` | A tool by its name, without rmcp: what REST calls |

Outside: the AI client (JSON-RPC over stdin and stdout); the engine (the cores; `inline_model` for `content`, `path_root` for the root, `receipts`); the model files; `forge serve` (calls the routing table).

#### 4c. The REST server (page 08)

| Component | Code | What it does |
| --- | --- | --- |
| `serve` | `src/api/mod.rs` | The tokio runtime; calls `run_api_server` |
| Configuration | `ApiConfig` in `src/api/server.rs` | Refuses to start on an empty token, a host other than this machine without a token, CORS `*`, a bad origin, or a root that is not a folder; `build_router` checks it |
| Router and guards | `src/api/server.rs` | The routes; the Host check, the token on `/api/` only, CORS outside the guard, axum's 2 MB body limit; `serve_until` binds the address |
| Own handlers | `src/api/handlers.rs` | `/`, `/health`, `/version`; `validate`, `calculate`, `audit`, `export`, `import` with requests of their own (ADR-081 decision 4) |
| Tool routes | `src/api/tools.rs` (`routes`, `answer`) | `POST /api/v1/<tool>` for every other tool: the raw body on a blocking thread to the routing table |
| OpenAPI document | `src/api/tools.rs` (`openapi`) | `GET /api/v1/openapi.json`, built at start from the tools' schemas |

Outside: the program (HTTP, JSON); the MCP server's routing table and tools, drawn as one box `ForgeMcpServer::call (forge mcp's tools, see 06)`, which runs in this process; `write_ups` (the same box's module, for `calculate` and `validate` on a write-up); the engine (the five cores, `inline_model`, `path_root`); the model files.

#### 4d. The browser: Studio's page and the worker (page 06)

One diagram, with two container boundaries, since neither does anything without the other.

Studio page:

| Component | Code | What it does |
| --- | --- | --- |
| Page | `studio/app.js`, `studio/index.html` | The six views' routing and layout (Model, Analyze, Tools, Files, the grid, the YAML editor), storage and events |
| State | `studio/state.js` | The page's state and what every view reads of it: a name's group and leaf, a value as Forge answered it, the function list and the templates |
| Views | `answer.js`, `cards.js`, `edit.js`, `chance.js`, `newmodel.js`, `grid.js`, `analyze.js` | The answer card (ADR-077's addendum), the Model view's cards, a formula edited and an element added or deleted (Forge's `edit`), a chance asked of a result (`add_threshold`, then `simulate`), a new model's first line (a group and one input, since `edit` cannot add to an empty model; `app.js` opens it), the grid, the Analyze view |
| Forge client | `studio/forge.js` | The page's only way to a number: one promise per call to the worker |
| Cards | `uncertain.js`, `games.js`, `gameedit.js`, `analyses.js`, `bayesscenario.js`, `insights.js`, `decision.js`, `drivers.js`, `templates.js` | Draw a tool's answer; call Forge through the `call` the page passes them (of the page's modules, only `app.js`, `state.js`, `edit.js`, `chance.js` and `analyze.js` import `forge.js`; `app.js`, `edit.js` and `chance.js` send the edits) |
| Tools view | `studio/tools.js` | The MCP tools, run on the open files with the same arguments |
| Links | `studio/link.js` | A model after the `#` (ADR-080): read on load, written to share |
| Guidance | `sets.js`, `help.js`, `suggest.js` | A set's questions, the help sheets, suggestions while typing |
| Display | `format.js`, `text.js`, `refusal.js` | Rounding for the screen, colours, escaping, a refused change said in Forge's words without the command line's wrapping; no number derived |

Worker:

| Component | Code | What it does |
| --- | --- | --- |
| Worker | `studio/worker.js` | Loads forge-wasm; messages `{id, tool, request}` in, the JSON text of `call` out |
| `call` | `forge-wasm/src/lib.rs` (`call`, `run`, `run_on_files`) | The tool by its name (`TOOLS`); the files of the request held in memory (`with_files_in_memory`) for the length of the call |
| Tools run their own way | `forge-wasm/src/lib.rs` (`model`, `edit`, `import`, `probability_seek`, `report`) | Studio's `model`, the one browser-only tool, which reads `parse_model` (`STUDIO_TOOLS`); `edit` through `edit_files` and `import`, both before the request's files are put in memory; the two tools that are not MCP's |

Outside: the modeller; Studio's storage; the offline cache; GitHub Pages; the engine (built with `--no-default-features` and `excel`: no `receipts`, `inline_model` or `path_root`); the spreadsheet (a workbook downloaded or opened).

#### 4e. The engine (page 01), drawn once

| Component | Code | What it does |
| --- | --- | --- |
| Cores | `*_core` in `src/cli/commands/` | One per command on a model; returns a result that derives `Serialize`, prints nothing |
| Parser | `src/parser/` (`parse_model`; `memory.rs`) | YAML to `ParsedModel`: the schema check (jsonschema), includes, documents, periods, `expect:`, `decision:`; files from disk or from memory |
| Types | `src/types/` | `ParsedModel`, tables, variables |
| Calculator | `src/core/` (`ArrayCalculator`, the evaluator, `precision`) | The order, each formula, Excel's rounding |
| Functions | `src/functions/` | The registry: every function's name, kind and evaluation |
| Writer | `src/writer/` | Results back into the file, comments kept |
| Edit | `src/edit/` | Changes to the model's text (`edit_files`) |
| Excel | `src/excel/` (feature `excel`) | Export and import |
| Analysis engines | `src/monte_carlo/`, `scenarios/`, `tornado/`, `decision_trees/`, `real_options/`, `bootstrap/`, `bayesian/`, `games/` | Recalculate the model, or work on a section of their own (09) |
| Surface support | `src/receipts/`, `src/inline_model.rs`, `src/path_root.rs` (feature `cli`) | A write-up's links; a model sent as text; a root to stay inside. Used by the command line, MCP and REST, not by the worker |

Relations as 01's layers diagram has them today, which this diagram replaces: the cores call the parser, the writer, edit, Excel, the functions and the analysis engines; the analysis engines and Excel call the calculator; the writer and edit call the parser; the parser and the calculator use the types. `error` and `core::precision` are used by all and drawn by none, as 01 says now.

### 5. Where each diagram goes

| Diagram | Page | Replaces |
| --- | --- | --- |
| Level 1 | 00, "Level 1: system context" | the `C4Context` block |
| Level 2 | 00, "Level 2: containers" | the `C4Container` block, and the sentence that Studio's arrow is left out |
| Level 3, the engine | 01, "The layers" | the layers flowchart; its rules stay as they are |
| Level 3, the command line | 06, "The command line" | nothing: added |
| Level 3, the MCP server | 06, "The MCP server" | its flowchart, if it then says nothing the new one does not |
| Level 3, the REST server | 08, "A request" or a section before it | nothing: added |
| Level 3, the browser | 06, "The browser: forge-wasm and Forge Studio" | nothing: added |

Page 00's opening paragraph names where levels 1 to 3 are; the README's sentence "the overview's are in Mermaid's C4 notation" says the C4 diagrams are flowcharts in C4's shapes, with the legend in 00.

### 6. The legend, once

Page 00 has a short section before level 1, "Reading the diagrams", with a legend diagram (one element of each kind and labelled arrows) and the rule of the labels and the arrows. The other diagrams link to it rather than repeat it. Sequence and activity diagrams (A-C4-PAGES's second half) are not C4 and use no classes.

## What is left out

- **Level 4 (code).** The module map of 01 and the source are the code level.
- **A deployment diagram.** Where Forge runs is the user's machine, a CI runner or a server the user chooses; the release and Pages workflows are in 07.
- **Moving the cores out of `src/cli/`.** The diagrams follow what runs where and say where the code is; a module of their own for the cores is a refactor nobody has asked for, and no decision here needs it.
- **The validation crates and the workflows.** They check Forge and do not run in it; 07 draws them.

## Consequences

- A-C4-PAGES draws seven C4 diagrams from this outline, each checked once against its code, and `validation/mermaid/check.mjs` renders each.
- A new surface is a container at level 2 and a level 3 of its own; a new component of a surface goes in its level 3; a new engine module goes in 01's diagram and its module map, which `architecture_docs.rs` already requires.
- The engine is drawn in one place, so a change to it changes one diagram.
