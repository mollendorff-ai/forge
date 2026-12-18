# 03 - Formula evaluation

How `ArrayCalculator` turns a `ParsedModel` into numbers: the steps of one calculation, how a formula is parsed and evaluated, how functions are found, how errors are collected, and how precision is kept. The order the cells are calculated in is [04 - Dependency resolution](04-DEPENDENCY-RESOLUTION.md).

All paths below are under `src/core/array_calculator/`.

## One calculation

```mermaid
sequenceDiagram
    autonumber
    participant Caller as a core<br/>(calculate_core, a simulation step, ...)
    participant AC as ArrayCalculator<br/>(mod.rs)
    participant Plan as CalcPlan<br/>(plan.rs)
    participant Inc as includes.rs
    participant Ord as recursive.rs (calculation_order)<br/>with order.rs, graph.rs
    participant Ev as evaluator/

    Caller->>AC: new(model) or with_plan(model, plan)
    Caller->>AC: calculate_all() / calculate_scalar(name) / calculate_outputs(...)
    AC->>Plan: fingerprint of every name and formula
    AC->>Inc: calculate each included file first
    Inc-->>AC: @namespace values and tables
    AC->>AC: clear every formula scalar's stored value
    AC->>AC: check tables with row formulas have even columns
    AC->>Plan: the order for this fingerprint?
    alt not planned yet
        AC->>Ord: cells, what each reads, topological order
        Ord-->>AC: order, or the cycle's members
        AC->>Plan: keep the order
    end
    loop each cell in order
        alt it reads a failed cell
            AC->>AC: skip it, mark it failed
        else
            AC->>Plan: the formula's syntax tree (parsed once)
            AC->>Ev: evaluate in the cell's context
            Ev-->>AC: a value, or an error<br/>(the calculator adds the cell's name)
        end
    end
    opt no cell failed
        AC->>AC: check each formula's format:<br/>against its value (formats.rs)
    end
    AC-->>Caller: the model with its results, or one report of every failure
```

The three entry points differ only in which failures fail the answer:

| Method | Fails when | Used by |
| --- | --- | --- |
| `calculate_all` | Any cell fails | `calculate`, `validate`, export, most commands |
| `calculate_scalar(name)` | `name` failed or reads a failed cell | goal seek, break-even, sensitivity, tornado, the sweeps of `forge insights`: a search can pass through inputs where an output it does not ask for has no answer |
| `calculate_outputs(scalars, columns)` | One of the outputs failed or reads a failed cell | each iteration of `forge simulate --seek`, and each option's calculation at each draw when a model has a `decision:` (`simulate/decision.rs`, through `evaluate_iteration`); a simulation's own iterations use `calculate_all` |

Every method still calculates every cell: the difference is only in what is reported. When no cell failed, each also checks every formula's `format:` against its value (an input's is checked when the model is read, `parser/variables.rs`), and a mismatch fails the answer.

## From text to a syntax tree

```mermaid
flowchart LR
    text["=SUM(revenue) * (1 + growth)"] --> tok["tokenizer.rs<br/>tokenize"]
    tok --> tokens["Identifier SUM, OpenParen, Identifier revenue,<br/>CloseParen, Operator *, OpenParen, Number 1, ..."]
    tokens --> par["parser.rs<br/>recursive descent,<br/>operator precedence"]
    par --> ast["Expr::BinaryOp *<br/>├ FunctionCall SUM [Reference revenue]<br/>└ BinaryOp + [Number 1, Reference growth]"]
    ast --> cache[("CalcPlan<br/>keyed by the formula's text")]
```

