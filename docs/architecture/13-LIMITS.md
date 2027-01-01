# 13 - Limits

How big a model can be, how long a call takes, and what stops one that asks for too much: each limit, the code that holds it, what a user meets past it, and the times measured on the examples and on models made to be large. [12](12-SECURITY.md) has the same limits seen as defences against a hostile model; this page is their size and their cost.

Measured on 2026-12-06 with a release build of `main` at 011be25 (`cargo build --release`, `forge 10.0.0-rc.42`), on a cloud container with four cores of an Intel Xeon at 2.10 GHz. The debug build is many times slower: do not time it.

## Where each limit sits

A request goes through the same stages whichever way it comes in; each stage has its own limits, and the analyses theirs.

```mermaid
flowchart LR
    way["<b>A way in</b><br/>serve: 2 MB body<br/>mcp: 16 MiB message<br/>Studio: 2,000,000-byte link"]
    yaml["<b>YAML</b><br/>128 levels deep<br/>aliases: 100 × the events"]
    inc["<b>Includes</b><br/>1,000 files read"]
    formula["<b>A formula</b><br/>128 levels deep"]
    calc["<b>Calculate</b><br/>arrays: 1,048,576 values<br/>REPT: 32,767 characters<br/>periods: 1,048,575 rows"]
    analyses["<b>Analyses</b><br/>simulate: 1,000,000 draws<br/>binomial tree: 65,535 steps<br/>a game: 10,000 cells"]
    excel["<b>Export</b><br/>1,048,576 rows,<br/>16,384 columns a sheet"]
    way --> yaml --> inc --> formula --> calc
    calc --> analyses
    calc --> excel
```

None of the stages has a limit on time. A model with no limit broken can still take minutes or hours (an import, a Bayesian network, a binomial tree near its ceiling), and neither server stops a request that runs long.

## Limits on a model

| Limit | Where the code holds it | What a user meets past it |
| --- | --- | --- |
| YAML nested at most 128 levels | yaml_serde 0.10.7's recursion limit | `YAML parsing error: recursion limit exceeded at line 2 column 512` |
| YAML aliases expand to at most 100 times the document's events; a merge key is refused (ADR-071) | yaml_serde's repetition limit | `repetition limit exceeded` |
| At most 1,000 included files read, counting a file each time an include reaches it; a file on its own chain of includes is a cycle | `MAX_INCLUDE_READS` in `src/parser/includes.rs` | the model is refused, naming the limit |
| A formula nested at most 128 levels: parentheses, function arguments and chained operators each count one | `MAX_DEPTH` in `src/core/array_calculator/parser.rs` | `The formula is nested more than 128 levels deep (...). Split it into several named ...`; a sum of 200 inputs is written in parts |
| A `LAMBDA` at most 512 calls inside one another; Excel's limit is 1,024 divided by its parameters and one, so never more. Fewer in a browser, whose module has one stack of 1 MiB that cannot grow: 150 calls of a short body answer, 200 are refused (measured in Node, 2026-12-31) | `MAX_CALLS` in `src/core/array_calculator/evaluator/recursion.rs`; elsewhere the `stacker` crate grows the stack so that each call has 4 MiB before it | `#NUM!: a LAMBDA calls itself too many times: Forge holds 512 calls inside one another, fewer in a browser` |
| A period column of 1 to 1,048,575 rows, a sheet's rows under its header | `MAX_PERIODS` in `src/parser/periods.rs` | `count must be a whole number from 1 to 1048575` |
| `SEQUENCE` and `RANDARRAY` give at most 1,048,576 values | `MOST_VALUES` in `src/core/array_calculator/evaluator/array/generators.rs` | `#VALUE!: SEQUENCE: 1048577 rows by 1 columns must be from 1 to 1,048,576 values` |
| `REPT` gives at most 32,767 characters, Excel's limit for a cell | `src/core/array_calculator/evaluator/text/concat.rs` | an error naming the limit |
| No limit on the number of scalars, tables, rows written out, or formulas | | memory: a table of 1,048,575 rows and five columns took 490 MB to calculate |
| An exported sheet holds at most 1,048,576 rows and 16,384 columns, Excel's | `MAX_ROWS`, `MAX_COLUMNS` in `src/excel/exporter/limits.rs` | the export is refused, naming the sheet |
| No limit on a workbook's size on import | | the time: see [Measured times](#measured-times) |

