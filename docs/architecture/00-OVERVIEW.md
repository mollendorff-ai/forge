# 00 - Overview

What Forge is, who and what it talks to, the parts it is built from, and where each part lives in this repository. Start here; the [README](README.md) lists the other pages and the decisions (ADRs).

The diagrams follow the [C4 model](https://c4model.com/): this page has level 1 (the system and its surroundings) and level 2 (the parts that run or ship on their own), and the legend of all of them. Level 3, the components inside each part, is in [01 - Components](01-COMPONENT-ARCHITECTURE.md#the-layers) for the engine, [06 - Interfaces](06-INTERFACES.md) for the command line, the MCP server and the browser, and [08 - REST API](08-API-SERVER-ARCHITECTURE.md#its-components) for the REST server (ADR-087).

## What Forge does

Forge reads a financial model written in YAML (inputs, formulas, tables, scenarios, games) and calculates it with Excel's functions, plus what a spreadsheet leaves to plug-ins: Monte Carlo, tornado charts, decision trees, real options, bootstrap intervals, Bayesian networks and game theory. A model is a text file in git; `forge calculate` writes each formula's result next to it, so `git diff` shows every number an edit moved.

One engine, written in Rust, answers through four doors: the command line, an MCP server for AI agents, a REST API, and a WebAssembly module that Forge Studio runs in a browser tab. They all call the same functions, so a model gives the same numbers whichever door it came through.

## Reading the diagrams

Every C4 diagram here is a Mermaid flowchart in C4's shapes and colours, not Mermaid's own C4 diagrams, which are experimental and lay out poorly (ADR-087):

```mermaid
flowchart LR
    p(["<b>Person</b><br/>[Person]<br/>who uses Forge"]):::person
    subgraph b["A boundary: Forge, or a container"]
        s["<b>Software system</b><br/>[Software system]<br/>Forge, at level 1"]:::system
        c["<b>Container</b><br/>[Container: technology]<br/>runs or ships on its own"]:::container
        k["<b>Component</b><br/>[Component: code]<br/>a part of a container"]:::component
        d[("<b>Store</b><br/>[Container: technology]<br/>holds data")]:::container
    end
    x["<b>Outside Forge</b><br/>[External]<br/>a system, a store, a tool"]:::external
    p -- "what passes<br/>[how]" --> c
    c -- "calls" --> k
    k -- "reads, writes<br/>[how]" --> d
    s -- "asks<br/>[how]" --> x
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class b boundary
```

- **A box** says three things: its name in bold, its kind and technology in brackets, and what it does. A cylinder holds data.
- **An arrow** points from the caller to what it calls, and says what passes and, in brackets, how (`[in process]`, `[HTTP]`). Between two components of one container the brackets may be left out: the call is in process.
- **A dashed boundary** is Forge, or a container with its components inside. At level 3, a component another container owns is a box outside the boundary, named with its owner and drawn without its insides; the engine is one box, `Engine library`, drawn whole only in [01](01-COMPONENT-ARCHITECTURE.md#the-layers).

Sequence diagrams and activity diagrams (flowcharts of steps) are not C4, and use none of these colours.

## Level 1: system context

```mermaid
flowchart TB
    modeller(["<b>Modeller</b><br/>[Person]<br/>writes and reads models,<br/>at a terminal or in Studio"]):::person
    agent(["<b>AI agent</b><br/>[Person]<br/>writes models and asks questions,<br/>through MCP or commands"]):::person
    program(["<b>Program</b><br/>[Person: a scheduled job, CI, a service]<br/>runs commands, or calls over HTTP"]):::person
    dev(["<b>Rust developer</b><br/>[Person]<br/>embeds the crate in a program"]):::person

    forge["<b>Forge</b><br/>[Software system]<br/>parses, checks and calculates YAML models;<br/>runs the analyses"]:::system

    files[("<b>Model files</b><br/>[External: a git working tree]<br/>YAML models, Markdown write-ups,<br/>.xlsx workbooks")]:::external
    sheet["<b>Spreadsheet</b><br/>[External: Excel, LibreOffice, ...]<br/>opens what Forge exports,<br/>gives what it imports"]:::external
    releases["<b>GitHub Releases</b><br/>[External]<br/>the binaries, checksums.txt"]:::external
    pages["<b>GitHub Pages</b><br/>[External]<br/>Forge Studio, forge.mollendorff.ai"]:::external
    crates["<b>crates.io</b><br/>[External]<br/>the crate mollendorff-forge"]:::external
    raw["<b>The repository on GitHub</b><br/>[External: mollendorff-ai/forge]<br/>install.sh, the schema, llms.txt and its pages,<br/>the Claude Code marketplace and plugins,<br/>the Homebrew tap"]:::external
    registry["<b>MCP Registry</b><br/>[External]<br/>the entry of forge mcp (server.json)"]:::external
    context7["<b>Context7</b><br/>[External]<br/>the docs indexed for agents (context7.json)"]:::external
    editor["<b>VS Code</b><br/>[External]<br/>with the extension of editors/vscode/:<br/>formula colours, the schema"]:::external
    engines["<b>Reference engines</b><br/>[External: Gnumeric, LibreOffice, R, Gambit, ...]<br/>in CI only: give the answers Forge is checked against"]:::external

    modeller -- "runs commands, opens Studio<br/>[terminal, browser]" --> forge
    agent -- "calls tools, runs commands<br/>[MCP over stdio, shell]" --> forge
    program -- "runs commands, calls endpoints<br/>[process, HTTP and JSON]" --> forge
    dev -- "calls the cores<br/>[Rust, in process]" --> forge
    forge -- "reads models, writes results<br/>[file system]" --> files
    forge -- "exports, imports<br/>[.xlsx]" --> sheet
    forge -- "forge update asks for a release<br/>[HTTPS]" --> releases
    modeller -- "install.sh and brew fetch forge<br/>[HTTPS]" --> releases
    modeller -- "loads Studio<br/>[HTTPS]" --> pages
    dev -- "adds the crate<br/>[cargo]" --> crates
    agent -- "installs the skill and server, reads the docs<br/>[Claude Code plugin, HTTPS]" --> raw
    agent -- "finds forge mcp<br/>[its client, HTTPS]" --> registry
    agent -- "looks up the docs<br/>[MCP, HTTPS]" --> context7
    modeller -- "runs install.sh, brew install<br/>[HTTPS, git]" --> raw
    modeller -- "edits models<br/>[editor]" --> editor
    editor -- "fetches the schema<br/>[HTTPS]" --> raw
    engines -. "the same cases, answered<br/>[CI: validation/]" .-> forge
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
```

The top row is how Forge is used, the rest how it is found and installed. An agent meets Forge through what it reads: the skill, which the Claude Code plugin `mollendorff-forge` installs (`skills/`), the MCP server, which the plugin `mollendorff-forge-mcp` declares (`plugins/mollendorff-forge-mcp/`, both listed in `.claude-plugin/marketplace.json`, ADR-086) and the MCP Registry lists (`server.json`), and the pages `llms.txt` and Context7 point it to. None of them carries the binary: each says to install it (ADR-086). This repository is also the Homebrew tap (`Formula/forge.rb`, written by the release). The VS Code extension is built from `editors/vscode/` and installed from its `.vsix`; it is not on the Marketplace. The reference engines run only in CI, never beside a user's Forge ([07](07-TESTING-ARCHITECTURE.md)). [15 - The paths users take](15-USER-PATHS.md) follows each kind of user through these, step by step.

Forge holds no state of its own: no database, no account, no server-side session. Everything it knows is in the model files it is given, and everything it works out is either printed, returned as JSON, or written back into those files. Studio keeps the files a person opens in their own browser.

## Level 2: containers

A _container_ in C4 is something that runs or ships on its own. Forge has one engine, compiled two ways, and four ways in: three of them are one binary, and the fourth is Forge Studio, a page and a worker in a browser tab.

```mermaid
flowchart TB
    modeller(["<b>Modeller</b><br/>[Person]"]):::person
    agent(["<b>AI agent</b><br/>[Person]"]):::person
    program(["<b>Program</b><br/>[Person]"]):::person
    dev(["<b>Rust developer</b><br/>[Person]"]):::person

    subgraph forgeb["Forge [Software system]"]
        subgraph binary["One binary, forge"]
            cli["<b>forge</b><br/>[Container: Rust, clap]<br/>every command,<br/>one process each"]:::container
            mcp["<b>forge mcp</b><br/>[Container: Rust, rmcp, tokio]<br/>the MCP tools,<br/>until the client ends"]:::container
            rest["<b>forge serve</b><br/>[Container: Rust, axum, tokio]<br/>every tool over HTTP,<br/>until stopped"]:::container
        end
        engine["<b>Engine library</b><br/>[Container: Rust crate mollendorff-forge]<br/>parser, calculator, analyses, Excel;<br/>the *_core functions"]:::container
        subgraph studio["Forge Studio, in a browser tab"]
            page["<b>Studio page</b><br/>[Container: HTML, JavaScript modules]<br/>cards, grid, editor;<br/>no number of its own"]:::container
            worker["<b>Forge worker</b><br/>[Container: forge-wasm in a Web Worker]<br/>call(tool, request)<br/>on files held in memory"]:::container
            sw["<b>Offline cache</b><br/>[Container: service worker]<br/>the page's files between visits"]:::container
            store[("<b>Studio's storage</b><br/>[Container: localStorage]<br/>the open files")]:::container
        end
    end

    files[("<b>Model files</b><br/>[External]")]:::external
    sheet["<b>Spreadsheet</b><br/>[External]"]:::external
    releases["<b>GitHub Releases</b><br/>[External]"]:::external
    pages["<b>GitHub Pages</b><br/>[External]"]:::external

    modeller -- "runs<br/>[terminal]" --> cli
    modeller -- "opens<br/>[browser]" --> page
    agent -- "its client starts it, calls tools<br/>[JSON-RPC over stdio]" --> mcp
    agent -- "runs<br/>[shell]" --> cli
    program -- "runs<br/>[process]" --> cli
    program -- "calls<br/>[HTTP, JSON]" --> rest
    dev -- "calls the cores<br/>[Rust, in process]" --> engine
    cli & mcp & rest -- "compiled in; calls the cores<br/>[in process]" --> engine
    page -- "posts {tool, request}<br/>[postMessage]" --> worker
    worker -- "compiled in; calls the cores,<br/>files in memory<br/>[WebAssembly]" --> engine
    page -- "keeps the open files<br/>[localStorage]" --> store
    page -- "loads its files, offline too<br/>[fetch, Cache API]" --> sw
    sw -- "fetches Studio's files<br/>[HTTPS]" --> pages
    engine -- "reads models, writes results<br/>[file system, native builds]" --> files
    engine -- "exports, imports<br/>[.xlsx]" --> sheet
    cli -- "forge update asks<br/>[HTTPS]" --> releases
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class forgeb,binary,studio boundary
```

`run_from` (`src/cli/run.rs`) starts the server of `forge mcp` and of `forge serve`, so the three are one binary; they are three containers because each runs on its own, for a different user, over a different channel. The engine is drawn as a container, though C4 calls a library a component, because it ships on its own on crates.io and an embedding program runs it in its own process (`docs/EMBEDDING.md`); drawing it once here lets each level 3 draw it as one box. In the worker, the engine reads the files the page sent, held in memory for the length of a call; it never touches a disk.

| Container | Code | Built with | Ships as | More |
| --- | --- | --- | --- | --- |
| Engine library | `src/` (crate `mollendorff-forge`) | default features `cli` (with `excel`), or `--no-default-features` | the crate on crates.io; inside every container below | [01](01-COMPONENT-ARCHITECTURE.md) |
| `forge` binary | `src/main.rs`, `src/cli/` | `cargo build --release` | release archives, `install.sh`, Homebrew, `cargo binstall` | [06](06-INTERFACES.md#the-command-line) |
| MCP server | `src/mcp/` | inside the binary: `forge mcp` | the same binary | [06](06-INTERFACES.md#the-mcp-server), [docs/MCP.md](../MCP.md) |
| REST API | `src/api/` | inside the binary: `forge serve` | the same binary | [08](08-API-SERVER-ARCHITECTURE.md) |
| forge-wasm | `forge-wasm/src/lib.rs` | `cargo build -p forge-wasm --profile wasm --target wasm32-unknown-unknown`, then `wasm-bindgen` | inside Studio; not published alone | [06](06-INTERFACES.md#the-browser-forge-wasm-and-forge-studio), ADR-055 |
| Forge Studio | `studio/` | `node studio/build.mjs` | GitHub Pages, <https://forge.mollendorff.ai/> | [studio/README.md](../../studio/README.md), ADR-056 |

## The repository

```mermaid
flowchart LR
    subgraph engine["Engine and its doors"]
        src["src/<br/>the crate: parser, calculator,<br/>analyses, Excel, CLI, MCP, REST"]
        wasm["forge-wasm/<br/>the browser build"]
        studio["studio/<br/>Forge Studio"]
    end
    subgraph contract["The model format"]
        schema["schema/<br/>JSON Schema per format version"]
        examples["examples/<br/>models, also built into the binary"]
        editors["editors/vscode/<br/>syntax and schema for VS Code"]
    end
    subgraph reach["How agents and users get it"]
        skills["skills/<br/>the skill, the plugin mollendorff-forge"]
        plugins["plugins/ and .claude-plugin/<br/>the plugin of forge mcp, the marketplace"]
        formula["Formula/<br/>the Homebrew tap"]
        listings["server.json, llms.txt,<br/>context7.json, install.sh"]
    end
    subgraph checks["Checks"]
        validation["validation/<br/>gnumeric, r, games, sweep,<br/>repo, mermaid"]
        testdata["test-data/<br/>models the tests read"]
        workflows[".github/workflows/<br/>CI, validation, weekly, release,<br/>pages, diagrams, install, expected values,<br/>CodeQL, Scorecard"]
        scripts["scripts/<br/>coverage, release checksums,<br/>the Homebrew formula"]
    end
    docs["docs/<br/>this documentation"]
    src --> wasm --> studio
    schema --> src
    schema --> editors
    examples --> src
    examples --> studio
    validation --> src
    workflows --> validation
    workflows --> scripts
    scripts --> formula
    examples --> skills
```

| Folder | What it holds |
| --- | --- |
| `src/` | The engine crate and the `forge` binary. [01](01-COMPONENT-ARCHITECTURE.md) maps every module. |
| `forge-wasm/` | The browser build: one function, `call(tool, request)`, over the engine's `*_core` functions (and `version()`). Its `tests/` holds the cases that compare its answers with the native ones (JSON and Node, no Rust tests). |
| `studio/` | Forge Studio: a static page, a worker that runs forge-wasm, and Node tests that compare the page with Forge. |
| `schema/` | One JSON Schema per model format (`forge-v5.6.0.schema.json`, ...), embedded in the binary and copied to the VS Code extension. [schema/README.md](../../schema/README.md) says what each version adds. |
| `examples/` | Example models. Some are built into the binary (`forge examples`) and into Studio's sets; tests run every one. |
| `validation/` | Suites that check Forge against other engines (Gnumeric, LibreOffice, R, Gambit, axelrod, egttools), checks of the repository itself (`repo`), and the check that every Mermaid diagram renders (`mermaid`). [07](07-TESTING-ARCHITECTURE.md). |
| `editors/vscode/` | A VS Code extension: syntax colours (also used by Studio's editor) and the schemas. |
| `test-data/` | Models the unit tests read. |
| `skills/` | The agent skill (`forge-modelling/SKILL.md`, and its `references/yaml.md` of models to copy), which is also the Claude Code plugin `mollendorff-forge` (`skills/.claude-plugin/plugin.json`, ADR-086, ADR-088). |
| `plugins/`, `.claude-plugin/` | The Claude Code plugin `mollendorff-forge-mcp`, which declares `forge mcp` and nothing else, and the marketplace that lists both plugins (ADR-086). |
| `Formula/` | The Homebrew formula: this repository is the tap. The release's `homebrew` job writes it. |
| `scripts/` | What CI and the release run beside cargo: the coverage run and its misses, the release's checksums, the Homebrew formula, the check of expected values. |
| Root files | `install.sh` (the installer), `server.json` (the MCP Registry's entry), `llms.txt` and `context7.json` (the pages for agents and for Context7), `CITATION.cff`, `.well-known/security.txt`. |
| `docs/` | User documentation, the architecture (this folder) and posts. |
| `.asimov/` | The project conventions and lanes (`project.yaml`), each lane's roadmap (`roadmap/<lane>.yaml`) and the record of what was done (`roadmap.yaml`); roadmap ids such as `T1-COVERAGE-GATE` refer to them. |

## Principles

Each of these is a decision someone made, with the record of why. [14 - Ideas across every part](14-CROSSCUTTING.md) follows seven of them (one engine, no state, determinism, how two numbers compare, refusing rather than guessing, a receipt for every number, Unicode names) through the parts that keep each and the check that fails when it breaks.

| Principle | What it means in the code | Decided in |
| --- | --- | --- |
| The model is text in git | YAML, not a binary format; results are written back into the file so a diff shows them; comments and layout are kept byte for byte | ADR-009, ADR-010, ADR-051 |
| One engine, many doors | Every command on a model is a `*_core` function that returns a value and prints nothing; the CLI prints it, MCP and REST serialize it, forge-wasm returns it as JSON | ADR-047, ADR-055, [14](14-CROSSCUTTING.md#one-engine-behind-four-ways-in) |
| Excel's meaning, checked | Functions have Excel's names and results; every function is compared with Gnumeric or LibreOffice, the analytics with R, the games with Gambit | ADR-007, ADR-037, ADR-057, ADR-062 |
| Deterministic | The same model gives the same numbers: seeded simulations, a fixed calculation order, results rounded to Excel's 15 digits when written | ADR-016, ADR-065, ADR-066, [STABILITY.md](../STABILITY.md), [14](14-CROSSCUTTING.md#determinism) |
| Fail loudly, and all at once | An unknown name or a bad formula is an error that names the cell; every cell that does not depend on it is still calculated, so those errors come in one report. A cycle names its members and stops the calculation before any cell | [03](03-FORMULA-EVALUATION.md), [04](04-DEPENDENCY-RESOLUTION.md), [14](14-CROSSCUTTING.md#refusing-rather-than-guessing) |
| Nothing hidden from the gates | 100% coverage, pedantic clippy, inline tests, no file over 1,500 lines, no way round any of them | [AGENTS.md](../../AGENTS.md), ADR-004 |
| Libraries before our own code | A stable library wins unless our own code is more correct, simpler, or does what the library cannot | [AGENTS.md](../../AGENTS.md), ADR-070, ADR-072 |
| A small browser download | Forge Studio's WebAssembly stays under 3,000,000 bytes gzipped | ADR-070 |

## Where to go next

- To change how a model is read: [02 - Data model](02-DATA-MODEL.md).
- To change how formulas are calculated, or add a function: [03 - Formula evaluation](03-FORMULA-EVALUATION.md), then [10 - Extending Forge](10-EXTENDING-FORGE.md).
- To add a command, an MCP tool or a Studio view: [06 - Interfaces](06-INTERFACES.md).
- To find the page for a reader (a new user, an AI agent, a pipeline, an embedder, a contributor): [docs/README.md](../README.md), the index of the documentation (ADR-078).
- To know what will check your change: [07 - Testing architecture](07-TESTING-ARCHITECTURE.md).
- To know how a release reaches users and agents, and which version each channel gives: [11 - Distribution](11-DISTRIBUTION.md).
- To know what each way in trusts, and what stops a hostile model, link, workbook or agent: [12 - Security](12-SECURITY.md).
- To know how big a model can be, how long a call takes and what stops one that asks too much: [13 - Limits](13-LIMITS.md).
- To know which parts keep an idea that holds everywhere (determinism, refusing rather than guessing, Unicode names, ...) and what fails when one breaks: [14 - Ideas across every part](14-CROSSCUTTING.md).
- To follow a user through the containers in time (an agent that finds Forge, a modeller from Excel, a Studio link opened offline, a pipeline, an embedder), each step with the guide page that teaches it: [15 - The paths users take](15-USER-PATHS.md).
- To know what is known and not fixed, its effect and who owns it: [16 - Known risks and debt](16-RISKS.md).
