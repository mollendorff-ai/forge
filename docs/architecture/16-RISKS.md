# 16 - Known risks and debt

What is known and not fixed, in one place: each risk with its effect, the lane and roadmap item that own it, and the day it was last read against the code or the source that shows it. The pages before this one found most of them ([12](12-SECURITY.md#gaps-found), [13](13-LIMITS.md#gaps-found), [14](14-CROSSCUTTING.md#gaps-found), [15](15-USER-PATHS.md#gaps-found)); the rest were spread over the roadmaps, `clippy.toml` and [docs/SESSIONS.md](../SESSIONS.md).

A risk with an item is fixed by that item, in its lane. A risk marked _accepted_ was decided and is left as it is, for the reason given; it is here so that the decision is read again, not forgotten. Each release reads this page ([MAINTAINING.md](../MAINTAINING.md#making-a-release), step 4): a row whose item is done goes to [Closed](#closed), and a date older than the last release means the row is read again. `validation/repo/src/risks.rs` fails first when an open row names an item that is in no roadmap, or one that is done in a row not marked accepted.

Read on 2026-12-07, on `main` at f207752.

## Using Forge

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| `--root` is a limit on what a request names, not a sandbox | A process that changes links inside the root while a request runs can reach past it; the check runs before the command (`src/path_root.rs`) | accepted ([12](12-SECURITY.md#threats-and-what-stops-each)): give no untrusted process write access inside the root | 2026-12-07 |
| `forge_export` and `forge_import` write over any file inside the root | A request, or an agent misled by a document it read, can replace a file that is not a model | engine, E-EXPORT-IMPORT-TARGETS | 2026-12-07 |
| Neither server has a timeout or a rate limit | A slow request runs to its end, and so does one whose client has gone | accepted: a proxy in front ([13](13-LIMITS.md)) | 2026-12-07 |
| `forge serve` has no TLS | Its token crosses the network in clear | accepted: a TLS proxy in front ([08](08-API-SERVER-ARCHITECTURE.md)) | 2026-12-07 |
| A Bayesian network's inference takes nearly the cube of its nodes | 43 s for a chain of 2,000 | engine, E-BAYESIAN-COST | 2026-12-07 |
| `forge import` takes the square of a workbook's rows | 30 s for 100,000 rows; no limit on a workbook's size | engine, E-IMPORT-QUADRATIC | 2026-12-07 |
| A tornado's `steps` and real options' `monte_carlo_iterations` are checked and not used | A model asks for something Forge does not do, and is not told | engine, E-UNUSED-ANALYSIS-KEYS | 2026-12-07 |
| `TRUE` and numeric text typed as an argument are dropped | `NPV(0.1, -1000, TRUE, 500, "700")` is -495.87 where Excel's is -54.50 | engine, E-TYPED-LOGICAL-AND-TEXT-ARGS | 2026-12-07 |

## Checks that rest on review

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| Nothing holds forge-wasm's `TOOLS` to the MCP tools | A tool added to one way in and not the other goes unseen ([14](14-CROSSCUTTING.md#one-engine-behind-four-ways-in)) | engine, E-WASM-TOOLS-HELD | 2026-12-07 |
| Nothing fails when a `static` or cache that outlives a call is added | Two calls with the same files could give different answers, in a server or in Studio's worker | engine, E-NO-GLOBAL-STATE | 2026-12-07 |
| No test calculates, exports and imports a model with Unicode names end to end | A regression in one step breaks `hypothèses.coût_unitaire` with every unit test green | engine, E-UNICODE-NAMES-TESTED | 2026-12-07 |

## Ceilings close to their limit

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| MCP `tools/list` is about 27,965 bytes of the 28,000 `the_tool_list_stays_short` allows (`src/mcp/server.rs`) | A new tool or field fails the test until other text is shortened | whichever lane adds to it, by [SESSIONS.md](../SESSIONS.md); no item | 2026-12-07, the debug build of `main` |
| Studio's WebAssembly module is 2,331,912 bytes gzipped of ADR-070's 3,000,000 | Past the ceiling, `ci.yml`'s `forge-wasm` job fails; a library is never replaced for size alone under it (AGENTS.md) | engine, by ADR-070 | 2026-12-07, CI on `main` |

## Dependencies and the build

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| Crates allowed in two versions: getrandom and r-efi (jsonschema, ADR-072), syn 2 and 3, hashbrown 0.14 and 0.17 (yaml-edit through rowan, ADR-075) | A larger build and two copies to audit; each allowance ends when its library stops bringing the duplicate (`clippy.toml`, counted in `validation/repo/src/no_skipping.rs`) | the maintainer; engine, T1-NO-SKIPPING | 2026-12-07 |
| A malicious version of a dependency with no advisory yet | It passes `cargo audit`, Dependabot and CodeQL until one is written | accepted ([12](12-SECURITY.md#the-supply-chain)) | 2026-12-07 |
| `install.sh` and `forge update` check only the checksum beside the archive | A tampered release with a matching `checksums.txt` installs; only `gh attestation verify` or `cosign verify-blob`, run by hand, proves the workflow built it | accepted (SECURITY.md) | 2026-12-07 |
| GitHub's shortage of macOS arm64 runners | Install jobs are cancelled with no steps and no log | accepted, E-INSTALL-MACOS-QUEUE: re-run the job ([SESSIONS.md](../SESSIONS.md)) | 2026-12-07 |
| A GitHub Actions outage | A push gets no run, or a check stays queued for an hour (2026-12-02) | accepted: wait, never push an empty commit ([SESSIONS.md](../SESSIONS.md)) | 2026-12-07 |
| `.well-known/security.txt` expires on 2027-11-26 and no test fails when it passes | Security reports lose their stated address | engine, at a release before that date ([MAINTAINING.md](../MAINTAINING.md#making-a-release), step 2) | 2026-12-07 |
| Scorecard's Branch-Protection, Code-Review, CII-Best-Practices and Contributors are settings, not code | A low score the code cannot raise | the maintainer, S-SCORECARD-SETTINGS | 2026-12-07 |
| A tracked file `json` at the root is a debug print committed by mistake | Nothing reads it; it misleads a reader of the tree | engine, E-STRAY-JSON-FILE | 2026-12-07 |

## Reaching users and agents

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| An agent with nothing installed never looks for a tool | Forge reaches an agent only once a person installs it or names it ([15](15-USER-PATHS.md#what-the-agent-trials-found)) | manual, decided with M-QUESTION-PAGES-TRIAL | 2026-12-07 |
| The plugin is not yet in Anthropic's plugin directory; the first try failed | Claude Code's users who look there do not find it | features, F-PLUGIN-DIRECTORY | 2026-12-07 |
| Outside listings show an old Forge (LobeHub: the Elastic-2.0 licence) | A reader meets the wrong licence and wording | engine, T1-LISTINGS | 2026-12-07 |
| The skill and the docs are read from `main`, the binary is the last release | A flag merged since the release is named where the binary refuses it (`forge schema --summary`, 2026-12-05) | every lane, by [SESSIONS.md](../SESSIONS.md); accepted for the skill, which an agent follows as it reads it ([12](12-SECURITY.md#threats-and-what-stops-each)) | 2026-12-07 |
| No guide lesson brings a workbook in from Excel | A modeller whose model is a workbook has only the reference ([15](15-USER-PATHS.md#a-modeller-brings-a-workbook-from-excel)) | manual, M-GUIDE-EXCEL | 2026-12-07 |

## Closed

A risk leaves the tables above when its item is done, with the day and what closed it. The latest:

| Risk | Closed |
| --- | --- |
| `^` grouped right to left: `=2^3^2` was 512 in Forge and 64 in Excel and in the workbook `forge export` writes | 2026-12-08, E-POWER-LEFT-TO-RIGHT: `^` groups left to right, and the printer of `forge export`'s date rewrite keeps a power on its right in parentheses |
| XNPV and XIRR kept the fraction of a date: 123.7145 where Excel's whole days give 123.6735 | 2026-12-08, E-XNPV-WHOLE-DAYS: each date is truncated to its day, as in Excel and LibreOffice |
| A decision tree, or a Bayesian network's order, was walked by recursion: a chain of 5,000 nodes ended `forge serve` and `forge mcp` with a stack overflow | 2026-12-07, E-DEEP-TREE-STACK: the walks keep a stack of their own; chance nodes nested more than 1,000 deep are refused (`MOST_CHANCE_LEVELS`) |
| `forge serve`'s own endpoints calculated on the runtime's threads, so a slow request held up `/health`, and a body over 2 MB was answered in plain text | 2026-12-07, F-SERVE-SLOW-ENDPOINTS (`off_response`, `too_large`) |
| A page of another origin could call `forge serve`'s tool routes with a `text/plain` body | 2026-12-06, #638 (`listed_origin`) |
| The VS Code extension job failed on a 429 from raw.githubusercontent.com | 2026-12-06, M-VSCODE-GRAMMAR-VENDORED: the grammars are in the repository |
| `install.sh` could not find the latest release on a limited network and named an old one | 2026-11-28, E-INSTALL-LATEST-FALLBACK |
