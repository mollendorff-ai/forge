# 15 - The paths users take

[00](00-OVERVIEW.md#level-1-system-context) draws four kinds of user beside Forge and the containers each reaches; this page follows them in time. Each path is a sequence diagram of the containers it crosses, then a table of its steps, each with the container and code that does it and the page of the guide that teaches it. What the agent trials found on the way, and what no page teaches, follow the paths.

Read on 2026-12-06, on `main` at d849cd7.

| Path | Who | Containers it crosses | Taught by |
| --- | --- | --- | --- |
| [An agent finds Forge and answers with it](#an-agent-finds-forge-and-answers-with-it) | AI agent | the repository on GitHub (plugins, skill, `llms.txt`), the MCP Registry, GitHub Releases, `forge mcp` or `forge`, the engine | [Forge with an AI](../guide/ai.md), [lesson 1](../guide/01-first-ten-minutes.md), [lesson 3](../guide/03-keeping-a-model.md), [Numbers in a write-up](../guide/write-ups.md) |
| [A modeller brings a workbook from Excel](#a-modeller-brings-a-workbook-from-excel) | Modeller | `forge`, the engine's importer and exporter, git, the spreadsheet | [FEATURES.md](../FEATURES.md#excel-integration), [lesson 3](../guide/03-keeping-a-model.md), [PROMPTS.md](../PROMPTS.md#2-bring-a-workbook-in-from-excel-and-back); no lesson (a gap) |
| [A person opens a Studio link, offline, and shares one](#a-person-opens-a-studio-link-offline-and-shares-one) | Modeller, or anyone sent a link | GitHub Pages, the offline cache, the Studio page, the Forge worker, Studio's storage | [Forge Studio, a tour](../guide/studio.md), [Numbers in a write-up](../guide/write-ups.md#a-link-to-the-model-in-studio) |
| [A program checks models on every pull request](#a-program-checks-models-on-every-pull-request) | Program | GitHub Releases, `forge`, the engine | [Models checked on every pull request](../guide/pipeline.md) |
| [A Rust developer embeds the engine](#a-rust-developer-embeds-the-engine) | Rust developer | crates.io, the engine library | [EMBEDDING.md](../EMBEDDING.md), not the guide |

## An agent finds Forge and answers with it

An agent never finds Forge by itself (see [what the trials found](#what-the-agent-trials-found)): a person installs the skill or the server once, or puts Forge in the system prompt, and from then on the agent reaches for it whenever a question rests on figures. The path below is the MCP server's; with the skill alone, the agent runs the same commands in a shell (`forge calculate` for `forge_calculate`), as the skill's steps say.

```mermaid
sequenceDiagram
    actor Person
    participant Agent as AI agent and its client
    participant Repo as The repository on GitHub<br/>marketplace, skill, llms.txt, install.sh
    participant Reg as MCP Registry
    participant Rel as GitHub Releases
    participant MCP as forge mcp
    participant Eng as Engine library
    participant Files as Model files

    Person->>Agent: install the plugins, or the skill
    Agent->>Repo: /plugin marketplace add mollendorff-ai/forge
    Repo-->>Agent: the skill and the server's entry, no binary (ADR-086)
    opt a client that reads the Registry
        Agent->>Reg: find io.github.mollendorff-ai/forge
        Reg-->>Agent: the command forge mcp (server.json)
    end
    Agent->>Repo: fetch install.sh
    Agent->>Rel: install.sh: the latest release and checksums.txt
    Rel-->>Agent: forge in ~/.local/bin, checked
    Agent->>MCP: start forge mcp, list the tools
    MCP-->>Agent: 24 tools, and instructions that say when
    Person->>Agent: a question that rests on figures
    Agent->>MCP: forge_examples name=reference, forge_schema summary
    MCP-->>Agent: a model of each kind, the format's keys
    Agent->>Files: writes model.yaml
    Agent->>MCP: forge_calculate model.yaml
    MCP->>Eng: calculate_core
    Eng->>Files: results written back, the old file kept as .bak
    Agent->>MCP: forge_validate model.yaml
    MCP->>Eng: validate_core
    Eng-->>Agent: passed true, or the cell that is wrong
    Agent->>MCP: forge_calculate markdown: its answer, each number a [?] link to a result
    MCP->>Eng: each link filled with its result
    MCP-->>Agent: the answer, every number Forge's
    Agent-->>Person: the answer, and the YAML to keep
```

| Step | Container | Code | Taught by |
| --- | --- | --- | --- |
| Installs the skill and the server's entry | The repository on GitHub, as a Claude Code marketplace; or `npx skills add` for other clients | `.claude-plugin/marketplace.json`, `skills/.claude-plugin/plugin.json`, `plugins/mollendorff-forge-mcp/` (ADR-086) | [ai.md](../guide/ai.md#the-skill-and-the-server-as-plugins-in-claude-code), [the skill](../guide/ai.md#the-forge-skill) |
| Finds the server in a client's list, or reads the docs | MCP Registry; the pages `llms.txt` lists; Context7 | `server.json`, `llms.txt`, `context7.json` | [ai.md](../guide/ai.md#the-mcp-server-in-an-ai-client) |
| Installs the binary | GitHub Releases, through `install.sh` | `install.sh`: the latest tag, the archive, its checksum | [lesson 1](../guide/01-first-ten-minutes.md#install-forge) |
| Starts the server and reads when to use it | `forge mcp` | `INSTRUCTIONS` in `src/mcp/server.rs` | [ai.md](../guide/ai.md#what-the-ai-does-with-it) |
| Reads a model to follow | `forge mcp` | `forge_examples name=reference`, which serves `skills/forge-modelling/references/yaml.md` (ADR-088); `forge_schema` with `summary` | [ai.md](../guide/ai.md#what-the-ai-does-with-it) |
| Writes and calculates the model | `forge mcp`, the engine | `calculate_core`; the results written into the file, as [02](02-DATA-MODEL.md) says | [lesson 2](../guide/02-a-first-model.md), [lesson 3](../guide/03-keeping-a-model.md#forge-calculate-writes-the-results) |
| Checks it | `forge mcp`, the engine | `validate_core`: `passed`, a stale result, a failed `expect:` | [lesson 3](../guide/03-keeping-a-model.md#forge-validate-the-results-are-out-of-date), [rules for an agent](../guide/ai.md#rules-for-an-agent-in-your-model-repository) |
| Writes its answer with each number a link | `forge mcp`, the engine | the write-up read by calculate and validate (ADR-085, [01](01-COMPONENT-ARCHITECTURE.md)) | [Numbers in a write-up](../guide/write-ups.md#with-an-ai) |

An agent called from a program takes the same path with Forge installed where the program runs and one line of its system prompt saying so ([ai.md](../guide/ai.md#an-agent-called-from-a-program)).

### What the agent trials found

The trials of fresh agents (run in `mollendorff-ai/forge-agent-trial`) are what this path is drawn from. The rounds below were the manual lane's (`M-AGENT-*`); since 2026-12-08 the audit lane runs them (ADR-090), and the manual lane makes the fixes they call for (M-AGENT-WEAK-FIXES, M-HAIKU-LOADS-SKILL):

- **Nothing installed, nothing found.** Agents with web search and nothing installed never searched, asked or not whether there is a tool for it (rounds A and the cold search of 2026-12-06): each answered by hand or in its own Python. The listings (Registry, `llms.txt`, Context7) reach an agent only once someone has installed Forge or named it.
- **Installed is not enough; told when is.** With the server connected and no word on when to use it, none of five called a tool (round M); with the rules of [ai.md](../guide/ai.md#rules-for-an-agent-in-your-model-repository) in `CLAUDE.md`, all five did (round N). The server's instructions now begin with when (F-MCP-WHEN): with them, five of five used the tools on round W's prompts, against one of five on the same prompts without them; Haiku 5.5 with the server alone calculated every model at the first try (M-AGENT-WEAK-MODEL).
- **Where Forge is right and the agent alone is not.** A choice made in turn (the settlement) was answered wrong by hand five times (68% where rolling the tree back gives 65.4%); an uncertain input was held at its likely value. The skill's second step and the server's instructions now name the four parts a model must not leave out (M-AGENT-WEAK-FIXES, F-MCP-WHEN-PARTS).
- **The install step on a limited network.** `install.sh` could not read where `releases/latest` redirects and told the agent to pin a release twelve versions old; it now tries the download path and GitHub's API too (E-INSTALL-LATEST-FALLBACK).
- **A client with no MCP.** Grok on a phone connects no server: the skill's `references/yaml.md` pasted with the question, and Forge installed in its own sandbox with `install.sh`, gave the example's figures (M-AGENT-OTHER-MODEL).

## A modeller brings a workbook from Excel

A person whose model is a workbook brings it in once, keeps it as text in git, and gives a workbook back to whoever lives in Excel.

```mermaid
sequenceDiagram
    actor Modeller
    participant CLI as forge
    participant Imp as Engine: ExcelImporter
    participant Calc as Engine: calculator
    participant Exp as Engine: ExcelExporter
    participant Files as Model files
    participant Git as git
    participant Sheet as Spreadsheet

    Modeller->>CLI: forge import budget.xlsx budget.yaml
    CLI->>Imp: read each sheet: scalars or a table
    Imp->>Sheet: cells, formulas, layout
    Imp-->>CLI: a ParsedModel, each formula kept or a value with its reason
    CLI->>Files: budget.yaml, and each included file beside it
    Modeller->>CLI: forge calculate budget.yaml
    CLI->>Calc: calculate_core
    Calc->>Files: results written back, budget.yaml.bak kept
    Modeller->>Git: git add, git commit
    Modeller->>CLI: forge edit --set, then forge calculate
    CLI->>Files: one line changed, the results it moved
    Modeller->>Git: git diff shows both, one commit
    Modeller->>CLI: forge validate budget.yaml
    CLI-->>Modeller: exit 0, or the result that is out of date
    Modeller->>CLI: forge export budget.yaml budget.xlsx
    CLI->>Exp: export_core
    Exp->>Sheet: live formulas, a sheet per table and group
    Exp-->>Modeller: what Excel cannot hold, listed as not exported
```

| Step | Container | Code | Taught by |
| --- | --- | --- | --- |
| Imports the workbook | `forge`, the engine's importer | `src/excel/importer/`: which sheets are scalars (`layout.rs`, `cells_read.rs`), formulas translated back (`workbook_refs/reverse.rs`) ([05](05-EXCEL-INTEGRATION.md#import)) | [FEATURES.md](../FEATURES.md#import-forge-import), `forge import --help`; no lesson |
| Calculates it | `forge`, the engine | `calculate_core`, the results written into the file | [lesson 3](../guide/03-keeping-a-model.md#forge-calculate-writes-the-results) |
| Keeps it in git | git, outside Forge | the file is text; `*.bak` in `.gitignore` | [lesson 3](../guide/03-keeping-a-model.md#keep-it-in-git) |
| Changes an input | `forge`, the engine | `edit` keeps a change only if the model reads back with it (ADR-075) | [lesson 3](../guide/03-keeping-a-model.md#change-it-with-forge-edit) |
| Checks every stored result | `forge`, the engine | `validate_core`, its exit status | [lesson 3](../guide/03-keeping-a-model.md#forge-validate-the-results-are-out-of-date) |
| Exports a workbook | `forge`, the engine's exporter | `export_core`, `src/excel/exporter/`; what is not exported from `carried.rs` ([05](05-EXCEL-INTEGRATION.md#export)) | [FEATURES.md](../FEATURES.md#export-forge-export), [WORKFLOWS.md](../WORKFLOWS.md#1-a-person-alone) |

The same path through an AI is [PROMPTS.md](../PROMPTS.md#2-bring-a-workbook-in-from-excel-and-back)'s second prompt, run by a fresh agent twice. In Studio, Files opens a workbook through forge-wasm's `import` and saves one through its `export`, so a person with nothing installed takes this path in a browser tab, without git.

## A person opens a Studio link, offline, and shares one

A link carries its model after the `#` (ADR-080), so it reaches the tab and no server. Studio's files are kept on the device after the first visit, so the second opens with no connection.

```mermaid
sequenceDiagram
    actor Person
    participant SW as Offline cache<br/>studio/sw.js
    participant Pages as GitHub Pages
    participant Page as Studio page<br/>link.js, app.js
    participant Store as Studio's storage
    participant Worker as Forge worker<br/>forge-wasm

    Note over Person,Pages: once, with a connection
    Person->>Pages: forge.mollendorff.ai
    Pages-->>SW: install: every file of the page, in a cache named by their content
    Note over Person,Worker: later, offline
    Person->>Page: opens a link, the model after the hash
    Page->>SW: fetch the page, the query ignored
    SW-->>Page: the page's files from the cache
    Page->>Page: link.js reads name, yaml or gzip
    Page->>Person: asks first, if the open files are the person's own
    Page->>Store: the model kept as files opened from the device
    Page->>Worker: call model, then calculate
    Worker-->>Page: the cards' numbers, the answer card
    Person->>Page: a new price
    Page->>Worker: call edit, then calculate
    Worker-->>Page: one line of YAML changed, every result again
    Note over Page,Worker: or Forge's refusal, said in a sentence by refusal.js
    Person->>Page: Files, Copy
    Page-->>Person: a link with the model gzipped after the hash
    Person->>Page: Files, Save
    Page->>Worker: call export
    Worker-->>Page: the workbook's bytes
    Page-->>Person: the YAML or the .xlsx, by the share sheet or a download
```

| Step | Container | Code | Taught by |
| --- | --- | --- | --- |
| The first visit keeps the page | Offline cache, GitHub Pages | `studio/sw.js`: every file at install, a new release whole when Studio is next opened | [studio.md](../guide/studio.md#keep-your-work), [studio/README.md](../../studio/README.md#a-link-that-carries-a-model) |
| Opens a link | Studio page | `studio/link.js`: the fragment read whole or not at all; the query carries only `?example=` and `&model=` | [studio.md](../guide/studio.md#open-a-model), [write-ups.md](../guide/write-ups.md#a-link-to-the-model-in-studio) |
| Starts a model of their own | Studio page, Forge worker | New model, on the welcome card and on Files: a group and its first input written as a file of three lines (`studio/newmodel.js`), which Forge reads like any other, then Add open on the group | [studio.md](../guide/studio.md#a-model-of-your-own) |
| Keeps the model | Studio's storage | `localStorage`, `app.js` alone ([06](06-INTERFACES.md#the-browser-forge-wasm-and-forge-studio)) | [studio.md](../guide/studio.md#keep-your-work) |
| Calculates | Forge worker | `studio/forge.js`, `studio/worker.js`, `call` in `forge-wasm/src/lib.rs` on files in memory | [studio.md](../guide/studio.md#open-a-model) |
| Changes a number | Studio page, Forge worker | `edit` then `calculate` (ADR-075); a change Forge refuses is shown in its words, the failed formula first, without the command line's wrapping (`studio/refusal.js`) | [studio.md](../guide/studio.md#change-a-number) |
| Shares a link | Studio page | Copy on Files, the `gzip=` form (`studio/link.js`) | [studio.md](../guide/studio.md#keep-your-work) |
| Saves the YAML or a workbook | Studio page, Forge worker | `export` (`export_bytes_core`), the share sheet where there is one (`studio/app.js`) | [studio.md](../guide/studio.md#keep-your-work) |

A device that has never opened Studio needs a connection once; a link opened there before that gets the browser's own offline page. A link written by `forge calculate --studio-link` takes the same path from a write-up, and `forge validate` fails when the link is older than the model ([write-ups.md](../guide/write-ups.md#a-link-to-the-model-in-studio)).

## A program checks models on every pull request

A repository of models with `examples/pipeline/forge.yml` as its workflow: the pull request's diff is the change and the results it moved, and `forge validate` is the gate.

```mermaid
sequenceDiagram
    actor Author
    participant GH as Pull request
    participant Runner as GitHub Actions runner
    participant Rel as GitHub Releases
    participant CLI as forge
    participant Files as Model files

    Author->>GH: a change to a model, with the results it moved
    GH->>Runner: the workflow, read-only
    Runner->>Rel: install.sh, the release FORGE_VERSION names
    Rel-->>Runner: forge, checked against checksums.txt
    Runner->>CLI: forge validate *.yaml
    CLI->>Files: every formula, stored result and expect:
    alt a result out of date, a formula failed, an expect: not met
        CLI-->>Runner: exit 1, the cell named
        Runner-->>GH: the check fails
    else all hold
        CLI-->>Runner: exit 0
        Runner->>CLI: forge report --format json, --format markdown
        CLI-->>Runner: results as JSON, and a table
        Runner-->>GH: the run's page, the artifact results
    end
```

| Step | Container | Code | Taught by |
| --- | --- | --- | --- |
| Installs a pinned release | GitHub Releases, through `install.sh` | `examples/pipeline/forge.yml`'s `FORGE_VERSION` | [pipeline.md](../guide/pipeline.md#the-workflow) |
| The gate | `forge`, the engine | `validate_core`; the exit codes | [pipeline.md](../guide/pipeline.md#the-gate-forge-validate), [pipeline.md](../guide/pipeline.md#a-formula-with-no-result) |
| The results for the next program | `forge`, the engine | `forge report`, as JSON and as Markdown | [pipeline.md](../guide/pipeline.md#the-workflow) |
| What the reviewer reads | the pull request | the diff of the model's text | [pipeline.md](../guide/pipeline.md#what-a-pull-request-shows) |

A program that calls Forge per request rather than per pull request runs `forge serve` and calls `/api/v1/...` ([08](08-API-SERVER-ARCHITECTURE.md)); no guide page teaches it, and [EMBEDDING.md](../EMBEDDING.md#the-rest-api) is its page.

## A Rust developer embeds the engine

The guide is for people who use Forge; a program that links it is taught by [EMBEDDING.md](../EMBEDDING.md#the-library).

```mermaid
sequenceDiagram
    actor Dev as Rust developer
    participant Crates as crates.io
    participant App as Their program
    participant Eng as Engine library

    Dev->>Crates: mollendorff-forge, default-features = false
    Crates-->>App: the crate, compiled in
    App->>Eng: parse_model, then a *_core function
    Eng-->>App: a value, nothing printed
```

The crate built without default features has no command line and no Excel (`cargo clippy --lib --no-default-features` keeps it building); [01](01-COMPONENT-ARCHITECTURE.md#feature-builds) says what each feature adds.

## Gaps found

- **No lesson brings a workbook in.** The guide's lessons start from YAML; `forge import` and `forge export` are taught only by the reference ([FEATURES.md](../FEATURES.md#excel-integration)), by [WORKFLOWS.md](../WORKFLOWS.md#1-a-person-alone) in one line, and by a prompt for an AI ([PROMPTS.md](../PROMPTS.md#2-bring-a-workbook-in-from-excel-and-back)). A modeller whose model is a workbook, with the spreadsheet page 00 draws beside Forge, has no lesson. Filed for the manual lane: M-GUIDE-EXCEL.
- **An agent's path starts with a person.** The trials show no agent finds Forge unprompted, so the listings serve agents whose person already chose Forge. This is known and the manual lane's to weigh (M-QUESTION-PAGES-TRIAL's decision of 2026-12-01); nothing to file.
