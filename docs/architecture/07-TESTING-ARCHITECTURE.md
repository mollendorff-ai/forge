# 07 - Testing architecture

What checks a change to Forge, where each check lives, and which ones run on a pull request. The rules themselves are in [AGENTS.md](../../AGENTS.md); what has been compared with which outside engine, and the results, is in [VALIDATION.md](../../VALIDATION.md). This page is the map between them.

## The layers of checks

```mermaid
flowchart TB
    subgraph code["In the code"]
        unit["Unit tests, inline<br/>#[cfg(test)] mod tests in each file<br/>cargo test"]
        prop["Property tests<br/>generated models, proptest<br/>(properties in src/lib.rs)"]
        lint["Lint and format<br/>clippy pedantic, nursery, cargo<br/>-D warnings; cargo fmt --check"]
        cov["Coverage<br/>cargo llvm-cov, floors that only rise to 100"]
        skip["No skipping<br/>validation/repo/src/no_skipping.rs"]
    end
    subgraph outside["Against other engines"]
        gn["validation/gnumeric<br/>formulas vs Gnumeric and LibreOffice,<br/>through export and import"]
        sw["validation/sweep<br/>generated cases vs both engines (ADR-062)"]
        r["validation/r<br/>functions and analytics vs R"]
        games["validation/games<br/>vs Gambit, axelrod, egttools, R"]
    end
    subgraph claims["Forge's own claims"]
        repo["validation/repo<br/>README commands, doc counts, doc examples,<br/>posts, the guide, install.sh, lanes,<br/>conventions, metadata files,<br/>these architecture pages, the risks"]
    end
    subgraph browser["The browser"]
        wasmcmp["forge-wasm cases<br/>WebAssembly vs native, in Node"]
        studio["studio/tests<br/>the page vs forge, in Chromium"]
    end
    code --> outside
    code --> claims
    code --> browser
```