The calculation order is found with stacks of its own, not recursion (`src/core/array_calculator/graph.rs`), so a chain of 100,000 formulas calculates; it took 1.7 s.

## Limits on the analyses

| Analysis | Limit | Where the code holds it | What it costs |
| --- | --- | --- | --- |
| `forge simulate` | 1 to 1,000,000 draws; `iterations must be <= 1,000,000` past it | `MonteCarloConfig::validate` in `src/monte_carlo/config.rs` | the draws times the model, shared among the machine's threads (ADR-097); measured on one thread, before that: 1,000,000 draws of `examples/monte-carlo.yaml` took 18.9 s and 73 MB, of `examples/bagel/bagel_simulate.yaml` 109 s |
| `forge bootstrap` | at least one draw, no ceiling | `BootstrapConfig::validate` in `src/bootstrap/config.rs` | it resamples the data, not the model: 100,000,000 draws of `examples/bootstrap.yaml` took 10.5 s |
| `forge real-options` | a binomial tree of 1 to 65,535 steps (a `u16`) | `src/real_options/config.rs` | the square of the steps: on `examples/real-options.yaml`, 1,000 steps 0.14 s, 4,000 2.0 s, 16,000 40 s; 65,535 had not ended after 2 minutes. `monte_carlo_iterations` is refused, saying why: the Monte Carlo method is a tree of 200 steps (`src/real_options/engine.rs`) that no number of iterations changes |
| `forge tornado` | `steps` other than 2 is refused, saying why: each input is calculated at its low and its high (`forge sensitivity --range` gives points between) | `src/tornado/config.rs` | two calculations an input |
| `forge decision-tree` | no limit on nodes; `--vary` sweeps 1,000 steps (`STEPS` in `src/decision_trees/vary.rs`) | | the walks (rollback, optimal path, outcomes, the cycle check) are loops with a stack of their own, not recursion (`src/decision_trees/engine.rs`, `src/decision_trees/config.rs`): a chain of 100,000 nodes is walked on a thread of 2 MiB. The optimal path indents each chance node's branches under it, so its text grows with the square of a chain of chance nodes (1.0 MB at 500 nested, 4.1 MB at 1,000, 16.1 MB at 2,000), and chance nodes nested more than 1,000 deep (`MOST_CHANCE_LEVELS`) are refused with `Chance nodes are nested more than 1000 deep on the optimal path` |
| `forge bayesian` | no limit on nodes | | each node's query runs variable elimination over the whole network again (`src/bayesian/inference.rs`): a chain of 300 nodes took 0.3 s, of 1,000 7.2 s, of 2,000 43 s, nearly the cube of the nodes |
| `forge game` | a game of at most 10,000 cells; mixed equilibria are sought only in a game of two players with at most 10 strategies each, else `mixed_searched` is false; dynamics of 1 to 100,000 generations; a tournament of 1 to 100,000 rounds, a continuation of at most 0.9999 | `MOST_CELLS` in `src/games/model.rs`, `MOST_STRATEGIES_FOR_MIXED` in `src/games/mixed.rs`, `MOST_GENERATIONS` in `src/games/dynamics.rs`, `MOST_ROUNDS` and `MOST_CONTINUATION` in `src/games/tournament.rs` | small: every example with a game calculates in under 8 ms |

## Limits of the ways in

