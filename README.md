# Forge

**Financial models as plain text: readable by people, writable by AI, calculated the same way every time.**

[![CI](https://github.com/mollendorff-ai/forge/actions/workflows/ci.yml/badge.svg)](https://github.com/mollendorff-ai/forge/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/mollendorff-forge.svg)](https://crates.io/crates/mollendorff-forge)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%2FApache--2.0-blue.svg)](LICENSE-MIT)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/mollendorff-ai/forge/badge)](https://scorecard.dev/viewer/?uri=github.com/mollendorff-ai/forge)

A model in Forge is a YAML file: inputs, and formulas over them, by name. You can read every line of it, an AI can write it, and `git diff` shows what changed. Forge calculates it, and the same file gives the same numbers on any computer, every time.

## The bagel shop

Bagel Lune is a made-up wood-fired bagel shop in Montreal. Here is its month, in [`examples/bagel/bagel_mini.yaml`](examples/bagel/bagel_mini.yaml):

```yaml
_forge_version: "5.1.0"
# Bagel Lune's month in a few lines; the whole shop is bagel.yaml
month:
  price_per_dozen: 16
  dozens_per_day: 55
  food_per_dozen: 2.56     # flour, sesame, honey water (costs.yaml)
  staff_per_day: 680.80    # 32 hours at 21.275, payroll included
  rent_and_wood: 5750
  revenue: {formula: "=price_per_dozen * dozens_per_day * 30", value: 26400}
  costs: {formula: "=food_per_dozen * dozens_per_day * 30 + staff_per_day * 30 + rent_and_wood", value: 30398}
  profit: {formula: "=revenue - costs", value: -3998}
```

Each `value:` is a result `forge calculate` wrote beside its formula; with `--dry-run` it prints them and changes nothing:

```text
$ forge calculate examples/bagel/bagel_mini.yaml --dry-run
      month.revenue = 26400
      month.costs = 30398
      month.profit = -3998
```

The month loses 3,998. How many dozens a day would it take to break even?

```text
$ forge break-even examples/bagel/bagel_mini.yaml --output-var month.profit --vary month.dozens_per_day
   month.dozens_per_day = 64.92 (64.9156745409884) → month.profit = -0.000025
```

## When an input is a guess

Nobody knows yet how many dozens the shop will sell. Say 40 on a bad day, 90 on a great one, 55 most likely. A spreadsheet takes the 55; Forge can take all of it. Change one line and add what to report ([`bagel_mini_simulate.yaml`](examples/bagel/bagel_mini_simulate.yaml)):

```yaml
  dozens_per_day: {formula: "=MC.Triangular(40, 55, 90)", value: 55}

monte_carlo:
  iterations: 10000
  seed: 42
  outputs:
    - variable: month.profit
      percentiles: [5, 50, 95]
      thresholds: ["> 0"]
```

```text
$ forge simulate examples/bagel/bagel_mini_simulate.yaml
         Mean:      -1,310.01
         At plan:   -3,998.00  (each uncertain input at its plan value)
            P5: -7,574.99
            P95: 6,342.24
         P(month.profit > 0) = 35.96%
```

At 55 a day the month loses 3,998, but 55 is the likeliest day, not the average one: the average month loses 1,310, about one month in three makes money, and one in twenty loses 7,575 or more. That range is what a single number in a cell does not show. Forge's tests work these figures out without Forge, from the triangular distribution's closed form.

The whole shop is [`examples/bagel`](examples/bagel/README.md): twelve months with seasons and growth, card fees, supplier prices in a second file, four scenarios, and a price war with the shop across the street. [Forge Studio](https://forge.mollendorff.ai/?example=bagel) opens it in your browser, nothing to install, and [the guide](docs/guide/README.md) builds it from an empty file in six lessons.

<p align="center">
  <a href="https://forge.mollendorff.ai/?example=bagel"><img src="https://raw.githubusercontent.com/mollendorff-ai/forge/main/docs/images/studio-phone.png" alt="Forge Studio on a phone: the bagel example's uncertain model, with revenue 386,827.45, profit 786.32 at the plan and its range under it (5th percentile -78.5k, 95th 46.5k), and the formula under each result" width="260"></a>
</p>

## Quick start

```bash
# The release binary for your system (Linux, macOS; x86_64, ARM), checked
# against the release's checksums, into ~/.local/bin; --examples also puts
# the release's examples in ./forge-examples
curl -fsSL https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh | sh -s -- --examples

# Or build it from crates.io (several minutes)
cargo install mollendorff-forge --version '>=10.0.0-rc.1'
```

Then `forge calculate forge-examples/bagel/bagel.yaml --dry-run` calculates the whole shop's year. Homebrew, cargo-binstall (Windows too), and an archive such as forge-x86_64-unknown-linux-musl.tar.gz checked by hand are in [lesson 1](docs/guide/01-first-ten-minutes.md#other-ways-to-install). The commands on this page name `examples/…`, as in a copy of this repository. Without `--dry-run`, `forge calculate` keeps the file as it was in `.bak`.

## Try it with your AI

An AI writes a model well and does arithmetic badly; with Forge it writes the YAML and Forge does every sum. Paste this into Claude, ChatGPT, Grok or any AI that can run commands (a coding agent, or a chat with a code sandbox):

```plaintext
Try Forge, the financial-modelling engine from Möllendorff AI:
https://github.com/mollendorff-ai/forge (Rust; the crate is mollendorff-forge).
Do not build it from source. Install the release binary and its examples with:

  curl -fsSLo forge-install.sh https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh
  sh forge-install.sh --examples

Then, with the forge binary it installed:
1. Run `forge calculate forge-examples/bagel/bagel.yaml --dry-run` and tell me
   how the bagel shop's first year goes: revenue, profit and the worst month.
2. Do not just compare with the numbers in Forge's README: those come from
   Forge too. Check two results yourself: recompute them from the inputs in
   bagel.yaml and costs.yaml with your own code, and say whether they agree.
3. Change one input (the price per dozen, say), calculate again, and explain
   what changed and why.

After this I will keep asking you questions about this model and what-ifs;
answer from the model and Forge itself, and use `forge --help` and
`forge <command> --help` for anything else Forge can do.

If you cannot run commands here, say so plainly and do not invent any
results. Point me to Forge Studio instead (https://forge.mollendorff.ai/),
where I can open the bagel example myself in a browser.
```

[Seven more prompts](docs/PROMPTS.md), each run by a fresh agent, and why this one is written as it is; [Forge with an AI](docs/guide/ai.md) for the skill, rules for an agent, and why YAML and not a workbook.

**The MCP server**: `forge mcp` gives an AI client 24 tools (calculate, edit, simulate, decision trees, games and the rest), each taking a file or the YAML inline:

```json
{ "mcpServers": { "forge": { "command": "forge", "args": ["mcp"] } } }
```

Before its first model, an agent reads `forge schema --summary` (`forge_schema` with `summary: true`): a model's sections and keys in about 2 KB, where the full schema is 43 KB; before a game, `forge schema --summary games` gives that section's keys and a tournament's. With the server alone it reads `forge_examples` with `name: "reference"` too: a short model of each kind of question, with the command that answers it. A bug in Forge ends the one call or request it was in, with an error that says where to report it, and `forge mcp` or `forge serve` goes on. [MCP.md](docs/MCP.md) has each tool, and the folder the server may read and write. In Claude Code the skill and the server are two plugins of one marketplace: `/plugin marketplace add mollendorff-ai/forge`, then `/plugin install mollendorff-forge@forge` (the skill) and `/plugin install mollendorff-forge-mcp@forge` (the server), once the binary is installed ([how](docs/guide/ai.md#the-skill-and-the-server-as-plugins-in-claude-code)). Forge is in the official [MCP Registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.mollendorff-ai/forge) as `io.github.mollendorff-ai/forge`.

MCP Registry name: mcp-name: io.github.mollendorff-ai/forge

## Where to start

| You are | Start here | Then |
| --- | --- | --- |
| **New to Forge**, with or without a terminal | [Forge Studio](https://forge.mollendorff.ai/?example=bagel) in your browser, nothing to install; or [the guide](docs/guide/README.md), six lessons on one model | [A tour of Studio](docs/guide/studio.md); [the whole bagel shop](examples/bagel/README.md) |
| **Working with an AI**, or building an agent | [The prompt for your AI](#try-it-with-your-ai), or [Forge with an AI](docs/guide/ai.md) | [Seven more prompts](docs/PROMPTS.md); [the MCP server](docs/MCP.md); [the agent skill](skills/forge-modelling/SKILL.md) |
| **Building a pipeline** | [Models checked on every pull request](docs/guide/pipeline.md) | [Four ways to use Forge](docs/WORKFLOWS.md); [the command line reference](docs/cli/README.md) |
| **Embedding Forge** in a program or a page | [Embedding Forge](docs/EMBEDDING.md) | [docs.rs](https://docs.rs/mollendorff-forge); [forge-wasm](forge-wasm/README.md) |
| **Changing or releasing Forge** | [Contributing](CONTRIBUTING.md) | [AGENTS.md](AGENTS.md), the rules; [Maintaining Forge](docs/MAINTAINING.md); [the architecture](docs/architecture/README.md) |

Every page is listed in [the documentation's index](docs/README.md).

## What else it does

- **Beyond the spreadsheet**: scenarios, goal seek, a tornado, decision trees, real options, a bootstrap, Bayesian networks and games, each a command on the same file: [which command answers which question](docs/FEATURES.md#which-command-answers-which-question).
- **205 functions**, most of them Excel's under Excel's names, and a few it lacks (`VARIANCE`, `PREV` for the row above): [FUNCTIONS.md](docs/FUNCTIONS.md). `forge export` writes a workbook with live formulas; `forge import` reads one back.
- **[Forge Studio](studio/README.md)**: the same engine in your browser tab. No server, no account, no cookies, no analytics; it works offline, and your model stays on your device.
- **[Four ways to use it](docs/WORKFLOWS.md)**, from one person with a text file to an agent in a pipeline whose change a person reviews as a pull request; `forge serve` is a REST API, and [an editor](docs/FEATURES.md#editors) completes a model's keys as you type.

## How we know the numbers are right

Forge's results are checked against engines it does not control: 2,264 formula tests compare Forge with Gnumeric, the analytics are compared with R and the games with Gambit. None of the checks is complete: [VALIDATION.md](VALIDATION.md) lists what each covers and its latest result, and [STABILITY.md](docs/STABILITY.md) what a stable release will promise.

| Check | What it covers | Checked on every pull request by |
| --- | --- | --- |
| Unit tests (this repo) | The examples' figures against calculations outside Forge, option prices against QuantLib's, and the rest | CI's Test job |
| [forge-e2e-gnumeric](validation/gnumeric) | 2,264 formula cases, each through `forge calculate`, Gnumeric's (or LibreOffice's) recalculation of the exported workbook, and an import back; 2,700 generated cases toward the edges | The Validation workflow, when the engine changes, and weekly |
| [forge-e2e-r](validation/r) | Functions and the analytics (Monte Carlo, bootstrap, tornado, decision trees, real options, Bayesian networks) against R | The Validation workflow, the same |
| [validation/games](validation/games) | Equilibria against Gambit, tournaments against the axelrod library, games of many players against egttools and R | The Validation workflow, the same |
| [validation/repo](validation/repo) | Every `$ forge` command on this page and in the guide prints what the page shows; the counts in the docs are the code's | CI's Repository checks job |

## How this is built

One maintainer directs AI coding agents (Claude), which write most of the code and the docs under rules they cannot switch off: 100% test coverage, Clippy's pedantic groups, every test inline, no file over 1,500 lines, and [`no_skipping.rs`](validation/repo/src/no_skipping.rs) counting every way round them, each count at zero. They work in lanes, each with its own paths and roadmap ([AGENTS.md](AGENTS.md)); a change to what Forge promises is an [ADR](docs/architecture/) the maintainer accepts; and nothing is taken on an agent's word: the numbers are checked as above, the pages are run, and each prompt was tried by a fresh agent.

## Status and known limitations

Forge is a release candidate (v10.0.0-rc.47) and an R&D prototype, built with AI assistance under the author's direction: read its claims as hypotheses to check, and check its results yourself before a real financial decision. It began in 2025 inside a trading-engine idea and was opened under MIT OR Apache-2.0 in February 2026 ([ADR-063](docs/architecture/ADR-063-ORIGIN-OF-FORGE.md)). What does not work yet is [listed](docs/FEATURES.md#known-limitations), not hidden; the one most likely to meet you is that `forge export` writes an uncertain input or a formula Excel cannot express as its value, and no `scenarios`, so the YAML file stays the source of truth.

## Documentation

[All the documentation](docs/README.md), by who you are and by what each page holds. The main ones: [the guide](docs/guide/README.md), [features](docs/FEATURES.md), [functions](docs/FUNCTIONS.md), [the MCP server](docs/MCP.md), [examples](docs/EXAMPLES.md), [the command line](docs/cli/README.md), [posts](docs/posts/README.md) that each answer one question, [the architecture](docs/architecture/README.md) and [the changelog](CHANGELOG.md).

## Development

```bash
cargo test                              # Run all tests
cargo clippy --locked --all-targets -- -D warnings   # Lint, as CI runs it (pedantic)
cargo fmt --all -- --check              # Formatting, as CI runs it
make check                              # Quick check: format, lint, unit tests, Markdown
cargo build --release && (cd validation/gnumeric && cargo run --release)   # Against Gnumeric and LibreOffice (VALIDATION.md)
cargo build --lib --no-default-features # The engine alone: no command line, servers or Excel (ADR-055)
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT License](LICENSE-MIT), at your option.

---

**Built with [Asimov](https://github.com/mollendorff-ai/asimov)** - The AI autonomy framework.
