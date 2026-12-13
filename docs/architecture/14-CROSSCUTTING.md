# 14 - Ideas that hold across every part

Seven ideas are not owned by any one part of Forge: each is kept by several, and breaks if one of them forgets it. [00](00-OVERVIEW.md#principles) names them in a line each; this page follows each through the parts that keep it, the ADRs that decided it, and the check that fails when it breaks. Where nothing fails, the page says so: those are the gaps at the end.

Read on 2026-12-06, on `main` at abb21e1.

## Where each idea is kept

A request crosses the same parts whichever way it comes in. Each idea is kept at the parts drawn beside it:

```mermaid
flowchart LR
    way["<b>A way in</b><br/>command line, MCP,<br/>REST, forge-wasm"]
    core["<b>A core</b><br/>*_core: one function<br/>for every way in"]
    parse["<b>Parser</b><br/>YAML, schema,<br/>includes, names"]
    calc["<b>Calculator</b><br/>order, operators,<br/>functions"]
    an["<b>Analyses</b><br/>seeded draws,<br/>in sequence"]
    out["<b>The answer</b><br/>writer, JSON,<br/>receipts, Studio"]
    way --> core --> parse --> calc --> an
    calc --> out
    an --> out

    one(["one engine"]) -.- core
    nostate(["no state"]) -.- core
    refuse(["refuse, not guess"]) -.- parse
    uni(["Unicode names"]) -.- parse
    cmp(["how two numbers compare"]) -.- calc
    det(["determinism"]) -.- calc
    det -.- an
    receipt(["a receipt for every number"]) -.- out
    uni -.- out
```

| Idea | In a line | ADRs | What fails when it breaks |
| --- | --- | --- | --- |
| [One engine behind four ways in](#one-engine-behind-four-ways-in) | Every way in calls the same core, and none calculates on its own | ADR-047, ADR-049, ADR-055, ADR-056, ADR-081 | REST's every-tool test, forge-wasm against native, Studio's screen and no-engine tests |
| [Holding no state](#holding-no-state) | Two calls with the same files give the same answer | ADR-047, ADR-055 | forge-wasm's memory against disk; nothing for a new global (gap) |
| [Determinism](#determinism) | The same model gives the same numbers, in the same order | ADR-016, ADR-017, STABILITY.md | the order and seed tests, the guide's and README's printed output |
| [How two numbers compare](#how-two-numbers-compare) | To 15 significant digits, as Excel, everywhere a number is compared or written | ADR-065, ADR-066 | the precision and operator tests, the Gnumeric and LibreOffice suites |
| [Refusing rather than guessing](#refusing-rather-than-guessing) | What Forge cannot read for sure is an error that says what to write | ADR-059, ADR-060, ADR-067, ADR-071, ADR-072, ADR-076, ADR-080, ADR-085 | each refusal's own test, the same words in the browser, the guide's `Error:` lines |
| [A receipt for every number](#a-receipt-for-every-number) | A number a person reads can be followed to the model that gives it | ADR-055, ADR-077, ADR-080, ADR-085 | `forge validate` on a write-up, Studio's screen and receipts tests, the guide's and Studio links' checks |
| [Unicode names](#unicode-names) | `hypothèses.coût_unitaire` and `假设.单价` are names like any other | ADR-070, ADR-075 | tests of the tokenizer, edit, rename, import and receipts; nothing end to end (gap) |

## One engine behind four ways in

**The idea.** A command on a model is a `*_core` function that returns a value and prints nothing. The command line prints it, the MCP server and REST serialize it, forge-wasm returns it as JSON, and Studio draws it. No way in calculates anything of its own, so a fix in the engine reaches all four at once, and an answer cannot depend on how it was asked.

| Part | How it keeps it | Code |
| --- | --- | --- |
| The cores | One function per command, taking a path; the command line, the MCP tools, REST and forge-wasm call it ([01](01-COMPONENT-ARCHITECTURE.md#one-core-four-doors)) | `src/cli/commands/mod.rs` and the modules beside it |
| MCP and REST | A model sent as text is written to a temporary folder and given to the core as a path (ADR-049); REST answers every tool through the tool's own handler (ADR-081) | `src/mcp/server.rs`, `src/api/tools.rs` |
| forge-wasm | The request's files are held in memory for the call, so the cores run unchanged (ADR-055) | `forge-wasm/src/lib.rs`, `src/parser/memory.rs` |
| Studio | Calls forge-wasm for every number; draws, never derives (ADR-055, ADR-056) | `studio/forge.js`, `studio/worker.js` |

**What fails when it breaks.**

- `every_tool_has_an_endpoint_that_answers_what_the_tool_answers` (`src/api/tools.rs`): REST's answer for every MCP tool is the tool's.
- `forge-wasm/tests/node/compare.mjs` (CI job `forge-wasm`): every case of `forge-wasm/tests/cases.json` gives the same answer in WebAssembly as natively, refused models with the same message; numbers may differ in their last bits, since the browser's maths library is not the system's.
- `studio/tests/screen.mjs`: every scalar Studio shows for each example is the number `forge calculate` gives natively. `studio/tests/no-engine.mjs` fails when a file of the page loads a YAML library or implements what Forge calculates.
- `test_tool_count` and `every_tool_is_called_by_its_name` (`src/mcp/server.rs`), and CI's `mcp-smoke` job over a real stdio session.

**Not held.** forge-wasm's tool list (`TOOLS` in `forge-wasm/src/lib.rs`) is the MCP tools' names without `forge_`, plus `probability_seek` and `report`, by hand: the two lists no longer agree: `forge_elasticity` (the 25th MCP tool) is not in `TOOLS` (26 names, 24 of them MCP tools), and nothing failed, because no test compares them. Filed as E-WASM-TOOLS-HELD, and the missing tool as F-ELASTICITY-IN-THE-BROWSER (features).

## Holding no state

**The idea.** Forge keeps nothing between calls: no cache, no database, no configuration file, no session. What a call needs comes in with it (a path, or the files themselves), and goes when it ends. So two calls with the same files give the same answer, the servers can answer requests in any order, and a crash loses nothing but the request.

| Part | How it keeps it | Code |
| --- | --- | --- |
| The model | `ParsedModel`, owned by the caller for one command ([01](01-COMPONENT-ARCHITECTURE.md#where-state-lives)) | `src/types.rs` |
| The plan | Parsed formulas and the order, reused only across one simulation's iterations and one `--seek`; keyed by a fingerprint of the names and formulas | `src/core/array_calculator/plan.rs` |
| Files in memory | A thread-local, set for one `with_files_in_memory` call and cleared after | `src/parser/memory.rs` |
| `forge mcp` | `ForgeMcpServer` holds its tool router and `--root`, nothing a call writes | `src/mcp/server.rs` |
| `forge serve` | `AppState` holds the version, the token, the loopback rule and `--root` | `src/api/server.rs` |
| Studio | The person's open files are the page's, in `localStorage`; forge-wasm keeps nothing between calls | `studio/app.js` |

Two statics are not state a call can see: the compiled schemas, one per format, built once (`src/parser/schema_reader.rs`), and a scratch buffer of the evaluator (`src/core/array_calculator/evaluator/mod.rs`).

**What fails when it breaks.** `every_case_answers_from_memory_as_from_disk` (`forge-wasm/src/lib.rs`) runs each case with its files in memory and on disk. A server that kept state would also make the REST and MCP tests depend on their order.

**Not held.** No check fails when someone adds a `static`, a `thread_local!` or a cache that outlives a call: the property rests on review. Filed as E-NO-GLOBAL-STATE: a count of them in `validation/repo/src/no_skipping.rs`'s manner, which may only fall.

## Determinism

**The idea.** The same model gives the same numbers, the same errors and the same output order, on every run of the same version ([STABILITY.md](../STABILITY.md), promise 4). A simulation is deterministic when it has a seed.

| Part | How it keeps it | Code |
| --- | --- | --- |
| The model's order | Groups, tables and scalars are `IndexMap`s, in the file's order; a list printed from a hashed map (the scenarios an error names) is sorted first | `src/types.rs` |
| The calculation order | Cells start sorted by kind, then name; the topological sort and Tarjan's algorithm visit them in a fixed order, so the order and the first error reported are the same every run ([04](04-DEPENDENCY-RESOLUTION.md)) | `src/core/array_calculator/order.rs`, `src/core/array_calculator/graph.rs` |
| Simulations | A `seed` seeds `StdRng`; inputs are drawn in name order; iterations run in sequence, not in threads (ADR-016, ADR-017). With no seed the draws come from the system's entropy, and differ run to run | `src/monte_carlo/sampler.rs`, `src/monte_carlo/engine.rs` |
| Bootstrap and the games' tournaments | The same: a seed gives the same resamples and matches | `src/bootstrap/engine.rs` |
| The numbers written | Rounded to 15 significant digits wherever a number leaves the engine, so binary noise never shows ([below](#how-two-numbers-compare)) | `src/core/precision.rs` |

**What fails when it breaks.**

- `test_order_is_the_same_on_every_run` (`src/core/array_calculator/order.rs`): twenty runs of a model with four failing cells report the same error.
- `test_seed_reproducibility` (`src/monte_carlo/engine.rs`, `src/monte_carlo/sampler.rs`), `test_same_seed_gives_same_samples` (`src/monte_carlo/mod.rs`) and `test_reproducibility` (`src/bootstrap/engine.rs`).
- Every page that shows a command's output: `validation/repo/src/guide.rs` runs each `$ forge` block of the guide and `validation/repo/src/readme_commands.rs` the README's, and each line shown must be printed. A simulation in them has a seed; an output that moved fails.
- forge-wasm against native: the same cases give the same answers in another build of the same code.

## How two numbers compare

**The idea.** Forge calculates in full `f64` and compares and writes as Excel does: a number compared by `=`, `<` and the rest, or matched by a criterion, is first rounded to 15 significant digits, and so is every number written to a file, printed or answered. `0.1 + 0.2 = 0.3` is TRUE, as in Excel. An exact lookup compares exactly, as Excel's does. A formula's last `+` or `-` that nearly cancels is 0 (ADR-066).

| Part | How it keeps it | Code |
| --- | --- | --- |
| One place for the rule | `to_15_digits`, `excel_order` and `excel_equal` (the comparisons), `same` (exact, for lookups), `final_sum` (ADR-066) | `src/core/precision.rs` |
| The operators | All six compare by `excel_order`, a date against its day number and `SWITCH` too | `src/core/array_calculator/evaluator/operators.rs` |
| The criteria | `COUNTIF`, `SUMIF`, the `...IFS` functions, `MAXIFS` and `MINIFS` by the same rule | `src/core/array_calculator/evaluator/criterion.rs` |
| The exact lookups | `MATCH` 0, `XMATCH`, `XLOOKUP`, `VLOOKUP` and `HLOOKUP` with FALSE, and `RANK`, compare exactly | `src/core/array_calculator/evaluator/lookup/match_fn.rs` |
| Every number that leaves | The writer, the printed results and the JSON of MCP, REST and forge-wasm (`precision::Rounded`); Studio rounds only for the screen | `src/core/precision.rs`, `studio/format.js` |
| Goal seek | A target is met as `=` would find it | `src/cli/commands/analysis/goal_seek.rs` |

Clippy's pedantic lints hold the code to it: `float_cmp` refuses `==` on two floats, so a comparison goes through `precision`, or `to_bits()` where the bits are meant.

**What fails when it breaks.**

- `excel_order_rounds_each_number_to_fifteen_digits`, `excel_order_shortcut_agrees_with_rounding`, `a_last_sum_under_eight_units_is_zero` and `never_prints_more_than_fifteen_digits` (`src/core/precision.rs`); the `fifteen_digits` tests of `src/core/array_calculator/evaluator/operators.rs`.
- The Gnumeric and LibreOffice suites ([07](07-TESTING-ARCHITECTURE.md)): the cases ADR-062 generates found the rule, and each comparison and near-zero sum is a case. ADR-065's 13 formulas and ADR-066's 69 were checked in Excel by hand, once.

## Refusing rather than guessing

**The idea.** Where a model could mean two things, Forge refuses it and says what to write, rather than pick one. The error names the place and the fix. Every cell that does not depend on a broken one is still calculated, so the errors come in one report ([00](00-OVERVIEW.md#principles), "Fail loudly, and all at once").

| What could be guessed | What Forge does | ADR | Code |
| --- | --- | --- | --- |
| A key misspelt, a value of the wrong kind | The model is checked against its format's schema, in Forge's words, before anything is calculated | ADR-072 | `src/parser/schema_reader.rs` |
| A YAML merge key (`<<`), which YAML 1.1 and 1.2 read differently | Refused wherever it is written | ADR-071 | `src/parser/merge_keys.rs` |
| A name that is no name | An error that names the cell, and the nearest name (`Did you mean`) | | `src/core/array_calculator/evaluator/mod.rs` |
| An uncertain model calculated once | Refused, naming the inputs: run `forge simulate`, or ask for the plan (`--plan`) | ADR-076 | `src/cli/commands/plan.rs` |
| An empty cell outside a column of numbers, a date that is no date | Refused with its place | ADR-059, ADR-060 | `src/parser/arrays.rs` |
| Text where a number is read | `#VALUE!`, with a message that names `&` | ADR-054 | `src/core/array_calculator/evaluator/operators.rs` |
| Scenarios weighed when some have no probability | The ones left out are named; none weighed is an error that shows `forge compare` | ADR-067 | `src/cli/commands/prediction/scenarios.rs` |
| A write-up's link that names nothing | Refused, naming the link and why: an error over MCP, `422` over REST | ADR-085 | `src/receipts/links.rs`, `src/mcp/server/write_ups.rs` |
| An edit of a value two places share through an alias | Refused: Forge would read two changes | ADR-075 | `src/edit/mod.rs` |
| A Studio link that would replace the open files | Studio asks first | ADR-080 | `studio/link.js` |

**What fails when it breaks.** Each refusal has its own test, named for it (`an_empty_cell_is_refused_outside_a_column_of_numbers`, `a_receipt_that_names_nothing_says_why`, and the rest). The browser refuses with the same words: `forge-wasm/tests/cases.json` holds refused models that `forge-wasm/tests/node/compare.mjs` checks message for message. The guide teaches the refusals it shows: a `$ forge` block of `docs/guide/` may fail only when the page shows its `Error:` line (`validation/repo/src/guide.rs`), so a message that changes fails the page that quotes it.

## A receipt for every number

**The idea.** A number a person reads is one Forge gave, and can be followed to the model and the result that gave it. In a write-up, a number is a link to its result, which `forge calculate` fills in and `forge validate` checks (ADR-085). In Studio, every number on screen is an answer from forge-wasm (ADR-055); the answer card shows the number on its card and taps through to it (ADR-077); a Studio link carries the model itself (ADR-080). In this repository's own pages, a number shown is one a command prints.

| Part | How it keeps it | Code |
| --- | --- | --- |
| Write-ups | Links read, resolved against the model (a scenario, `?plan`), the number written in its result's format; `--studio-link` written and kept up to date | `src/receipts/mod.rs`, `src/receipts/links.rs`, `src/receipts/studio.rs` |
| MCP and REST | `forge_calculate` and `forge_validate` take a write-up, as `markdown` or a `.md` path | `src/mcp/server/write_ups.rs` |
| Studio | Draws numbers, derives none; the answer card's number is its card's | `studio/answer.js`, `studio/format.js` |
| The documentation | Each command's output shown is printed by it; a number in a `<details>` code span must be printed by a command on the same page; each Studio link carries its example byte for byte | `validation/repo/src/guide.rs`, `validation/repo/src/studio_links.rs` |

**What fails when it breaks.** `forge validate memo.md` names each stale number, so a write-up checked in CI fails the day an input changes. `a_right_number_is_kept_and_a_wrong_one_is_named` (`src/receipts/mod.rs`); `studio/tests/receipts.mjs` opens a link Forge wrote and finds the write-up's numbers on screen; `studio/tests/screen.mjs` and `studio/tests/no-engine.mjs` as above; `validation/repo` for the documentation. What is checked is only what is linked: a number typed without a link is not a receipt (ADR-085, Consequences).

## Unicode names

**The idea.** A name is any run of letters, digits, `_` and `.`, in any alphabet: `hypothèses.coût_unitaire` and `假设.单价` calculate, export, import, edit and rename like `inputs.price`. Anything that matches a name uses `char::is_alphanumeric`, never an ASCII class, and a library that matches names must match Unicode letters (ADR-070, decision 5: `regex`, not `regex-lite`).

| Part | How it keeps it | Code |
| --- | --- | --- |
| The schema | A group or scalar's name may be in any language | `src/parser/schema_reader.rs` |
| Formulas | The tokenizer and the dependency reader take Unicode letters | `src/core/array_calculator/tokenizer.rs`, `src/core/array_calculator/order.rs` |
| Errors | A formula's place is counted in characters, not bytes | `src/core/array_calculator/errors.rs` |
| Excel | Export resolves Unicode names as the calculator does; a `LET` name Excel cannot hold is renamed; import reads a sheet of drivers in Chinese | `src/excel/workbook_refs/local_names.rs`, `src/excel/importer/cells_read.rs` |
| Edit | Set, rename and add next to a Unicode name (ADR-075) | `src/edit/mod.rs`, `src/edit/rename/mod.rs` |
| Write-ups | A link to `假设.单价` | `src/receipts/links.rs` |

**What fails when it breaks.** Each part's own test: `names_in_any_language_fit` (`src/parser/schema_reader.rs`), the tokenizer's test of `单价`, `names_in_any_alphabet_are_changed_and_added` (`src/edit/mod.rs`), `names_in_any_alphabet_and_in_a_game_are_renamed` (`src/edit/rename/mod.rs`), `a_chinese_drivers_sheet_is_a_sheet_of_scalars` (`src/excel/importer/cells_read.rs`), `a_name_is_read_as_an_editor_escapes_it` (`src/receipts/links.rs`).

**Not held.** No test calculates a model with Unicode names from the file, nor exports one and imports it back: ADR-070 says it was checked on 2026-11-21, by hand. It still works (tried on 2026-12-06: `假设.总价 = 30`, the same after `forge export` and `forge import`), but the tokenizer's test would not catch a part between it and the answer that took only ASCII. Filed as E-UNICODE-NAMES-TESTED: one model with names in two alphabets through calculate, export and import, natively and in forge-wasm's cases.

## Gaps found

Three ideas rest in part on review alone; each is filed for the engine lane, which owns `validation/` and the tests:

| Idea | What is not checked | Filed |
| --- | --- | --- |
| One engine | That forge-wasm's `TOOLS` are the MCP tools without `forge_`, plus `probability_seek` and `report` | E-WASM-TOOLS-HELD |
| No state | That no `static`, `thread_local!` or cache that outlives a call is added | E-NO-GLOBAL-STATE |
| Unicode names | A model with Unicode names calculated, exported and imported, end to end | E-UNICODE-NAMES-TESTED |