| Way in | Size | Time | Where the work runs |
| --- | --- | --- | --- |
| The command line | none of its own | none | the main thread, with the system's stack (usually 8 MiB on Linux) |
| `forge mcp` | a message (one line on stdio) over 16 MiB is dropped and the connection stays open, so that request gets no answer (rmcp 3.12's `DEFAULT_MAX_LINE_LENGTH`) | none: a tool runs to its end once begun | the runtime's worker threads, as many as the cores, each with a 2 MiB stack (`src/mcp/mod.rs`) |
| `forge serve` | a body over 2 MB is refused with `413` and the JSON envelope, `success: false` and its `error` (axum's default limit, on every route; `too_large` in `src/api/server.rs` answers it) | none: a request whose client has gone still runs to its end | blocking threads: the tool routes (`off_thread` in `src/api/tools.rs`) and validate, calculate, audit, export and import (`off_response`, the same file), so a slow calculation holds none of the runtime's worker threads and `/health` answers while it runs (a test on a runtime of one thread, with a model of 250,000 rows) |
| Forge Studio | a link carries at most 2,000,000 bytes of model text, stopped while it is unpacked (`MOST` in `studio/link.js`); a write-up's Studio link the same (`MOST` in `src/receipts/studio.rs`), and the links in this repository (`validation/repo/src/studio_links.rs`) | none: a long simulation runs in the worker, so the page does not freeze, and the next call waits for it | one worker, one call at a time (`studio/worker.js`) |

### What ends a request

A bug that panics ends the one request that met it, and the server goes on: `forge serve` answers `500`, `forge mcp` a JSON-RPC `internal_error` (ADR-089, `panic = "unwind"` in the release profile of `Cargo.toml`). A command exits. In the browser the module is built with `panic = "abort"`, so a panic stops the call and the worker answers `Forge stopped:` with its message (`studio/worker.js`).

Two failures are not panics and end the whole process, whichever way in: running out of memory, and a stack that overflows. No input is known to reach the second: a formula is refused past 128 levels, a `LAMBDA` past 512 calls of itself (until 2026-12-31 some 400 overflowed it in a debug build), YAML past its recursion limit, and a decision tree's and a Bayesian network's walks keep a stack of their own, so a chain of 100,000 nodes is walked on a thread of 2 MiB (a test each).

## Limits on what Forge ships

| Limit | Where it is checked | On `main` at 011be25 |
| --- | --- | --- |
| Studio's WebAssembly module at most 3,000,000 bytes gzipped, usable within 3 seconds on 10 Mbps (ADR-070) | the forge-wasm job of `.github/workflows/ci.yml` | 2,319,604 bytes gzipped (7,106,390 unpacked) |
| `tools/list` of `forge mcp` under 28,000 bytes, so a client that loads every tool into its context pays little; a new field or a longer description is paid for by shorter text elsewhere | `the_tool_list_stays_short` in `src/mcp/server.rs` | 25 tools; the line `forge mcp` wrote was 28,024 bytes, the tools alone under 28,000 |
| The skill's body under 500 lines and 20,000 characters, the Agent Skills specification's advice | `MOST_LINES`, `MOST_CHARACTERS` in `validation/repo/src/skill.rs` | 201 lines and 13,797 characters, front matter included |

## Measured times

Each time is the median of five runs of the release binary, the process's start included. From the repository's root, after `cargo build --release`:

```python
# python3 limits_times.py target/release/forge
import shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

forge = Path(sys.argv[1]).resolve()
work = Path(tempfile.mkdtemp())
shutil.copytree("examples", work / "examples")

def median(args):
    runs = []
    for _ in range(5):
        start = time.perf_counter()
        done = subprocess.run([forge, *args], cwd=work, capture_output=True)
        runs.append(time.perf_counter() - start)
    return statistics.median(runs) * 1000, done.returncode

listed = subprocess.run(["git", "ls-files", "examples/*.yaml"], capture_output=True, text=True)
for model in listed.stdout.split():
    ms, code = median(["calculate", "--dry-run", model])
    if code:  # a model with MC. inputs is calculated at its plan
        ms, code = median(["calculate", "--dry-run", "--plan", model])
    print(f"calculate {model} {ms:.1f} ms, exit {code}")
    if "\nmonte_carlo:" in (work / model).read_text():
        ms, code = median(["simulate", model])
        print(f"simulate {model} {ms:.1f} ms, exit {code}")
```

**`forge calculate`**: each of the 73 models of `examples/` (included files counted as models of their own) took 2.9 to 7.9 ms, 4.1 ms the median; most of it is starting the process. The slowest were `examples/bagel/street_fund.yaml` (7.9 ms) and `examples/acquisition/deal_game.yaml` (7.1 ms), both with games. The 17 models with `MC.` inputs were calculated at their plan (`--plan`).

**`forge simulate`**, with each model's own number of draws:

| Model | Draws | Time |
| --- | ---: | ---: |
| `examples/microgrid/microgrid.yaml` | 10,000 | 3,054 ms |
| `examples/acquisition/deal_risk.yaml` | 10,000 | 2,182 ms |
| `examples/realestate/realestate.yaml` | 10,000 | 1,524 ms |
| `examples/realestate/realestate_flex.yaml` | 10,000 | 1,460 ms |
| `examples/bagel/bagel_simulate.yaml` | 5,000 | 527 ms |
| `examples/questions/mortgage_or_tfsa_decision.yaml` | 10,000 | 380 ms |
| `examples/vineyard/vineyard_independent.yaml` | 10,000 | 377 ms |
| `examples/vineyard/vineyard_risk.yaml` | 10,000 | 364 ms |
| `examples/guide/05-bagel-uncertain.yaml` | 5,000 | 308 ms |
| `examples/questions/food_truck_decision.yaml` | 5,000 | 254 ms |
| `examples/questions/price_cut.yaml` | 5,000 | 213 ms |
| `examples/monte-carlo.yaml` | 10,000 | 208 ms |
| `examples/questions/mortgage_or_tfsa.yaml` | 10,000 | 147 ms |
| `examples/questions/job_offer.yaml` | 10,000 | 130 ms |
| `examples/bagel/bagel_mini_simulate.yaml` | 10,000 | 88 ms |
| `examples/questions/food_truck.yaml` | 5,000 | 65 ms |

A draw costs a calculation of the model, from 12 µs (`examples/questions/food_truck.yaml`) to 300 µs (`examples/microgrid/microgrid.yaml`, two tables of 20 years).

**Large models**, made for this page, each timed once or three times:

| Model | Command | Time |
| --- | --- | ---: |
| `examples/periods/dcf.yaml` with `count: N, unit: day` (its growth and discount near zero, so no row overflows): 5 columns of N rows, the first reading the row above | `forge calculate --dry-run` | 1,000 rows 9 ms; 10,000 40 ms; 100,000 410 ms; 1,048,575 4.3 s and 490 MB |
| A chain of N scalars, each the one before plus 1 | `forge calculate --dry-run` | 10,000 150 ms; 100,000 1.7 s |
| The same table | `forge export` | 100,000 rows 5.1 s (a workbook of 8.8 MB); 1,048,575 rows 50 s (93 MB) |
| Those workbooks | `forge import` | 10,000 rows (0.9 MB) 0.6 s; 30,000 (2.6 MB) 3.7 s; 100,000 (8.8 MB) 30 s; 1,048,575 (93 MB) had not ended after 9.5 minutes of CPU and 1 GB. The time grows as the square of the rows: filed as E-IMPORT-QUADRATIC |

Calculating, simulating and exporting grow in step with the model; importing, the Bayesian network and the binomial tree grow faster, as their rows above say.

## Gaps found

Found while writing this page (2026-12-06), each filed for the lane that owns it:

| Gap | Filed |
| --- | --- |
| A Bayesian network's inference takes nearly the cube of its nodes: 43 s for a chain of 2,000 | E-BAYESIAN-COST in the engine backlog |
| `forge import` takes the square of a workbook's rows: 30 s for 100,000 | E-IMPORT-QUADRATIC in the engine backlog |