Every pull request runs `ci.yml`, and so does the merge queue on the commit that will land. Its first job reads the diff: a change of pages, roadmaps and changelog fragments alone (`scripts/hook_changes.sh`) runs the claims, and any other change runs the code and the browser too. The suites against other engines run when the change touches `src/`, `validation/`, the build (`Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/`) or `validation.yml`, and every Monday. [Which workflow runs what](#which-workflow-runs-what) has the jobs.

## Unit tests

- **Inline, always.** Every test is in a `#[cfg(test)] mod tests` in the file it tests; there is no `tests/` folder in any crate and no test module in a file of its own. `no_skipping.rs` counts both, at a budget of zero.
- **In-process.** A test of a command calls `cli::run_from` with buffers (`cli::forge` in tests) or the command's core; a test of an MCP tool calls its handler, or a client over an in-memory transport (`src/mcp/mod.rs`). No test starts the binary, except the coverage script's run of `main` and MCP over real stdio (`scripts/coverage.sh`).
- **Exact numbers.** A result is compared with `assert_exact!` (the same bits) when the value is known exactly, or with a stated tolerance when it is approximate. The expected value comes from Excel, Gnumeric, R or a closed form, never from Forge's own output.
- **Example models are tests.** The tests in `src/cli/commands/examples/mod.rs` (`bagel_example` and others) run each example and assert the numbers its README states, each checked against a calculation written outside Forge.
- **`test-data/`** holds models and workbooks the tests read.

## Property tests

`properties` in `src/lib.rs` generates models (tables of three to eight rows, numbers from 1e-6 to 1e12, empty cells, formula columns and scalars over them) and checks four rules that need no reference engine:

1. `format:` never changes a value (ADR-061).
2. `forge export` then `forge import` gives back the same numbers.
3. Calculating gives the same output every time, and calculating the file it wrote changes nothing.
4. A seeded simulation gives the same numbers every time.

CI fixes the seed (`PROPTEST_RNG_SEED=1`), so a pull request sees the same cases; the weekly workflow draws many more from a new seed it prints. A failure found by proptest becomes an ordinary unit test. Saved failing cases are in `proptest-regressions/lib.txt`, and an older one in `src/lib.proptest-regressions`.

## Gates that cannot be switched off

| Gate | Enforced by | Notes |
| --- | --- | --- |
| 100% coverage: lines, functions, regions | CI job `coverage` (floors in `.github/workflows/ci.yml`, which only rise), `make coverage` (fails below 100); for `validation/repo`, `validation/r` and `validation/gnumeric`, CI job `repo-checks`, at 100 | Measured by `scripts/coverage.sh`: the tests, then the built program for `main` and MCP. Measured with Rust 1.100 or later, as CI's stable is (older toolchains count fewer regions inside macros and read 100% where CI does not): the script refuses an older `rustc`, and `RUSTUP_TOOLCHAIN=1.100.0 make coverage` picks one. No `cfg(coverage)` code, no `coverage(off)` |
| Pedantic clippy on stable and on the oldest supported Rust | CI jobs `lint`, `msrv`, `core-browser`, `forge-wasm` | `pedantic`, `nursery` and `cargo` groups in every crate; no `allow` or `expect` attributes (a budget that only falls) |
| Formatting | CI job `lint`, the pre-commit hook (`.cargo-husky/hooks/pre-commit`, for a change of code) | No `rustfmt::skip` |
| Tests and lint before they reach CI | The pre-commit hook: format, clippy and `validation/repo` for a change of code, the Markdown lint and `validation/repo` alone for pages, roadmaps and changelog fragments. The pre-push hook (`.cargo-husky/hooks/pre-push`): `cargo test --all-features`, when the branch changes more than those pages | `docs/SESSIONS.md` (Committing); the hooks are copied into `.git/hooks/` by cargo-husky once, so a change to them is copied by hand |
| No file over 1,500 lines, tests included | `conventions.rs` (`no_source_file_is_longer_than_1500_lines`) | Split by what the code does |
| No crate in two versions | `clippy.toml` (`allowed-duplicate-crates`), counted in `no_skipping.rs` | Only the maintainer may allow one, for a core library with no fix on our side |

`no_skipping.rs` keeps a budget for each way round these rules (lint attributes, lints allowed in a `Cargo.toml`, lint groups a crate does not enable, coverage-only code, ignored tests, formatting skips, test files outside the code, allowed duplicate crates). A count that rises fails the test; a count that falls fails it too until the budget is lowered in the same change, so the budgets only fall.

**Mutants on the diff.** Coverage says each line ran, not that a wrong line fails a test, so the CI job `mutants` (Mutants on the diff, pull requests only, `scripts/mutants_on_diff.sh`) has cargo-mutants change each line the pull request touches in `src/` (a `<` to `<=`, a `+` to `-`, a function that returns its default) and run the tests; a mutant no test catches fails the job (ADR-090). It runs in two stages: first each mutant against the tests of the folders the change touches (about 30 seconds a mutant; a change to a file at the top of `src/` runs every test), then only the survivors against the whole suite (about 3 minutes a mutant), and a timeout counts as caught. A mutant that no input can tell apart from the code would be listed in `.cargo/mutants.toml` with its reason, and `no_skipping.rs` counts that list and lets it only fall. The list is empty, and its budget is 0 (since 2026-12-12, E-LOOKUP-EQUIVALENT-MUTANTS: the three comparisons of the lookup functions in `match_fn.rs` were rewritten so none has an equivalent mutant): a new one is rewritten away, not added.

## Against other engines

The suites in `validation/` are workspace crates (`gnumeric`, `r`, `repo`) or Python and R scripts (`games`, `sweep`). They run the built binary, as a user would, against engines Forge does not share code with (ADR-037, ADR-057). The engine lane keeps them; the audit lane checks answers from outside them too, against what Forge says it does, and files each wrong answer for the lane that owns the code, with a figure that does not come from Forge (ADR-090). For a change in what Forge answers, a fresh agent writes cases from the item and its documentation before the merge (R-BLIND-TESTS, a step under Pull requests in `docs/SESSIONS.md`); the mutants run on a diff (R-MUTANTS-ON-DIFF) are built, and described under Gates that cannot be switched off.

```mermaid
flowchart LR
    case["a case:<br/>a model and an expected value"] --> fc["forge calculate"]
    case --> fe["forge export"]
    fe --> gn["Gnumeric ssconvert<br/>(LibreOffice for what<br/>Gnumeric cannot read)<br/>recalculates the workbook"]
    fe --> fi["forge import"]
    fi --> fc2["forge calculate<br/>on the imported model"]
    fc --> cmp{"all agree with<br/>the expected value?"}
    gn --> cmp
    fc2 --> cmp
```

| Suite | Compares | With | Runs |
| --- | --- | --- | --- |
| `validation/gnumeric` | Every formula case in its spec files | Gnumeric, LibreOffice | `validation.yml`, called by `ci.yml` when the change touches `src/`, `validation/` or the build, and by itself weekly |
| `validation/sweep` | Generated arguments, drawn from a seed toward the edges | Gnumeric and LibreOffice | `validation.yml`: a few thousand cases per pull request, many more weekly (ADR-062) |
| `validation/r` | Math, date and financial functions; the analytics (simulation, bootstrap, tornado, ...). The specs of scenarios, variance and break-even load no test (E-R-SPECS-THAT-RUN-NOTHING) | R | `validation.yml` |
| `validation/games` | Equilibria, tournaments, dynamics, games of many players | Gambit, axelrod, egttools, R | `validation.yml` |
| `validation/mermaid` | Every ` ```mermaid ` block of every Markdown file renders | mermaid 12.3.0 in Chromium, as GitHub draws it | `diagrams.yml`, on pull requests and pushes to main that change a Markdown file |

An expected value is never changed silently: a pull request that changes or removes one must say so in its title and give each new value's source (`expected-values.yml`, ADR-057).

## What Forge says about itself

`validation/repo` (crate `mollendorff-forge-repo`) checks the repository's documents against the code and the binary, so a claim cannot drift:

| Module | Checks |
| --- | --- |
| `readme_commands.rs` | Every `$ forge ...` block in the README runs and prints what the README shows |
| `help_examples.rs` | Every example in `forge <command> --help` uses a command and flags Forge has; the whole models the help shows (bayesian, bootstrap, decision-tree, real-options) run with their examples |
| `doc_counts.rs` | Function and MCP tool counts, and stale wording (a unit-test count among it) in the README and docs |
| `doc_examples.rs` | Every model in `docs/EXAMPLES.md` runs and gives the numbers shown |
| `posts.rs` | The numbers in `docs/posts/` are what Forge prints |
| `posts_site.rs` | The posts build into a site (`scripts/posts-site.sh`, pandoc) whose links lead to pages that exist, and its sitemap names each page once. `pages.yml` builds that site beside Studio, and `posts.yml` starts `pages.yml` when a post changes on `main` |
| `workflows_doc.rs` | `docs/WORKFLOWS.md` names only commands the binary has, and links only to pages that exist |
| `install_script.rs` | `install.sh` downloads what the release workflow publishes |
| `conventions.rs` | The conventions in `.asimov/project.yaml` that a test can check |
| `guide.rs`, `studio_guide.rs`, `pipeline.rs` | `docs/guide/`: every `$ forge` block runs and prints what the page shows, a YAML block headed by a file name equals that file, every link and anchor resolves, every `<details>` answer is a number the page's commands print (ADR-078); Studio's pictures come from `studio/screenshots.mjs`; the pipeline's workflow runs step by step |
| `docs_index.rs` | `docs/README.md` names each reader's first page and every page of `docs/`, and the README's table links to it |
| `roles.rs` | `CONTRIBUTING.md`, `docs/MAINTAINING.md` and `docs/EMBEDDING.md`: each version, job and target they state is the one in the file that has it; the REST example runs against a real `forge serve` |
| `agent_rules.rs`, `agents_md.rs`, `skill.rs` | The rules the guide gives an agent hold against `forge mcp`; `AGENTS.md` holds the rules and `CLAUDE.md` only imports them; the modelling skill's steps happen |
| `lanes.rs` | Each lane in `.asimov/project.yaml` has its roadmap, and a change's changelog entry is a fragment in `changelog.d/` |
| `function_cases.rs` | Every function Forge lists has a case that checks it against another engine |
| `functions_page.rs` | `docs/FUNCTIONS.md` is exactly what CI writes from `forge functions --json`, so a hand-written line fails before it merges |
| `gh_fields.rs` | A workflow asks `gh pr view --json` only for fields `gh` lists, so an unknown one fails here and not after 140 minutes of a release |
| `own_functions_page.rs` | The rules `docs/FEATURES.md` gives for `VARIANCE`, `VARIANCE_PCT`, `VARIANCE_STATUS`, `BREAKEVEN_UNITS` and `BREAKEVEN_REVENUE` are what `forge calculate` gives: each row of its table is run |
| `metadata.rs` | `CITATION.cff`, `.well-known/security.txt`, `server.json` (the MCP Registry's entry), `.claude-plugin/marketplace.json`, `skills/.claude-plugin/plugin.json` and `plugins/mollendorff-forge-mcp/.claude-plugin/plugin.json` (the Claude Code plugins, ADR-086) agree with `Cargo.toml`, `SECURITY.md` and the binary |
| `metrics.rs` | `scripts/metrics.py`, run on a small repository counted by hand, and `docs/METRICS.md` naming each part of its report |
| `studio_links.rs` | Each Forge Studio link in the docs carries its model byte for byte (ADR-080) |
| `architecture_docs.rs` | These architecture pages: every link resolves, every path they name exists, every ADR is in the index, with the status the ADR states |
| `wasm_tools.rs` | `forge-wasm/README.md` has a row for each tool of the WebAssembly module (`TOOLS` in `forge-wasm/src/lib.rs`) |
| `risks.rs` | The register of known risks ([16](16-RISKS.md)): each roadmap item an open risk names is in a roadmap, and is not done unless the row is marked accepted |
| `roadmap_log.rs` | The logs of finished items (`.asimov/done/<lane>.yaml`, ADR-098) are lists, an item id is in one place across roadmaps and logs, and `scripts/roadmap-archive.py` moves items word for word |
| `no_skipping.rs` | The budgets above |

## WebAssembly and Studio

```mermaid
flowchart LR
    cases["forge-wasm/tests/cases.json"] --> native["cargo run -p forge-wasm<br/>--example expected<br/>(native answers)"]
    uncertain["seven uncertain examples<br/>(UNCERTAIN in expected.rs),<br/>at plan and simulated"] --> native
    cases --> wasm["compare.mjs in Node<br/>(WebAssembly answers)"]
    native --> eq{"equal?"}
    wasm --> eq
    native --> screen["studio/tests/*.mjs<br/>in Chromium: every number on screen<br/>is the native answer"]
```

CI's `forge-wasm` job lints and tests forge-wasm natively, builds the module, checks its size against ADR-070's budget, compares every case's WebAssembly answer with the native one, builds Studio and runs its tests (the page holds no calculation code, every scalar and grid cell is Forge's, edits change one line, offline works, the layout fits a 320 px screen, a link's model is read and none of it reaches the server, ...). [studio/README.md](../../studio/README.md#how-it-is-checked) lists each test.

## Which workflow runs what

A change reaches `main` only through the merge queue ([ADR-092](ADR-092-HOW-WORK-GETS-ONTO-MAIN.md)). `ci.yml` runs three times on it: on the pull request, in the queue on the commit that will land, and on `main` after the merge. The ruleset of `main` requires one check, `CI passed`, and nobody is on its bypass list.

```mermaid
flowchart TB
    pr(["pull request"]) --> ci
    queue(["merge queue: the pull request<br/>merged into the newest main"]) --> ci
    push(["push to main:<br/>the queue merged it"]) --> ci
    subgraph ci["ci.yml"]
        ch["changes: pages alone, or code?<br/>(on main, always code)"]
        ch --> always["for every change:<br/>build, repo-checks, vscode"]
        ch -- "code" --> code["test, lint, msrv, core-browser,<br/>forge-wasm, mcp-smoke, coverage"]
        ch -- "code, not on main" --> mut["mutants on the diff"]
        ch --> val["validation: calls validation.yml"]
        val -- "src, validation or<br/>the build changed" --> suites["gnumeric and sweep, r, games"]
        always --> gate["ci-passed: each job succeeded,<br/>or was skipped for that reason"]
        code --> gate
        mut --> gate
        val --> gate
        suites --> gate
    end
    gate -- "in the queue" --> merged(["merged into main"])
    ci -- "on main, once test, lint,<br/>build and repo-checks passed" --> after["update-docs: checks FUNCTIONS.md,<br/>writes nothing to main<br/>auto-release: tags a new version"]
```

| Job of `ci.yml` | What it does |
| --- | --- |
| `build`, `repo-checks` | The release binary; `validation/repo` against it, and the coverage of the three validation crates |
| `vscode` | The VS Code extension |
| `test` | `cargo test` |
| `lint`, `msrv` | Formatting, and clippy on the crate and the validation crates; build and clippy on the oldest supported Rust |
| `core-browser`, `forge-wasm` | The core for wasm32 without default features; the module, its cases and Studio |
| `mcp-smoke` | A real stdio session |
| `coverage` | `cargo llvm-cov` against the floors |
| `mutants` | Each line the change touches in `src/`, mutated. In the queue it passes without running them when the pull request's run passed and the folders the change touches in `src/` have not moved since (ADR-090) |
| `validation` | The suites of `validation.yml`, reported as `Validation / <job>`; one that fails fails `CI passed` |

The other workflows are not required by the ruleset. The first three also run in the queue:

```mermaid
flowchart LR
    pr(["pull request"]) --> cq["codeql.yml<br/>(also on main and weekly)"]
    pr --> dg["diagrams.yml<br/>(a Markdown file changed;<br/>also on main)"]
    pr --> ev["expected-values.yml<br/>(validation changed;<br/>skipped in the queue)"]
    pr --> inst["install.yml<br/>(Formula, Cargo.toml changed)"]
    pr --> wk["weekly.yml: cargo audit, weekly<br/>and when Cargo.lock changes<br/>(also on main); weekly, tests<br/>on stable and beta and<br/>more property cases"]
    week(["weekly"]) --> wk
    week --> val["validation.yml by itself,<br/>with the week's seed"]
    week --> sc["scorecard.yml<br/>(also on main)"]
    push(["push to main"]) --> posts["posts.yml: when docs/posts/ changes,<br/>starts pages.yml with the latest release"]
    tag(["release tag"]) --> rel["release.yml: test, build every target,<br/>publish, Homebrew, Studio"]
    rel --> inst
    rel --> formula(["the formula's pull request,<br/>through the queue"])
    rel --> pages["pages.yml: Studio on GitHub Pages,<br/>then checks the live page"]
    posts --> pages
    pages --> blog["the blog of docs/posts/, built by<br/>scripts/posts-site.sh, under /blog/"]
```

## Running it locally

```bash
cargo test                                  # unit and property tests of the crate
cargo test -p mollendorff-forge-repo        # the repository checks (builds the binary first)
cargo test -p forge-wasm --release          # forge-wasm, natively
make lint                                   # clippy with -D warnings, as CI
cargo fmt --all -- --check
make coverage                               # needs cargo-llvm-cov; fails below 100
```

The outside-engine suites need Gnumeric, LibreOffice, R or Python packages; each folder's README says how to run it.