`Expr` (`parser.rs`) has a variant for each kind of node: `Number`, `Text`, `Boolean`, `Reference`, `FunctionCall`, `BinaryOp`, `UnaryOp`, `ArrayIndex`, `Range`, `Array` (an array constant, ADR-064) and `CallResult` (calling a `LAMBDA`'s result). A formula is parsed once per `CalcPlan`, so a simulation of thousands of iterations parses each formula once.

## Evaluating a formula

The evaluator walks the tree with an `EvalContext` (`evaluator/mod.rs`) that holds everything a formula may read:

| Field | Holds |
| --- | --- |
| `scalars` | Every calculated scalar by its full name, the included values (`@costs.x`), and, laid over them for one formula, the columns of the formula's own table and the short names that hide another name |
| `tables` | Every table's columns, shared (`Arc`), never copied per formula |
| `aliases` | The short names the current formula may use, resolved once per section (`names.rs`) |
| `current_row`, `row_count` | The row a row formula is in; `None` for a scalar formula |
| `lag`, `growing_table` | `PREV`: how many rows back a reference is read, and the table growing row by row ([04](04-DEPENDENCY-RESOLUTION.md#prev-columns-that-read-the-row-above)) |
| `whole_args`, `hidden_row` | The arguments read as whole columns in a row formula (ADR-058): while one is evaluated, the row is hidden |
| `scenarios` | Each scenario's overrides, for `SCENARIO()` |
| `column_numbers`, `formula_table`, `formula_column` | Each table's column numbers as the export lays them out, and the formula's own table and column: what `COLUMN` answers |

A value is `evaluator::Value`: `Number`, `Text`, `Boolean`, `Array` (a `Grid`: its items row by row and its number of columns, ADR-064's addendum), `Error`, `Lambda` or `Null`. `Error` is an error held in one item of an array, as Excel holds it (`SQRT({4;-1})` is `{2;#NUM!}`): only an item holds one, never a cell, a scalar or a column. The functions that work item by item and the operators keep it in its item, the IS functions, `IFERROR`, `IFNA`, `COUNT`, `COUNTA`, `IF` and `INDEX` read it there, and `evaluate` turns an array that holds one into the formula's error, naming the item, for every other reader (`evaluator/error_item.rs`, ADR-093).

```mermaid
flowchart TB
    cell["a cell of the order"] --> kind{"its kind"}
    kind -- "Cell::Scalar" --> sctx["context: scalars, short names<br/>of the scalar's group, no row"]
    sctx --> seval["evaluate_cell once"]
    seval --> one{"one value?"}
    one -- yes --> store1["Variable.value (and is_date)"]
    one -- "an array of several" --> err1["error: aggregate it with SUM or INDEX"]
    kind -- "Cell::Column" --> rctx["context: the table's columns<br/>laid over the scalars"]
    rctx --> loop["evaluate_cell for row 0, 1, ... n-1"]
    loop --> typ["column type from the first row:<br/>Text, Boolean, else Number<br/>(a date is its text)"]
    typ --> store2["a new Column in the table"]
    kind -- "Cell::Columns" --> rec["recursive.rs: the group's<br/>columns row by row together"]
    kind -- "Cell::Game" --> game["games.rs: payoffs, equilibria,<br/>results as scalars"]
    kind -- "Cell::Network" --> net["network.rs: the Bayesian network,<br/>posteriors as scalars"]
```

A name in a row formula is the value in the current row, except inside an argument Excel reads as a range (`SUM(revenue)`, `SUMIFS(months.revenue, ...)`), where it is the whole column. `whole_column.rs` holds the one table of which argument of which function is a range; the evaluator, the parser (which refuses an array constant where Excel wants a range), the columns that grow row by row through `PREV` (`recursive.rs`) and the Excel translation, both ways, all read it.

## Finding a function

```mermaid
flowchart LR
    call["FunctionCall NAME(args)"] --> upper["upper-case the name"]
    upper --> m["math"] -->|"not mine"| a["aggregation"] -->|"not mine"| l["logical"] -->|"..."| more["text, dates, lookup, financial,<br/>normal, schedule, regression,<br/>statistical, trig, conditional,<br/>array, info, forge, advanced"]
    more -->|"none"| unknown["Unknown function: NAME"]
    m -->|"mine"| result["Value"]
    a -->|"mine"| result
    l -->|"mine"| result
    more -->|"mine"| result
```

`evaluate_function` in `evaluator/mod.rs` asks each family module's `try_evaluate(name, args, ctx)` in turn; the first to answer `Some` wins. A family module checks its arguments with the shared helpers (`require_args`, ...) and evaluates them itself, so a function decides whether an argument is read as a number, a column or a lambda.

A function of one value (`LEN`, `MOD`, `ROUND`, `SIN`, ...) given an array works on each item and answers an array (`evaluator/each_item.rs`, ADR-094).

The **function registry** (`src/functions/definitions.rs`) is a separate list of every function's name, category, syntax and description. Neither the calculator nor the Excel export reads it; `forge functions` (`functions_core`) does, and through it the MCP tool, Studio's suggestions and `docs/FUNCTIONS.md` (regenerated on `main` by CI). Tests tie them together:

| Test | In | Checks |
| --- | --- | --- |
| `every_listed_function_is_known_to_the_calculator` | `src/functions/registry.rs` | each listed function is found by some `try_evaluate` |
| `every_listed_excel_function_is_known_to_the_export` | `src/excel/excel_functions.rs` | each listed Excel function is in the export's list |
| `every_function_count_written_anywhere_is_the_registry_count` | `validation/repo/src/doc_counts.rs` | the count in the README and docs matches the registry |
| the Gnumeric suite | `validation/gnumeric/` | each function's results match Gnumeric or LibreOffice |

[10](10-EXTENDING-FORGE.md#add-a-function) is the checklist for adding one.

## Errors: all of them, at once

A failing cell does not stop the calculation. Every cell that does not read it is still calculated, and the error names where it happened, so one run reports everything that is wrong.

```mermaid
flowchart LR
    a["assumptions.rate<br/>=1/assumptions.zero"] -->|fails| f1["failure"]
    b["months.interest<br/>=balance * assumptions.rate"] -->|reads a failed cell| s1["not calculated"]
    c["year.total<br/>=SUM(months.interest)"] -->|reads one not calculated| s2["not calculated"]
    d["year.revenue<br/>=SUM(months.revenue)"] -->|independent| ok["calculated"]
```

What `forge calculate` prints for that model:

```text
Error: Formula evaluation error: 1 formula failed:
  - assumptions.rate: Division by zero (formula: =1/assumptions.zero)
  Not calculated, because they use a failed formula:
  - months.interest (uses assumptions.rate)
  - year.total (uses months.interest)
```

- `evaluate_rows` puts the row (one-based) before a row formula's error, and `errors.rs` (`locate_error`) adds the cell's name and the formula. The formula is quoted to its first 200 characters, counted in characters, and the error says how many it left out (`... (100 more characters)`), so a formula nested 100,000 deep does not make an error of 196 KB.
- A failed or skipped cell gets no value, so nothing can read a stale number from it.
- `Outcome::report` sorts the failures and the skipped cells by name, so the report is the same on every run.
- A cycle, uneven columns in a table with row formulas, and an included file that fails stop the calculation before any cell is evaluated: there is no order to follow.

## Precision

The engine calculates in `f64` and keeps full precision between formulas. At its edges it does what Excel does (`src/core/precision.rs`):

| Rule | Where | Decision |
| --- | --- | --- |
| A number written to a file or printed is rounded to 15 significant digits (`418.3299999999999` is stored as `418.33`) | `precision::to_15_digits`, the writer, the cores' results | No ADR of its own; ADR-065 builds on it |
| Two numbers compare as equal when they agree to 15 digits | `evaluator/operators.rs` (`values_equal`) | ADR-065 |
| A formula's last `+` or `-`, and the last addition of `SUM`, are 0 when they nearly cancel | `precision::final_sum`, `evaluate_cell` | ADR-066 |
| A test states the exact bits a result must have (`assert_exact!`), or compares with a stated tolerance | `src/lib.rs` | |

## Caching between calculations

A Monte Carlo simulation calculates the same formulas thousands of times with different inputs. `CalcPlan` (`plan.rs`) keeps what depends only on names and formulas:

- parsed syntax trees, by the formula's text (a syntax error is kept as its message);
- the calculation order and each cell's dependencies, by a fingerprint of every name and formula in the model;
- how each name resolves;
- a plan of its own for each included file.

A model with any other name or formula gets its own entry, so a cached plan never changes a result: `ArrayCalculator::with_plan` gives the same answers as `ArrayCalculator::new`, only faster. Values are never cached.

`forge simulate` shares one plan across its iterations, and `forge simulate --seek` one across all its simulations. The other searches (goal seek, break-even, sensitivity, tornado, the sweeps of `forge insights`) call `ArrayCalculator::new` at each step, so each step parses and orders the model afresh.
