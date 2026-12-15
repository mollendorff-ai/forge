# 10 - Extending Forge

Checklists for the changes people make most often, with every place each one touches. The gates in [AGENTS.md](../../AGENTS.md) apply to all of them: 100% coverage, pedantic clippy, inline tests, no file over 1,500 lines, nothing switched off. [CONTRIBUTING.md](../../CONTRIBUTING.md) says what a pull request needs (a CHANGELOG entry, green CI, new validation cases in the same pull request).

## The path of a change

```mermaid
flowchart LR
    idea["a change"] --> adr{"a new behaviour,<br/>a new key, or a choice<br/>between options?"}
    adr -- yes --> write["write an ADR<br/>(below), get it decided"]
    adr -- no --> code
    write --> code["code, with its tests inline"]
    code --> local["cargo test, make test-repo<br/>make lint, cargo fmt<br/>make coverage"]
    local --> pr["pull request:<br/>a changelog.d fragment,<br/>docs, validation cases"]
    pr --> ci{"CI, Validation,<br/>Expected values"}
    ci -- red --> code
    ci -- green --> merge["merged by the session<br/>(docs/SESSIONS.md)"]
```

A failing gate is fixed in the code, never by switching the gate off ([07](07-TESTING-ARCHITECTURE.md#gates-that-cannot-be-switched-off)).

## Add a function

```mermaid
flowchart TB
    f["NEWFUNC"] --> eval["evaluator/&lt;family&gt;:<br/>an arm in try_evaluate"]
    f --> reg["functions/definitions.rs:<br/>a FunctionDef"]
    f --> xl{"an Excel function?"}
    xl -- yes --> trans["excel/excel_functions.rs:<br/>EXCEL_FUNCTIONS (sorted)"]
    xl -- "no, Forge's own" --> own["excel/workbook_refs.rs:<br/>how it is written, or<br/>written as its value"]
    f --> rng{"takes a range?"}
    rng -- yes --> whole["core/array_calculator/whole_column.rs"]
    f --> gn["validation/gnumeric/tests/functions/*.yaml:<br/>cases with expected values from Excel or Gnumeric"]
    f --> counts["the function count, wherever it is written<br/>(doc_counts.rs lists the places)"]
```

1. **Evaluate it.** Add an arm to the `try_evaluate` of the family module it belongs to, under `src/core/array_calculator/evaluator/` (`math`, `text`, `financial`, ...). Check arguments with the shared helpers (`require_args` and others in `evaluator/mod.rs`). Follow Excel's result, including its errors and edge cases; where Excel and Gnumeric differ, Excel wins and the case says why.
2. **List it.** Add a `FunctionDef` to `src/functions/definitions.rs` with its category, Excel-style syntax, a one-line description, and `scalar: true` if it works without a table. `every_listed_function_is_known_to_the_calculator` fails until steps 1 and 2 agree.
3. **Export it.** An Excel function goes into `EXCEL_FUNCTIONS` in `src/excel/excel_functions.rs` (kept sorted; a test checks). A function Excel lacks is written as its value with a note, or translated in `src/excel/workbook_refs.rs` (as `VARIANCE` and the others in `FORGE_FUNCTIONS` are).
4. **Ranges.** If an argument is a range in Excel (`SUMIFS`'s sum range), add it to `whole_column.rs` so a row formula reads the whole column there (ADR-058).
5. **Test it.** Unit tests in the family module with exact expected values; cases in `validation/gnumeric/tests/functions/<family>.yaml` (each recalculated by Gnumeric or LibreOffice after `forge export`; a function that gives text is wrapped in `LEN`); R cases in `validation/r/` for statistics and finance where R has the function. `validation/repo/src/function_cases.rs` fails until a Gnumeric case, or a formula of the R suite's `monte_carlo.rs` or `sampling.rs`, calls the function (ADR-045); its list of functions no engine checks is empty and may only shrink, so a new function needs such a case. The cases are counted in the README, `VALIDATION.md` and `validation/gnumeric/README.md`; the Gnumeric crate's tests say what to write.
6. **Count it.** The function count is written in the README, `docs/FUNCTIONS.md`, `docs/FEATURES.md`, `docs/MCP.md`, `src/lib.rs`, `src/cli/args.rs`, `src/mcp/mod.rs`, `src/mcp/server.rs` and `Cargo.toml`; `validation/repo/src/doc_counts.rs` fails, naming each place, until they all say the registry's count. It also checks each category heading of `docs/FUNCTIONS.md` (`## Math (21 functions)`), so update those in the pull request; the pull request carries the whole page, which `functions_md_is_what_ci_writes` checks and `update-docs` in `ci.yml` rechecks on `main`. Update the comment at the top of `definitions.rs` too (no test reads it).

Studio's suggestions, `forge functions` and the MCP tool read the registry, so they need nothing more.

## Add a command

```mermaid
flowchart TB
    c["forge newcmd"] --> core["cli/commands/newcmd.rs:<br/>newcmd_core(path, ...) -> Result&lt;NewResult&gt;<br/>NewResult: Serialize"]
    core --> print["newcmd(console, ...):<br/>calls newcmd_core, prints its result"]
    print --> args["cli/args.rs and args/options.rs:<br/>the command, its options, long_about;<br/>cli/run.rs: dispatch"]
    core --> mcp["mcp/types.rs: request type<br/>mcp/server/*_tools.rs: #[tool] forge_newcmd"]
    core --> wasm["forge-wasm/src/lib.rs:<br/>TOOLS and run_on_files"]
    mcp --> api["REST: no route of its own (ADR-081);<br/>api/tools.rs: its arguments() for the test"]
    mcp --> mcpcount["ForgeMcpServer::call, the tool count:<br/>src/mcp/server.rs and mod.rs tests, INSTRUCTIONS,<br/>forge mcp --help, ci.yml mcp-smoke, docs/MCP.md"]
    wasm --> studio["studio/tools.js (Tools view),<br/>forge-wasm/tests/cases.json"]
```

1. **The core first.** `newcmd_core` in `src/cli/commands/` takes paths and options and returns a `Serialize` result; it prints nothing and builds without the `cli` feature unless it truly needs it (gate it with `#[cfg(feature = "cli")]` then, and it will not be in the browser). Export it from `src/cli/commands/mod.rs` and `src/cli/mod.rs` with the other `*_core` functions: the MCP server, the REST API and forge-wasm call it from there, never the printing function.
2. **Print from the core.** The printing function calls `newcmd_core` and formats its result on the `Console` with `outln!`. Whatever it prints goes in the result first, so the other doors have it too ([01](01-COMPONENT-ARCHITECTURE.md#the-layers)).
3. **The command line.** The command and its `long_about` with real examples in `src/cli/args.rs`, its options in `src/cli/args/options.rs`, the arm in `src/cli/run.rs`. Test through `cli::forge` (in-process) for output and exit codes. `validation/repo/src/help_examples.rs` reads every `forge <command> --help`: each example must name a real command and flags that command lists, and where the help's YAML CONFIGURATION is a whole model (as for `bayesian`, `bootstrap`, `decision-tree`, `real-options`), it is run with each example and must succeed. `docs/cli/README.md` is generated from `args.rs` (`make docs-cli`); never edit it by hand.
4. **MCP.** A request type in `src/mcp/types.rs` (with `file_path`, `content`, `includes` if it reads a model), a `#[tool]` method in the right `src/mcp/server/*_tools.rs` that resolves the input with `resolve_model_input` and calls the core. Add its arm to `ForgeMcpServer::call` in `src/mcp/server.rs`, through which REST runs it, and its arguments to `arguments()` in `src/api/tools.rs`, whose test runs every served tool over REST and MCP. Raise the tool count where the code asserts it: `test_tool_count` in `src/mcp/server.rs` and the assertion in `src/mcp/mod.rs`; and where it is written: `INSTRUCTIONS`, `forge mcp --help` (`AVAILABLE TOOLS` in `src/cli/args.rs`), `.github/workflows/ci.yml` (`mcp-smoke`) and `docs/MCP.md` (its first paragraph, and the count of file-path tools if the new one takes `file_path`). `validation/repo`'s `doc_counts` checks the count written in the README, `docs/MCP.md`, `docs/WORKFLOWS.md`, `docs/guide/ai.md` and `src/mcp/server.rs` (`INSTRUCTIONS`) against what `forge mcp` lists; `forge mcp --help`, `ci.yml` and the comment in `src/mcp/mod.rs` are for you to change. The whole list, every tool's description and schema, must stay under 28,000 bytes (`the_tool_list_stays_short` in `src/mcp/server.rs`): a new tool is paid for by shorter text elsewhere.
5. **The browser.** Add the tool to `TOOLS` and `run_on_files` in `forge-wasm/src/lib.rs`, a case to `forge-wasm/tests/cases.json` so CI compares WebAssembly with native, and, if Studio should offer it, to `studio/tools.js`.
6. **REST** needs nothing of its own beyond the arm in `ForgeMcpServer::call` (step 4): since ADR-081 every MCP tool gets its endpoint, its line in `GET /`, its name in `features` and its path in the OpenAPI document, made from the tool list ([08](08-API-SERVER-ARCHITECTURE.md)). A route of its own is for something that is not a tool.
7. **Docs.** `docs/FEATURES.md`, the README's table if it is a headline feature, and an example model if it has a section of its own.

## Add a key or a model format version

A new top-level key, or a new form of an existing one, usually needs a new model format version, so a file of an older format reads exactly as before ([02](02-DATA-MODEL.md#format-versions)).

| Place | What to change |
| --- | --- |
| `schema/forge-v5.N.0.schema.json` | A copy of the last schema with the new key; `schema/forge.schema.json` (the version switch for editors); `schema/README.md` (what the version adds) |
| `editors/vscode/schemas/` | The same files; `editors/vscode/test/schema.js` |
| `src/parser/schema_reader.rs` | `include_str!` the new schema, an entry in `FORMATS` (9 now) and its count |
| `src/parser/schema.rs` | The version among the known ones; `format_at_least` checks for the key; a `check_` function (`check_decision`) with its two messages (the key before the version, and a group of that name from it); the key in `check_short_form`'s list of top-level sections |
| `src/parser/model.rs` (`read_model`) | Read the key, only from its version (`format_at_least(version, "5.N.0")`), so an older file's group of that name still reads as a group |
| `src/types.rs` | Where the parsed value lives in `ParsedModel` |
| `src/writer/mod.rs` | The list of versions that write dates as dates, if the new one should |
| `src/cli/commands/upgrade.rs` | The new target, and what `forge upgrade` must refuse or rewrite (`BECOME_SECTIONS` for a name that was a group's) |
| `src/cli/commands/schema.rs`, `src/cli/args.rs` | `forge schema v5.N`, and `--help` |
| Tests | Parsing, the refusal in older versions, upgrade, the write-back, an example model |
| An ADR | Why the key, and why this shape |

[docs/SESSIONS-CI.md](../SESSIONS-CI.md) lists these places too, since a check fails for each one missed; this table says why each is there, and that list is what a session checks first. The schemas' copies in `editors/vscode/schemas/` must be identical: the extension's test fails on one that differs.

## Add an analysis engine

1. **Choose its kind** ([09](09-ANALYSIS-ENGINES.md#three-kinds-of-engine)). Prefer one that recalculates the model (its numbers follow the inputs) over a section of literal numbers.
2. **A module of its own** under `src/` with `config.rs` (the section, with serde and `validate`), `engine.rs` (the algorithm and its result types, independent of the calculator: take a closure, as `MonteCarloEngine::run_with_evaluator` does) and `mod.rs`. Add it to `src/lib.rs`, and to the module map of [01](01-COMPONENT-ARCHITECTURE.md#module-map), which `architecture_docs.rs` checks; it must build for `wasm32-unknown-unknown` without default features (no threads, no file system, no clock without a fallback).
3. **Its section** in the schema of a new format version (above), in `ANALYSES` in `src/parser/model.rs` so the model notes it, and in `ANALYSIS_SECTIONS` in `src/cli/commands/carried.rs` so `forge export` says it is not exported. Those two lists cover the analysis sections only. A section that is not an analysis is read apart: `decision:` is read in `read_model` from 5.7.0 (`src/parser/decision.rs`, `src/types/decision.rs`), as `games:` and `expect:` are, and `carried.rs` names it by its own test, so such a section is added to `read_model`, the types and `carried.rs`, not to the two lists.
4. **A command** for it (above).
5. **Validation** against an independent implementation (R, Python, a published reference) in `validation/`, with the source of every expected value.
6. **An example** under `examples/` and a test that runs it and asserts its numbers.

## Change how the model is calculated

A change in `src/core/array_calculator/` can move numbers in every model. Before opening the pull request:

- run the Gnumeric, R and games suites (or let the Validation workflow run them), not only `cargo test`;
- if an expected value has to change, say `changes expected values` in the title and give the new value's source (`expected-values.yml`);
- check `CalcPlan`: anything cached by the plan must depend only on names and formulas, never on values ([03](03-FORMULA-EVALUATION.md#caching-between-calculations));
- keep dependency finding and evaluation on the same name resolution ([04](04-DEPENDENCY-RESOLUTION.md#finding-what-a-formula-reads)).

## Add a library

Prefer a stable, well-maintained library to code of our own (AGENTS.md). Two limits:

- **Every crate in one version.** `cargo clippy` fails on a duplicate. If a core library brings one and nothing on our side can fix it, only the maintainer may allow it, in `clippy.toml` with the reason beside it, counted in `no_skipping.rs` in the same change.
- **The browser budget.** Code the browser build includes must keep Forge Studio's WebAssembly under 3,000,000 bytes gzipped (ADR-070); CI's `forge-wasm` job prints the size.

## Write an ADR

A decision that changes behaviour, adds a key, or chooses between real options gets an Architecture Decision Record in this folder:

- **Name:** `ADR-NNN-WHAT-IT-DECIDES.md`, the next number after the highest. A number is never reused, including the ones missing today ([README](README.md#numbers-not-in-the-list)).
- **Header:** `# ADR-NNN: Title`, then `**Status:**`, `**Date:**`, `**Decided by:**` and `**For:**` (the roadmap items). ADR-073 to ADR-077 are good models.
- **Body:** `## Context`, the questions with the options and what was decided, `## What is built, in order`, `## Consequences`.
- **Status:** `Proposed`, then `Accepted` (with the date), then what is built (`built`, or the steps built so far); later `Superseded by ADR-NNN` or `Partly superseded`. When the status changes, change it in the ADR and in the [index](README.md) in the same commit: `validation/repo`'s `architecture_docs` fails when the two start with different statuses, or when one says something is not yet built and the other does not.
- **History:** an ADR is a record of a decision at its date. When the code later moves, add a dated note at the top rather than rewriting the decision; update a path that moved if the note would otherwise mislead.
- **The index:** add a row to [README.md](README.md#by-number), with the ADR's title word for word, and its number to its subject in [By subject](README.md#by-subject); an ADR that supersedes or extends another adds a row to [What replaced what](README.md#what-replaced-what); the `architecture_docs.rs` check in `validation/repo` fails when an ADR is missing from the index or its row gives another title.

## Update these pages

When a change moves something these pages describe (a module, a step of the calculation, a door, a gate), update the page in the same pull request. `validation/repo/src/architecture_docs.rs` checks that every link here resolves, every source path they name exists and every module of `src/lib.rs` is in 01's module map, so a renamed file or a new module is caught; what a page says about it is up to the reviewer.
