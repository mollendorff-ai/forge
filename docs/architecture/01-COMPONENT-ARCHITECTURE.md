# 01 - Components

The modules inside the engine crate (`mollendorff-forge`, in `src/`), what each owns, which may call which, and the one pattern that ties the four front ends to them. This is the engine's level 3 of the C4 model, drawn once; [00 - Overview](00-OVERVIEW.md) has levels 1 and 2 and the legend, and each surface's level 3, with the engine as one box, is in [06](06-INTERFACES.md) and [08](08-API-SERVER-ARCHITECTURE.md#its-components) (ADR-087).

## The layers

```mermaid
flowchart TB
    surfaces["<b>forge, forge mcp, forge serve, Forge worker</b><br/>[Containers, see 06 and 08]<br/>the four surfaces"]:::container
    embed(["<b>Rust developer's program</b><br/>[Person]<br/>embeds the crate"]):::person

    subgraph engineb["Engine library [Container: Rust crate mollendorff-forge]"]
        cores["<b>Cores</b><br/>[Component: *_core in src/cli/commands/]<br/>one per command on a model;<br/>a result that derives Serialize, nothing printed"]:::component
        support["<b>Surface support</b><br/>[Component: receipts, inline_model, path_root; feature cli]<br/>a write-up's links, a model sent as text,<br/>a root to stay inside; not in the worker"]:::component
        analyses["<b>Analysis engines</b><br/>[Component: monte_carlo, scenarios, tornado, decision_trees,<br/>real_options, bootstrap, bayesian, games]<br/>recalculate the model, or work on a section of their own"]:::component
        excel["<b>Excel</b><br/>[Component: src/excel/, feature excel]<br/>export and import"]:::component
        writer["<b>Writer</b><br/>[Component: src/writer/]<br/>results back into the file, comments kept"]:::component
        editm["<b>Edit</b><br/>[Component: src/edit/]<br/>changes to the model's text (edit_files)"]:::component
        parser["<b>Parser</b><br/>[Component: src/parser/, parse_model; memory.rs]<br/>YAML to ParsedModel: schema, includes, documents,<br/>periods, expect:, decision:; from disk or memory"]:::component
        calc["<b>Calculator</b><br/>[Component: src/core/, ArrayCalculator]<br/>the order, each formula, Excel's rounding"]:::component
        functions["<b>Functions</b><br/>[Component: src/functions/]<br/>the registry: each function's name,<br/>category, syntax, description"]:::component
        types["<b>Types</b><br/>[Component: src/types/]<br/>ParsedModel, tables, variables"]:::component
    end

    files[("<b>Model files</b><br/>[External]")]:::external

    surfaces -- "calls the cores<br/>[in process]" --> cores
    surfaces -- "write-ups, inline models, the root<br/>[in process; not the worker]" --> support
    embed -- "calls the cores<br/>[Rust]" --> cores
    support -- "reads each model<br/>a link names" --> parser
    support -- "calculates it<br/>in memory" --> calc
    cores -- "reads the model" --> parser
    cores -- "writes the results" --> writer
    cores -- "edits the text" --> editm
    cores -- "exports, imports" --> excel
    cores -- "lists the functions" --> functions
    cores -- "runs an analysis" --> analyses
    cores -- "calculates the model" --> calc
    analyses -- "calculates again, an input moved<br/>(scenarios, tornado; a simulation<br/>through the core's evaluator)" --> calc
    excel -- "calculates" --> calc
    writer -- "reads the file back" --> parser
    editm -- "reads the edit back" --> parser
    editm -- "calculates the edited model,<br/>uncertain inputs at plan" --> calc
    editm -- "the plan figures" --> analyses
    parser -- "an expect: formula,<br/>a date, a number format" --> calc
    support -- "sets the plan,<br/>applies a scenario" --> cores
    parser -- "builds" --> types
    calc -- "reads, fills" --> types
    parser -- "reads<br/>[file system, or memory in the worker]" --> files
    writer -- "writes the results<br/>[file system]" --> files
    cores -- "writes an edit's text<br/>[file system]" --> files
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class engineb boundary
```

Arrows point from caller to callee. Most components also use `error` (`ForgeError`) or `core::precision`, drawn by none; the command line, MCP and REST use the surface support (`receipts`, `inline_model`, `path_root`), which is under the `cli` feature, so the worker has none of it. The rules that keep this shape:

- **Each command on a model has a core.** `calculate_core`, `simulate_core`, `game_core` and the others in `src/cli/commands/` take arguments and return a value (`CalculationResult`, `SimulationResult`, ...) that derives `Serialize`. A core prints nothing. The commands that serve no other door have none: `upgrade`, `update` and `watch` print as they work.
- **MCP, REST and forge-wasm call the core, never the engine directly.** They turn a request into arguments, call the `*_core` function, and turn its result into JSON, so the three give the same answer for the same model. The exceptions: forge-wasm's `edit` calls `edit_files` (`src/edit/`), which `edit_core` wraps for the other doors; Studio's `model` reads the model with `parse_model` and gives its structure, which no other door has; MCP's `forge_scenarios` reads the model again after its core, to write its dates as text; and a write-up is read by the surface support, with no core ([below](#a-write-up-is-an-input-of-calculate-and-validate)).
- **The command line prints from the core.** Each printing function calls its command's core once and formats the result on a `Console`; what it prints that a client could use is in the result, so MCP, REST and forge-wasm have it too. `validate` calls its core's steps (`ModelToValidate`: read, check the lengths, check), so it can say what it found before a step fails. A fix made in a core reaches every door.
- **The engine knows nothing about the front ends.** `parser`, `types`, `core`, `functions`, `writer` and the analysis modules build without the `cli` feature and without a file system (see [below](#feature-builds)).
- **The analysis engines reuse the calculator.** An engine that moves an input (simulation, tornado, scenarios, goal seek) changes the `ParsedModel` and calculates it again with `ArrayCalculator`; it has no formula logic of its own. [09](09-ANALYSIS-ENGINES.md) explains the three kinds of engine.

## One core, four doors

Here is `calculate` from each door. All four call one function, `calculate_core` (`calculate_plan_core` with `--plan`).

```mermaid
sequenceDiagram
    autonumber
    participant CLI as forge calculate<br/>(cli::run_from)
    participant MCP as forge_calculate<br/>(mcp model_tools)
    participant REST as POST /api/v1/calculate<br/>(api handlers)
    participant WASM as call("calculate")<br/>(forge-wasm)
    participant Core as calculate_core<br/>(cli::commands)
    participant Engine as parser + ArrayCalculator<br/>+ writer

    CLI->>Core: path, dry run, scenario
    MCP->>Core: path (inline content written to a temp dir)
    REST->>Core: path (inline content written to a temp dir)
    WASM->>Core: path, inside with_files_in_memory
    Core->>Engine: parse_model, calculate_all, write_calculated_results
    Engine-->>Core: ParsedModel with results
    Core-->>CLI: CalculationResult, printed on the Console
    Core-->>MCP: CalculationResult, as JSON text
    Core-->>REST: CalculationResult, in the JSON answer
    Core-->>WASM: CalculationResult, as {"ok": ...}
```

What `calculate_core` and `calculate_plan_core` do (`src/cli/commands/mod.rs`, `plan.rs`), whichever door called them:

```mermaid
flowchart TB
    start(["calculate(path, dry_run, scenario, plan)"])
    parse["parse_model<br/>(02: the file, its documents, its includes)"]
    perr(["the parser's error"])
    read["model_read: what the file holds,<br/>before anything changes it"]
    hasscen{"a scenario?"}
    scen["apply_scenario: its overrides,<br/>an uncertain input it sets fixed"]
    serr(["refused: no such scenario"])
    hasplan{"plan?"}
    atplan["set_at_plan: each MC.* input left<br/>at its plan figure (09); dry run"]
    uncertain{"an MC.* input left?<br/>(uncertain_inputs)"}
    refused(["refused: run forge simulate,<br/>or calculate --plan;<br/>under a scenario, it names it"])
    calc["ArrayCalculator::calculate_all (03)<br/>with the unit warnings"]
    cerr(["one report of every cell that failed"])
    expect["the expectations checked:<br/>the scenario's expect:, or the file's (ADR-074)"]
    summary["each table and scalar, to 15 digits,<br/>with its format:"]
    write{"dry run, a scenario,<br/>or the plan?"}
    writer["write_calculated_results:<br/>the results into the file (02)"]
    done(["CalculationResult"])

    start --> parse
    parse -- fails --> perr
    parse --> read --> hasscen
    hasscen -- yes --> scen --> hasplan
    scen -- fails --> serr
    hasscen -- no --> hasplan
    hasplan -- yes --> atplan --> calc
    hasplan -- no --> uncertain
    uncertain -- yes --> refused
    uncertain -- no --> calc
    calc -- a cell fails --> cerr
    calc --> expect --> summary --> write
    write -- no --> writer --> done
    write -- yes --> done
```

Three mechanisms make a path-based core work from every door:

| Door | How the model reaches the core | Code |
| --- | --- | --- |
| Command line | A path on disk | `src/cli/run.rs` |
| MCP and REST | A path, or the model as text (`content`, `includes`), written to a temporary folder first; a `--root` keeps every path inside one folder | `src/inline_model.rs`, `src/path_root.rs` |
| Browser | The files as a map, held in a thread-local for the length of the call; `parse_model` and `read_model_text` read from it instead of the disk | `src/parser/memory.rs` (`with_files_in_memory`), ADR-055 |

### A write-up is an input of calculate and validate

A file ending `.md` is not a model but a write-up (ADR-085): its numbers are Markdown links to model results (`[786.32](bagel.yaml#year.profit)`). The same two verbs take it from three doors, and none of them has a core of its own for it.

```mermaid
flowchart LR
    cli["forge calculate memo.md<br/>forge validate memo.md<br/>(cli::commands::write_up)"]
    mcp["forge_calculate, forge_validate<br/>markdown, or a .md file_path<br/>(mcp::server::write_ups)"]
    rest["POST /api/v1/calculate and /validate<br/>(api handlers)"]
    read["receipts::read_write_up_with<br/>(read_write_up from the command line)<br/>find each link, read each model it names,<br/>calculate it in memory"]
    out["the write-up with Forge's numbers<br/>(calculate writes it, validate compares)"]
    cli --> read
    mcp --> read
    rest -->|"the MCP code"| mcp
    read --> out
    out -.->|"stale numbers, stale Studio links"| cli
```

Each link, in `read_write_up_with` (`src/receipts/mod.rs`):

```mermaid
flowchart TB
    start(["a write-up: markdown, or a .md file"])
    links["receipts: every link [number](model.yaml#name),<br/>with ?scenario= and ?plan"]
    next{"another link?"}
    run{"this model, scenario and plan<br/>already calculated?"}
    locate["locate the model from the write-up's folder<br/>(inside --root for MCP and REST)"]
    parse["parse_model"]
    uncertain{"an uncertain input,<br/>and no ?plan?"}
    refuse["this link: refused, add ?plan"]
    scen["apply the link's scenario, if it names one"]
    atplan["set_at_plan: each MC.* input<br/>the scenario left uncertain"]
    calc["ArrayCalculator::calculate_all,<br/>in memory"]
    result["the result the link names,<br/>found as expect: finds it"]
    format["written in the number's own shape<br/>(digits, thousands, %), or its format: for ?"]
    reason["this link: the reason it has no number"]
    studio["each model's Studio link checked against<br/>the model as it is; added with --studio-link"]
    out(["WriteUp: each receipt, Forge's number or a reason;<br/>the text with Forge's numbers"])

    start --> links --> next
    next -- yes --> run
    run -- yes --> result
    run -- no --> locate --> parse --> scen --> atplan --> uncertain
    uncertain -- yes --> refuse --> reason
    uncertain -- no --> calc --> result
    links -- "a link that does not parse" --> reason
    locate & parse & scen & atplan & calc -- fails --> reason
    result --> format --> next
    format -- "not a number a receipt can hold" --> reason
    result -- "no such number" --> reason
    reason --> next
    next -- no --> studio --> out
```

A link's scenario is applied before its model is set at plan, as `calculate_core` does: an uncertain input the scenario sets is no longer uncertain, so a link whose scenario sets every uncertain input needs no `?plan`, as `calculate --scenario` needs no `--plan` (ADR-076, addendum of 2026-12-03; `calculated` in `src/receipts/mod.rs`).

- **Each model is calculated in memory and never written.** `read_write_up_with` (`src/receipts/mod.rs`), given how to find each model (inside `--root` for MCP and REST; `read_write_up` is it with no limit, for the command line), finds the receipts, reads each model a link names from the write-up's folder (once for each scenario, at plan when the link says `?plan`), and writes each result in the number's own format. Only the write-up's text changes. `calculate` writes it, with `--dry-run` printing the changes only, and `--studio-link` adds Forge Studio links to it (`write_up::calculate_adding_links`, refused for a model); `validate` fails when a number differs, or when a Studio link no longer carries its model (`src/receipts/studio.rs`).
- **The MCP tools and REST share one function.** `write_up_in` (`src/mcp/server/write_ups.rs`) takes `markdown` or a `.md` `file_path` and refuses whatever else the request carries for a model beside it (`content` and `includes`, and calculate's `scenario` and `plan`), since each link says its own; with `--root`, the write-up and every model a link names must be inside it. REST's `/api/v1/calculate` and `/api/v1/validate` are handlers of their own (ADR-081's `OWN`), so they route a write-up to that function and answer what the MCP tool answers in `data`; a write-up it refuses is `422` with `success: false` and the tool's error in `error`, as MCP answers it with an error (`write_up_answer` in `src/api/handlers.rs`; ADR-085, addendum of 2026-12-05).
- **Forge Studio and forge-wasm do not read a write-up.** The code is under the `cli` feature, so the WebAssembly module does not grow; Studio only opens the link a write-up carries.

## Feature builds

The crate builds three ways. CI builds and lints each (`.github/workflows/ci.yml`): the default in jobs `lint` and `test`, the two without `cli` in `core-browser`, and the crate as forge-wasm uses it in `forge-wasm`.

```mermaid
flowchart LR
    none["--no-default-features<br/>parser, types, core, functions,<br/>writer, analyses, cli::commands cores"]
    excel["+ excel<br/>excel module, export and import cores<br/>(rust_xlsxwriter, calamine, zip, regex)"]
    full["default: cli<br/>+ clap, the binary, watch, update,<br/>mcp (rmcp, tokio), api (axum), inline_model, path_root"]
    none --> excel --> full
    excel -.->|"what forge-wasm uses"| wasm["forge-wasm"]
    full -.-> bin["forge binary"]
```

A module or a function that needs the network, a terminal, threads or the file watcher sits behind `#[cfg(feature = "cli")]`; one that needs a workbook library behind `#[cfg(feature = "excel")]`. `src/lib.rs` and `src/cli/commands/mod.rs` show where each gate is. Code without a gate must build for `wasm32-unknown-unknown`.

## Module map

Every top-level module of `src/lib.rs`, with what it owns, where to start reading, and the decisions behind it.

| Module | Owns | Start at | Decisions |
| --- | --- | --- | --- |
| `types` | The model in memory: `ParsedModel`, `Table`, `Column`, `ColumnValue`, `Variable`, `Metadata`, `Scenario`, `Include`; how a scenario or a simulation sets an input (`types/overrides.rs`); a decision and its options (`types/decision.rs`) | `src/types.rs` | ADR-051, ADR-059, ADR-083 |
| `parser` | YAML text to `ParsedModel`: the schema check, merge keys refused, multi-document files, includes, periods, `expect:`, `decision:` (`parser/decision.rs`) | `src/parser/mod.rs` (`parse_model`) | ADR-014, ADR-051, ADR-052, ADR-053, ADR-071, ADR-072, ADR-083 |
| `core` | The calculator (`core::array_calculator`), number precision (`core::precision`), unit checks (`core::unit_validator`) | `src/core/array_calculator/mod.rs` (`ArrayCalculator`) | ADR-058, ADR-065, ADR-066 |
| `functions` | The function registry: name, category, syntax, description of every function | `src/functions/definitions.rs` | ADR-013, ADR-015 |
| `writer` | Writing results into the model file, editing its text in place and checking nothing else changed | `src/writer/mod.rs` (`write_calculated_results`) | ADR-051 |
| `edit` | Changing a model's text on request (set an input's value or a formula, add or delete an element, rename a name and every name that reads it, make an input uncertain or certain again) through yaml-edit's lossless tree, kept only if the model reads back valid with that change and nothing else; shared by `forge edit`, `forge_edit` and forge-wasm's `edit` | `src/edit/mod.rs` (`edit_files`) | ADR-075 |
| `error` | `ForgeError` and `ForgeResult`, used everywhere | `src/error.rs` | |
| `monte_carlo` | Distributions, sampling (Monte Carlo, Latin hypercube), correlation, statistics, drivers, the simulation's workbook, a decision's best choice and the value of information (`monte_carlo/decision.rs`) | `src/monte_carlo/engine.rs` | ADR-016, ADR-097, ADR-076, ADR-083 |
| `scenarios` | Probability-weighted scenarios and their expected values | `src/scenarios/engine.rs` | ADR-018, ADR-067, ADR-074 |
| `tornado` | One input at a time between its low and high value | `src/tornado/engine.rs` | ADR-021 |
| `decision_trees` | Backward induction over decision and chance nodes | `src/decision_trees/engine.rs` | ADR-019 |
| `real_options` | Black-Scholes and binomial valuation of defer, expand, contract, abandon; a compound option on the tree and by Geske's formula, a switch on Rubinstein's two-value tree and by Margrabe's formula | `src/real_options/engine.rs`, `compound.rs`, `switch.rs` | ADR-020, ADR-096 |
| `bootstrap` | Resampling, percentile, basic and BCa intervals | `src/bootstrap/engine.rs` | ADR-022 |
| `bayesian` | Networks of discrete nodes, inference with evidence; a probability may be a formula over the model's scalars, and named queries give posteriors as scalars (`written.rs`) | `src/bayesian/engine.rs` | ADR-023, ADR-074 |
| `games` | Games read from `games:`, dominance, pure and mixed equilibria, the count form, dynamics, tournaments | `src/games/model.rs` | ADR-068, ADR-073 |
| `excel` | Export to and import from `.xlsx`; formula translation both ways (`workbook_refs`) | `src/excel/workbook_refs.rs` | ADR-033, ADR-034, ADR-054 |
| `cli` | Commands and their help (`cli/args.rs`; `edit`, `game` and `insights` carry theirs in their own modules), their options (`cli/args/options.rs`), running a command in-process (`cli/run.rs`), the `Console`, and every command with its core (`cli/commands/`, among them `insights/`, ADR-082, and `simulate/decision.rs` with `draws.rs`, ADR-083) | `src/cli/run.rs` (`run_from`) | ADR-032, ADR-047, ADR-082, ADR-083 |
| `mcp` | The MCP server over stdio and its tools, grouped in `mcp/server/` | `src/mcp/server.rs` | ADR-047, ADR-048, ADR-049 |
| `api` | The REST server, its security layer, the handlers of five operations, a route for every other MCP tool run through `ForgeMcpServer::call`, and the OpenAPI document made from the tools' schemas (`tools.rs`) | `src/api/server.rs` (`build_router`) | ADR-001, ADR-081 |
| `inline_model` | A model sent as text, written to a temporary folder for a core | `src/inline_model.rs` | ADR-049 |
| `path_root` | The folder `--root` keeps MCP and REST inside | `src/path_root.rs` | |
| `receipts` | A write-up's numbers as links to model results: found, calculated, filled in and checked (`forge calculate memo.md`, `forge validate memo.md`, their MCP tools and REST routes) | `src/receipts/` | ADR-085 |

`forge-wasm/src/lib.rs` is a crate of its own, a thin layer like `mcp`: it maps a tool name to a core and returns JSON.

## Inside the calculator

`core::array_calculator` is the heart of the engine and the largest module. [03](03-FORMULA-EVALUATION.md) and [04](04-DEPENDENCY-RESOLUTION.md) explain it; this is the map.

```mermaid
flowchart LR
    subgraph prepare["Prepare, kept in CalcPlan"]
        order["order.rs<br/>cells, what each reads,<br/>the order kept in the plan"]
        graphrs["graph.rs<br/>topological order, SCC"]
        recursive["recursive.rs<br/>the order, PREV groups"]
        names["names.rs<br/>short names"]
        tokenizer["tokenizer.rs"]
        fparser["parser.rs<br/>formula to Expr"]
        plan["plan.rs<br/>CalcPlan, fingerprint"]
    end
    subgraph run["Run"]
        calcmod["mod.rs<br/>ArrayCalculator,<br/>calculate_cells"]
        includes["includes.rs<br/>@namespace values"]
        gamecell["games.rs, network.rs<br/>a game, the Bayesian network,<br/>each as a cell"]
        evaluator["evaluator/<br/>one module per family"]
        whole["whole_column.rs"]
        formats["formats.rs"]
        errors["errors.rs"]
    end
    calcmod --> plan
    calcmod --> order --> recursive --> graphrs
    calcmod --> names
    calcmod --> fparser --> tokenizer
    calcmod --> includes
    calcmod --> gamecell
    calcmod --> evaluator
    evaluator --> whole
    calcmod --> formats
    calcmod --> errors --> graphrs
```

The evaluator has one module per family of functions (`math`, `aggregation`, `logical`, `text`, `dates`, `lookup`, `financial`, `statistical`, `trig`, `conditional`, `array`, `info`, `forge`, `advanced`, and a few smaller ones). `evaluator/mod.rs` (`evaluate_function`) asks each family in turn whether it knows the name.

## Where state lives

Forge has very little state, on purpose:

| State | Where | Lifetime |
| --- | --- | --- |
| The model | `ParsedModel`, owned by the caller | One command |
| Calculated values | Inside `ParsedModel` (scalar `value`, table columns) and the calculator's `EvalContext` | One calculation |
| What does not depend on values | `CalcPlan` (`core/array_calculator/plan.rs`): parsed formulas, the order, name resolution, keyed by a fingerprint of names and formulas | Shared across the iterations of a simulation, and across the simulations of `forge simulate --seek`; every other command makes a fresh one for each calculation |
| Files held in memory | A thread-local in `parser/memory.rs` | One `with_files_in_memory` call |
| Results on disk | The model file (`writer`); from the command line, `.yaml.bak` beside it, and none from the MCP tools or REST (`writer::Backup`, ADR-051, addendum of 2026-12-05) | Until the next calculation |

There is no global cache, no database and no configuration file. Two calls with the same files give the same answer.

## Where to change what

| To change | Look at | Then read |
| --- | --- | --- |
| How a YAML key is read | `src/parser/model.rs`, `src/parser/variables.rs`, `schema/` | [02](02-DATA-MODEL.md) |
| A function's result | `src/core/array_calculator/evaluator/<family>` | [03](03-FORMULA-EVALUATION.md) |
| Which cell is calculated first, a cycle message | `src/core/array_calculator/order.rs`, `graph.rs`, `recursive.rs`, `errors.rs` (`describe_cycle`) | [04](04-DEPENDENCY-RESOLUTION.md) |
| How `forge edit` writes a change | `src/edit/` (`text.rs` writes, `check.rs` reads back) | [02](02-DATA-MODEL.md#changing-the-models-text) |
| A workbook's layout or a translated formula | `src/excel/` | [05](05-EXCEL-INTEGRATION.md) |
| A command's output or arguments | `src/cli/commands/<command>`, `src/cli/args.rs` | [06](06-INTERFACES.md) |
| An MCP tool | `src/mcp/server/*_tools.rs`, `src/mcp/types.rs`, and `ForgeMcpServer::call` in `src/mcp/server.rs`, through which REST runs it | [06](06-INTERFACES.md#the-mcp-server), [10](10-EXTENDING-FORGE.md#add-a-command) |
| A simulation, a game or another analysis | the analysis module and its command in `src/cli/commands/` | [09](09-ANALYSIS-ENGINES.md) |
| Anything new | | [10 - Extending Forge](10-EXTENDING-FORGE.md) |
