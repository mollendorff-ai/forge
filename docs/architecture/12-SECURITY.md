# 12 - Security

What each way into Forge trusts, what can attack it, and what stops each attack: the code or the check that does, and what is left to the person who runs Forge. [SECURITY.md](../../SECURITY.md) says how to report a problem and what is in scope; [08](08-API-SERVER-ARCHITECTURE.md#security) draws `forge serve`'s own checks step by step. This page is the view across all of them.

Forge is a calculator that runs as the user who starts it. A model is data: its formulas are evaluated by Forge's own functions, none of which runs a program, opens a file or reaches the network. The one command that reaches the network is `forge update`, and Forge Studio talks only to its own site. So the questions are which files each way in can read and write, who can ask it to, and what a hostile model, workbook or link can cost.

| | Code |
| --- | --- |
| The folder requests stay inside (`--root`) | `Root` in `src/path_root.rs` |
| The folder `forge mcp` stays inside by default | `McpArgs::root` in `src/cli/run.rs` |
| A model sent as text, and its includes | `resolve_model_input`, `check_inline_include_path` in `src/inline_model.rs` |
| The files a model includes, checked before they are read | `check_included_files` in `src/parser/mod.rs`, `MAX_INCLUDE_READS` in `src/parser/includes.rs` |
| `forge serve`'s token, `Origin` and `Host` checks and settings | `ApiConfig::check`, `listed_origin`, `guard`, `tokens_match` in `src/api/server.rs` |
| A formula's depth, and a `LAMBDA`'s | `MAX_DEPTH` in `src/core/array_calculator/parser.rs`, `MAX_CALLS` in `src/core/array_calculator/evaluator/recursion.rs` |
| A Studio link's size and the question before it replaces files | `studio/link.js`; the Content Security Policy in `studio/index.html` |
| A Studio link in a write-up | `src/receipts/studio.rs` |
| A download's checksum | `src/cli/commands/update.rs`, `install.sh` |
| The checks of the supply chain | `.github/workflows/weekly.yml`, `.github/workflows/codeql.yml`, `.github/workflows/scorecard.yml`, `.github/workflows/release.yml`, `.github/dependabot.yml`, `validation/repo/src/workflows_doc.rs` |

## The boundaries

Each way in at C4 level 2 (the legend is in [00](00-OVERVIEW.md#reading-the-diagrams)), with the sources it must not trust on the left and the check that stands between each and the user's files on the arrow. The engine is inside each container and is not drawn.

```mermaid
flowchart LR
    subgraph untrusted["What Forge does not trust"]
        injected["<b>An agent's choice of paths</b><br/>[External]<br/>a prompt injected into what it read"]:::external
        hostile[("<b>A model, a workbook, a link</b><br/>[External]<br/>written by someone else")]:::external
        webpage["<b>A web page</b><br/>[External]<br/>open in the user's browser"]:::external
        network["<b>Another machine</b><br/>[External]<br/>on the network"]:::external
    end
    subgraph machine["The user's machine: everything runs as the user"]
        cli["<b>forge</b><br/>[Container: the command line]<br/>no folder limit"]:::container
        mcp["<b>forge mcp</b><br/>[Container: stdio]<br/>Root: the folder it starts in"]:::container
        serve["<b>forge serve</b><br/>[Container: HTTP]<br/>Root only with --root"]:::container
        files[("<b>The user's files</b><br/>[External]")]:::external
    end
    subgraph tab["A browser tab: Forge Studio's origin"]
        studio["<b>Forge Studio</b><br/>[Container: page, worker, forge-wasm]<br/>no disk, no network but its own site"]:::container
        store[("<b>localStorage</b><br/>the open models")]:::container
    end

    hostile -- "the user runs it" --> cli
    injected -- "tools/call [stdio]:<br/>Root::file, Root::model" --> mcp
    hostile -- "content: plain relative includes only;<br/>a file: its includes checked first" --> mcp
    network -- "[HTTP] ApiConfig::check: no token,<br/>no listening off this machine; guard: the token" --> serve
    webpage -- "[HTTP] listed_origin: its Origin;<br/>guard: the Host header" --> serve
    hostile -- "a link after the #: 2,000,000 bytes at most,<br/>asks before replacing; CSP" --> studio
    cli -- "any path" --> files
    mcp -- "inside the root" --> files
    serve -- "inside --root, or any path" --> files
    studio --> store
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class untrusted,machine,tab boundary
```

## What each way in trusts

| Way in | Who calls it | What it can reach | What it trusts | Its boundary |
| --- | --- | --- | --- | --- |
| The command line | the user, or a script the user runs | every file the user can | the user, and the model the user names: a model may include any file | none of its own: it is the user |
| `forge mcp` | the MCP client that started it, over stdio; no network | the files inside its folder: the one it starts in, `--root DIR`, or every file with `--any-path` | the client process, not the paths its agent chooses | `Root` on every path a tool takes and every file a model includes |
| `forge serve` | whatever reaches its port: this machine by default, the network with a token | every file the user can, or those inside `--root` | the holder of the token; with no token, anything on this machine | `ApiConfig::check`, `listed_origin`, `guard`, `Root` with `--root`, axum's 2 MB body limit |
| Forge Studio | the person in the tab, and whoever wrote the link they opened | the files the page holds in `localStorage` and sends to its worker; no disk | its own site only (`connect-src 'self'`) | the Content Security Policy, `readLink`'s limits, the question before a link replaces files |
| The library | the program it is compiled into | what that program gives it | its caller, wholly | none: the embedding program's ([EMBEDDING.md](../EMBEDDING.md)) |

`Root` resolves a path as the system would, `..` and symbolic links followed, and refuses it unless it is inside the folder, for reading and for writing; a path that does not exist yet is resolved from the deepest part that does, and a link to a missing file is refused, since writing it would create the file wherever the link points. For a model, every file it includes, directly or through another include, is checked before any is opened (`Root::model`).

## Threats, and what stops each

| Threat | Way in | What stops it | What is left to the user |
| --- | --- | --- | --- |
| An agent, or a prompt injected into one, names a file outside the project (`../`, `~/.ssh/`, a link out) | `forge mcp`; `forge serve` | `Root::file` refuses it after resolving `..` and links; `forge mcp` has a root by default, the folder it starts in; tested in `mod root` of `src/mcp/mod.rs` and of `src/api/mod.rs` | `--any-path`, or a server started in the home folder, reaches all of it; `forge serve` without `--root` reaches every file the user can |
| A model includes a file outside the folder | `forge mcp`; `forge serve --root` | `Root::model`: `check_included_files` hands each path the parser would open to the root first, through nested includes | on the command line a model includes what it names: calculate a model from someone else only as far as you would read the YAML files it names |
| A model sent as text names includes that leave its temporary folder (`/etc/...`, `../`) | `forge mcp`; `forge serve` | `check_inline_include_path`: only plain relative paths, at every level of includes; text of several documents is refused, so no include goes unread by the check | nothing |
| A process changes links inside the root while a request runs | `forge mcp`; `forge serve` | nothing: the check runs before the command, and the root is a limit on what requests name, not a sandbox (`src/path_root.rs`, SECURITY.md) | give no untrusted process write access inside the root |
| A request overwrites a file inside the root that is not a model | `forge mcp`; `forge serve` | nothing yet: `forge_export` writes its workbook to any name it is given, and `forge_import` writes its YAML over any file (both seen on 2026-12-06); filed as E-EXPORT-IMPORT-TARGETS | keep the root's folder in git; a root holds models, not code |
| A web page in the user's browser calls `forge serve` on this machine | `forge serve` | `listed_origin` refuses, on every route, a request whose `Origin` (which a browser sends from a page) is neither the server's own nor listed by `--cors-origin`; this matters most for the tool routes, which read a `text/plain` body, and a browser sends such a request without a preflight (found while writing this page, fixed on 2026-12-06 in #638); `guard` refuses a `Host` header that does not name this machine (DNS rebinding); with no CORS layer, a preflight from another origin finds no answer | a browser or extension that strips `Origin` would get past the first check: a token closes that too, since a page cannot send `Authorization` without a preflight |
| A caller on the network without the token | `forge serve` | `ApiConfig::check` refuses to listen off this machine without a token, and an empty token; `guard` asks for it on every path under `/api/` and compares it in constant time (`tokens_match`); `/`, `/health` and `/version` answer without it and name no file | the token crosses the network in clear: `forge serve` has no TLS, so put a TLS proxy in front; there is no rate limit |
| A formula nested deep enough to overflow the stack | every way in | the parser refuses a formula nested more than 128 levels deep (`MAX_DEPTH`) | nothing |
| A `LAMBDA` that calls itself without end, which overflowed the stack and ended the process for every other request (fixed on 2026-12-31) | every way in | a call more than 512 deep (`MAX_CALLS` in `src/core/array_calculator/evaluator/recursion.rs`) is `#NUM!`, and the whole recursion with it, so a body that calls itself twice ends at once; the stack grows as the calls need it (the `stacker` crate), and a browser's module, whose stack cannot grow, refuses sooner ([13](13-LIMITS.md#limits-on-a-model)) | nothing |
| A decision tree whose nodes chain deep enough to overflow the stack | every way in | the walks keep a stack of their own, not recursion, so a chain of 100,000 nodes is walked on a thread of 2 MiB ([13](13-LIMITS.md#what-ends-a-request)); chance nodes nested more than 1,000 deep are refused, as the optimal path's text grows with their square | nothing |
| YAML that expands to more than it is: aliases of aliases, merge keys | every way in | yaml_serde stops at its repetition limit ("repetition limit exceeded", checked on 2026-12-06); a merge key is refused (ADR-071) | nothing |
| Includes that fan out: one file included under many names at many depths, or a cycle | every way in | more than 1,000 included files read refuses the model (`MAX_INCLUDE_READS`); a file that includes itself is a cycle, refused | nothing |
| A model that asks for huge work: a huge array, a long simulation | every way in | `SEQUENCE` and `RANDARRAY` refuse more than 1,048,576 values, `REPT` a text over 32,767 characters (`src/core/array_calculator/evaluator/array/generators.rs`); a simulation more than 1,000,000 draws (`MonteCarloConfig::validate` in `src/monte_carlo/config.rs`); a body over 2 MB is refused by `forge serve` | neither server has a timeout: a request runs until it ends, and `forge serve` runs each tool on a blocking thread. Behind a proxy with a timeout, and with a token, only the token's holders can spend it; [13](13-LIMITS.md) has what each analysis costs |
| A bug that panics while serving | `forge mcp`; `forge serve` | the request ends and the server goes on (ADR-089): a `500` or a JSON-RPC error | running out of memory aborts the process, as it does for any Rust program |
| A hostile workbook on import | the command line; `forge mcp`; `forge serve` | calamine reads the cells and formulas; no macro runs, and a formula becomes Forge's, which runs no program; a sheet is bounded by Excel's 1,048,576 rows. In a release build a workbook of 8.8 MB and 100,000 rows was read in 30 s, and the time grows as the square of the rows ([13](13-LIMITS.md#measured-times)). Over REST and MCP the import takes a path, never the file's bytes | there is no limit on a workbook's size: import one you trust as much as its size |
| A Studio link carrying a hostile or huge model | Forge Studio | `readLink` stops at 2,000,000 bytes of text, while still unpacking; a link that would replace files kept only in this browser asks first, and is taken out of the address once read (`studio/link.js`); the model stays after the `#`, which no browser sends to a server (ADR-080); the Content Security Policy runs only the site's own scripts and connects only to it | the numbers in a link are what its author wrote |
| A Studio link in a write-up | the command line; `forge mcp`; `forge serve` | its text is unpacked only to compare it with the model it names, and refused past the same 2,000,000 bytes (`MOST` in `src/receipts/studio.rs`) | nothing |
| A tampered download | `install.sh`; `forge update` | both fetch over HTTPS only and check the archive against the release's `checksums.txt`; each release has a build attestation and a cosign bundle per file (SECURITY.md) | the checksums sit next to the archives, so only `gh attestation verify` or `cosign verify-blob`, run by the user, proves the workflow built the file; neither installer runs them |
| A dependency with a known advisory, or a malicious one | the build | `Cargo.lock`, built with `--locked`; `cargo audit` weekly and on every change to `Cargo.lock` (`weekly.yml`), with no advisory ignored (`.cargo/audit.toml`); Dependabot weekly for crates and actions; CodeQL on the Rust and the workflows; an SBOM per release (`forge.cdx.json`) | a malicious version with no advisory yet passes every check until one is written |
| A compromised GitHub Action | CI and the release | every action is pinned to a commit's full sha, which `validation/repo/src/workflows_doc.rs` checks; each workflow declares its `permissions`; no workflow runs on `pull_request_target`; the MCP Registry is signed into with the job's OIDC token, and `mcp-publisher` is checked against its sha256; Scorecard grades the rest | the secrets the workflows hold: the crates.io token and the gist token of the badges |
| A plugin or skill that brings a binary | an agent's install | the plugin never fetches the binary (ADR-086): it declares `forge mcp`, found on the `PATH`, which only the binary's channels put there ([11](11-DISTRIBUTION.md)) | the skill is read from `main`, and an agent follows what it reads |

## The supply chain

From a change to the binary on a user's machine, each step and the check on it:

```mermaid
flowchart LR
    pr["a pull request"] -- "CI: clippy, tests, coverage,<br/>CodeQL, actions pinned,<br/>cargo audit on Cargo.lock" --> main["main"]
    dep["Dependabot"] -- "weekly: crates, actions" --> pr
    main -- "Auto Release tags it;<br/>Release builds --locked" --> rel["the release"]
    rel -- "checksums.txt, attestation,<br/>cosign bundles, SBOM" --> ghr["GitHub Releases"]
    ghr -- "install.sh, forge update:<br/>HTTPS, checksum" --> bin["forge on the machine"]
    ghr -. "gh attestation verify,<br/>cosign verify-blob (by hand)" .-> bin
    weekly["weekly.yml, Scorecard"] -. "each week" .-> main
```

[11](11-DISTRIBUTION.md) has every channel and how each is checked after a release; SECURITY.md has the commands that check a download.

## Gaps found

Found while writing this page (2026-12-06), each fixed or filed for the lane that owns it:

| Gap | Filed |
| --- | --- |
| A page of another origin could call `forge serve`'s tool routes on this machine with a `text/plain` body, which needs no preflight; `forge_edit` writes files | fixed at once, with the maintainer's leave, in #638 (`listed_origin`); M-CORS-ORIGIN-HELP for the manual lane's `--help` |
| `forge_export` and `forge_import` write over any file inside the root, whatever its name | E-EXPORT-IMPORT-TARGETS in the engine backlog |
