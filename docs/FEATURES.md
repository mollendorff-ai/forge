# Forge Features

The reference for what Forge does, one section per feature. For a first model, start with the [README](../README.md); for the functions, [FUNCTIONS.md](FUNCTIONS.md).

## Which command answers which question

A spreadsheet calculates cells. Each of these questions needs more than that, and Forge has a command for each, from the same YAML file; each one's section below says how it is written:

| The question | The command |
| --- | --- |
| How likely is the year to make money? | `forge simulate`: Monte Carlo with seven distributions (normal, triangular, uniform, PERT, lognormal, exponential, discrete), percentiles, and the input value that reaches a chosen probability |
| Which input matters most? | `forge elasticity` (per 1% of each, no ranges), `forge tornado` (over ranges you give), `forge sensitivity` |
| What if things go well, or badly? | `forge scenarios`: probability-weighted, with the expected value |
| Invest now, wait, or walk away? | `forge decision-tree` (backward induction), `forge real-options` (Black-Scholes and binomial: defer, expand, contract, abandon) |
| How sure is that average? | `forge bootstrap`: percentile, basic and BCa intervals |
| How does one risk lead to another? | `forge bayesian`: Bayesian networks, with evidence and under a scenario; a probability may be a formula over the model, and a named query's posterior is a scalar later formulas read |
| What will a rival do, and what then? | `forge game`: the equilibria of a game in the model's `games:` section (dominated strategies, pure and mixed; a symmetric game of any number of players is written as one payoff for each strategy over how many of the others play each; with two strategies, its symmetric mixes and whether a population returns to each), the shares of a population generation by generation (`dynamics:`), and tournaments of repeated play between built-in strategies |
| Where did the budget go? | `forge variance`, `forge report` |
| What price breaks even? Hits a target? | `forge break-even`, `forge goal-seek` |
| Can my colleague open it in Excel? | `forge export` writes a workbook with live formulas; `forge import` reads one back |
| Does the model still give the figures it states? | `forge validate`: each formula with its result stored and up to date, and the `expect:` of the file and of each scenario |
| Can an agent change the model without breaking it? | `forge edit`: set a value or a formula, add or delete, rename a name and every name that reads it, make an input uncertain or certain again; a change is kept only when the model reads back valid, comments and layout untouched |

---

## Commands

```bash
# Core Operations
forge validate <files...>           # Validate YAML model(s)
forge calculate <file>              # Execute all formulas
forge edit <file> --set year.price=17  # Change the model's text, comments kept
forge audit <file> <variable>       # Trace formula dependencies
forge watch <file>                  # Validate and calculate again on every save
forge report <file>                 # A calculated file's scalars side by side

# Analysis
forge sensitivity <file> --vary VAR -r RANGE --output-var OUTPUT
forge goal-seek <file> --target VAR --value N --vary INPUT
forge break-even <file> --output-var OUTPUT --vary INPUT
forge variance <budget> <actual> --threshold PCT
forge compare <file> --scenarios A,B   # Scenarios side by side

# Prediction & Simulation
forge simulate <file> --iterations N    # Monte Carlo
forge scenarios <file>                  # Scenario analysis
forge decision-tree <file>              # Decision trees
forge real-options <file>               # Real options
forge tornado <file>                    # Tornado diagrams
forge bootstrap <file>                  # Bootstrap resampling
forge bayesian <file> -q NODE -e NODE=STATE   # Bayesian network inference

# Excel Bridge
forge export <yaml> <xlsx>          # YAML → Excel with formulas
forge import <xlsx> <yaml>          # Excel → YAML

# AI Integration
forge mcp                           # Start MCP server
forge serve --port 8080             # Start REST API

# Reference
forge functions                     # List all 210 functions
forge schema v5                     # Show JSON schema
forge examples monte-carlo          # Show example YAML
```

Schemas and runnable examples, from the binary itself:

```bash
# View JSON schemas for model validation
forge schema                    # List available versions
forge schema v1                 # Show v1.0.0 schema (scalar-only)
forge schema v5.1               # Show the 5.1.0 model format schema (use for new models)
forge schema v5.2               # 5.1.0 plus the period column (ADR-053)
forge schema v5 > schema.json   # Pipe to file for IDE use

# View runnable examples for Forge capabilities
forge examples                  # List all examples
forge examples monte-carlo      # Monte Carlo simulation
forge examples scenarios        # Probability-weighted scenarios
forge examples decision-tree    # Sequential decision modeling
forge examples real-options     # Option pricing for flexibility
forge examples tornado          # Sensitivity analysis
forge examples bootstrap        # Confidence intervals
forge examples bayesian         # Probabilistic graphical models
forge examples variance         # Budget vs actual analysis
forge examples breakeven        # Break-even calculations

forge examples monte-carlo --run  # Show and execute example
forge examples --json             # Machine-readable list
```

---

## The Model File

A model is one YAML file that holds inputs, formulas and the last result of each formula, the way an Excel cell holds a formula and its value (ADR-051).

```yaml
_forge_version: "5.1.0"

assumptions:
  price_per_dozen: 16        # an input: a plain number
  rent_per_month:
    value: 4800              # an input with metadata
    unit: CAD
    better: lower

months:                      # a table: lists are columns, strings are row formulas
  month: [1, 2, 3]
  dozens: [1650, 1700, 1690]
  revenue: "=dozens * assumptions.price_per_dozen"

year:
  revenue:
    formula: "=SUM(months.revenue)"   # a calculated scalar
  profit:
    formula: "=year.revenue - assumptions.rent_per_month * 3"
```

`forge calculate` writes each formula's result into the same file, next to its formula, and nothing else:

```yaml
year:
  revenue:
    formula: "=SUM(months.revenue)"   # a calculated scalar
    value: 81600
  profit:
    formula: "=year.revenue - assumptions.rent_per_month * 3"
    value: 67200
```

Comments, quotes, blank lines, key order and inputs stay as you typed them, and a `.yaml.bak` keeps the previous file. If the results cannot be written without changing anything else, Forge leaves the file alone and says so. `--dry-run` shows the results without writing. A stored `value` can be out of date after you change an input, as with any saved result: run `forge calculate` again, and `forge validate` reports any value that no longer matches its formula, and any formula with no value stored yet.

**`forge edit` changes the model's text, and nothing else (ADR-075).** `--set year.price=17` sets an input, `--set 'months.sales=[100, 120, 90]'` a table's column of numbers or dates, one value for each row, and `--set 'products.name=[Basic, Plus Pro]'` a column of text, each row written in the quotes it had (a column of true and false, or with an empty cell, is refused), `--formula 'year.margin==year.profit / year.revenue'` a formula, `--add year.tax=0.15` or `--add 'year.net==year.profit * 0.85'` adds an input or a formula (a column, in a table) at the end of its group, in the indentation of the keys there, and `--delete year.old_fee` takes one out with the lines under it, leaving a comment above it. `@costs.rent` is changed in the file included as `costs`. `--rename year.price=unit_price` renames a name and every name that reads it; `--uncertain` and `--certain` make an input a distribution and back; and `--add-strategy sealed_bids.strategies.bid_50`, `--delete-strategy`, `--add-player` and `--delete-player` change a game's strategies and players, a new cell 0, `--set-habit rivalry.players.copycat=random` a tournament player's habit, and `--insert tournament=war` adds a game from a template (`forge templates` lists them) (`forge edit --help`). Every other byte stays as it was. A change is made only when Forge reads the model back valid, with that change and nothing else: otherwise no file is written, and the message says why. The MCP tool `forge_edit` takes the same changes as JSON. Results are not written by `edit`: `forge calculate` writes them.

**Anchors and aliases work; a YAML merge key does not (ADR-071).** `players: &roster [a, b]` and later `players: *roster` reuse a whole block. A merge key, `<<: *base`, is refused wherever it is written, in the model, an included file or an analysis section, with its place: `'scenarios.more.<<' is a YAML merge key (<<), which Forge does not read`. YAML 1.2 dropped merge keys, and a reader in 1.2 mode would see a different model; write the keys out, or make the change a scenario.

How Forge reads a group under a top-level key: it is a **table** if any entry is a list or a period column (`{start, count, unit}`, below); otherwise a **group of scalars** if any entry is a number or has `value:` or `formula:`. In a group of scalars, a formula needs the `formula:` form, because a bare string has no place to hold its result.

**`_forge_version` is the version of the model format, not of Forge.** Forge 10 reads nine formats: `1.0.0` (scalars only), `5.0.0` (tables, with every scalar written as `{value: ..., formula: ...}`, nulls included), `5.1.0` (5.0.0 plus the short form above), `5.2.0` (5.1.0 plus the period column, needed only by a file that has one; `forge upgrade --to 5.2.0`), `5.3.0` (5.2.0 plus the empty cell, below; `forge upgrade --to 5.3.0`) `5.4.0` (5.3.0 plus a date as a scalar and `format:`, below; `forge upgrade --to 5.4.0`) `5.5.0` (5.4.0 plus games, below; `forge upgrade --to 5.5.0`) `5.6.0` (5.5.0 plus `expect:`, below; `forge upgrade --to 5.6.0`) and `5.7.0` (5.6.0 plus `decision:`, a choice between named options that `forge simulate` makes on its draws, ADR-083; `forge upgrade --to 5.7.0`, which refuses a model with a top-level group named `decision`, since before 5.7.0 that is a group; 5.7.0 also takes `null` in a column of text as an empty cell, as 5.3.0 does in a column of numbers, and a column of data that holds numbers, text and true/false together, below). The format changes only when files change. `forge upgrade model.yaml` converts a 5.0.0 model to 5.1.0 in place, keeping its comments, and checks that the result reads as the same model before writing it. `forge schema v5.1` prints the JSON schema.

---

### Several documents in one file

A file can hold several YAML documents separated by `---`, each with its own `_forge_version` and an optional `_name`. They are one model laid out in parts (ADR-052): a formula in one document uses tables and scalars from any other by their usual names (`=SUM(sales.amount)`), and `forge calculate` writes each result into the document that holds its formula. A name defined in two documents is an error; two versions of the same model (a budget and an actual) belong in two files, which `forge variance` compares.

---

## Core Features

### Formula Evaluation

- **Row-wise formulas**: `=revenue - expenses` (applies to each row)
- **Aggregation formulas**: `=SUM(revenue)`, `=AVERAGE(profit)`
- **Cross-table references**: `=pl_2025.revenue`
- **Array indexing**: `revenue[3]`
- **Array constants**: `=LARGE(x, {1,2,3})`, `=MATCH(v, {"a";"b";"c"}, 0)`: a row `{1,2,3}` or a column `{1;2;3}` of numbers, texts and `TRUE`/`FALSE`, as in Excel, kept by `forge export` and `forge import` (ADR-064). Not two-dimensional `{1,2;3,4}`, and no error values inside the braces
- **Nested functions**: `=ROUND(SQRT(revenue), 2)`. A formula may nest 128 levels (parentheses, function arguments, `[ ]`, a run of `-` or `^`, and each `+`, `*`, `&` or comparison of a chain such as `a + b + c`); a deeper one is refused with a message naming the cell, where it used to end the process with a stack overflow
- **Values from other files**: `=amount * @rates.fx.usd_eur` (see below)
- **The row above**: `=PREV(closing, loan.principal)` (see below)

### Periods and the Row Above

A table over time needs two things: its periods, and a way for a row to read the one before it (ADR-053).

```yaml
_forge_version: "5.2.0"
loan:
  principal: 1000
  rate_per_month: 0.01
  payment: 300

schedule:
  month: {start: 2026-12, count: 5, unit: month}
  opening: "=PREV(closing, loan.principal)"
  interest: "=opening * loan.rate_per_month"
  paid: "=MIN(loan.payment, opening + interest)"
  closing: "=opening + interest - paid"
```

```text
month        opening   interest   paid        closing
2026-12-01   1000      10         300         710
2027-01-01    710       7.10      300         417.10
2027-02-01    417.10    4.171     300         121.271
2027-03-01    121.271   1.21271   122.48371     0
2027-04-01      0       0           0           0
```

- **A period column** is written `{start: ..., count: ..., unit: ...}` and is the column of the dates on which `count` periods start. `unit` is `day`, `week`, `month`, `quarter` or `year`. `start` is a month (`2026-12`, its first day), a day (`2026-12-15`) or a year (`2026`). It gives the table its rows, and it is an ordinary date column: `YEAR(month)`, `MONTH(month)`, `INDEX(schedule.month, 4)`. A start on the 31st gives the last day of the shorter months. It needs `_forge_version: "5.2.0"`.
- **`PREV(value, first)`** is `value` as it is in the row above, and `first` in the first row. `value` can be any expression: `=PREV(sales * 1.01, 100)` grows 1% a row from 100, `=PREV(total, 0) + amount` is a running total, `=sales / PREV(sales, sales) - 1` the change from the row above. `PREV(value, first, 12)` reads 12 rows up, and gives `first` in the first 12 rows. It works in every format that has tables.
- **Columns that read each other through `PREV`** (`opening` and `closing` above) are calculated together, row by row. Within a row nothing may be circular: `opening` may read `closing` only through `PREV`. A cycle through a scalar (`=SUM(schedule.closing)`) or another table is an error.
- **`ROW()`** is the number of the row, from 1: `=1 / (1 + wacc) ^ ROW()` is the discount factor of each year.
- A column calculated row by row is known only up to the row being calculated, so reading a later row of it (`INDEX(closing, 5)` in a row formula of its own table) is an error; that belongs in a scalar.

**Empty cells** (format 5.3.0, ADR-059). `null` in a column of numbers is an empty cell, as a month that has no actual yet: `actual: [985, 1032, null, null]`. It does what Excel does with one, as measured in Gnumeric and LibreOffice:

- Aggregates skip it, and count a real 0: `SUM`, `COUNT`, `AVERAGE`, `MIN`, `MEDIAN`, `STDEV` and the `IF` functions of 10, empty, 30, empty, 0 are 40, 3, 13.33, 0, 10, 15.28. `COUNTBLANK` counts the empty cells; `COUNTIF(x, "")` counts them too, and `COUNTIF(x, 0)` does not.
- A formula reads it as 0 in arithmetic, `""` in text and FALSE in a condition, and `= 0` and `= ""` are both TRUE. `ISBLANK` is TRUE and `ISNUMBER` FALSE, so `is_actual: "=ISNUMBER(actual)"` marks the months that have one.
- A formula never gives an empty cell: `=actual` is 0 where `actual` is empty, as in Excel. Only data has empty cells.
- `NPV`, `IRR` and `MIRR` skip it, so the cash flows after it are discounted a period earlier, as in Excel; `forge audit` warns when one reads a column with an empty cell. `XNPV` and `XIRR` leave out the cash flow with its date.
- `forge calculate` keeps the nulls, JSON shows `null`, `forge export` writes an empty cell, and `forge import` reads one back as `null` (beside formulas that run further down, the last cells of a column of numbers are empty cells too). From format 5.7.0 `null` in a column of text is an empty cell too (`ISBLANK` is TRUE, `COUNTA` does not count it, and `&` reads it as ""), and `forge import` writes 5.7.0 for a sheet's column of text with an empty cell. A column of dates or of true and false still refuses `null`.

**A column of more than one kind** (format 5.7.0, ADR-095). A column of data may hold numbers, text and true/false together, each cell as its own kind, and `null` among them is an empty cell: `note: ["n/a", 100, 200, null, true]`. It reads as Excel reads a sheet column of the same cells: `SUM` of it is 300 (the text and the logical value are left out), `COUNT` is 2 and `COUNTA` is 4 (the empty cell is not counted). `forge calculate` shows each cell as its kind and `forge export` writes each back as its kind. `forge import` keeps a sheet column of more than one kind this way (a note among numbers was imported as 0, and numbers in a column that began with text as text) and writes 5.7.0. A column of an earlier format that mixes kinds is refused, with the format that takes it, and `forge edit --set` does not change such a column. A column of dates is not mixed with them: a date is a number, as Excel holds it.

`examples/mortgage` (a 300-month schedule with extra payments), `examples/periods/monthly_plan.yaml` (growth, seasons and running cash) and `examples/periods/dcf.yaml` (a five-year valuation) use them; their numbers are checked against Python in `src/cli/commands/examples.rs` (its `demo_examples` tests).

### Values from Other Files (`_includes`)

A model can read scalars from another YAML file. Name the file and a namespace in `_includes`, then write `@namespace.` before the scalar's name:

```yaml
# rates.yaml
_forge_version: "5.1.0"
fx:
  usd_eur: 0.92
  eur_usd:
    formula: "=1 / fx.usd_eur"
```

```yaml
# model.yaml
_forge_version: "5.1.0"
_includes:
  - file: rates.yaml
    as: rates
sales:
  amount: [1000, 2000, 3000]
  amount_eur: "=amount * @rates.fx.usd_eur"   # [920, 1840, 2760]
summary:
  back_to_usd:
    formula: "=SUM(sales.amount_eur) * @rates.fx.eur_usd"   # 6000
```

- The included file is calculated first, with its own `_includes`, so a value it defines by formula (`fx.eur_usd`) can be used.
- Paths are relative to the including file. A file that includes itself, directly or through another, is an error.
- A column of a table of the included file is `@namespace.table.column` (`@prices.list.per_kg`), its formula columns calculated. In a row formula it pairs row by row with the formula's own table, so both must have as many rows; otherwise the error names both files and their lengths. A lookup or an aggregate reads the whole column whatever the lengths: `INDEX(@prices.list.per_kg, 2)` in a row formula, `SUM(@prices.list.per_kg)` in a scalar or a row formula (ADR-058).
- A name that the included file does not have is an error that names the `_includes` entry it needs.
- A group in the model can have the same name as a namespace; `@` keeps them apart.
- `forge tornado`, `goal-seek`, `break-even` and `sensitivity` vary a scalar of the included file named as a scenario names it, `@rates.fx.usd_eur` (or `@rates.usd_eur` when only one of its scalars has that name), and the included file is calculated with each value. An `_includes` entry that is not there is an error that lists the model's entries.
- `forge export` writes the included file's scalars to a sheet of their own (`rates.Scalars`, names `rates.fx.eur_usd`), and a formula that reads one (`@rates.fx.eur_usd`) as a reference to its cell, so changing the rate in Excel changes every result that uses it. The included file's own formulas are formulas on that sheet. Its tables are written to their own sheets (`rates.prices`), with their formulas, and a formula that reads one of their columns (`@rates.prices.eur`) as a reference to that sheet: the same row in a row formula, the whole column where Excel reads a range (an aggregate, `RANK`'s ref, the values of `NPV`). An include of the included file is not followed: a formula that reads one is written as its value and listed.
- `forge import` turns such sheets back into the included file (`rates.yaml`, beside the imported model, with its scalars and its tables) and their references into `@rates.fx.eur_usd` and `@rates.prices.eur`, with an `_includes` entry. If a file of that name is already there and calculates to the sheets' values (usually the original), it is kept as it is; if it holds other values, the import stops before writing anything.
- With the MCP server and inline `content`, pass the included files in the `includes` map (see [MCP.md](MCP.md)).

### 210 Excel-Compatible Functions

The full list, by category, is in [FUNCTIONS.md](FUNCTIONS.md); `forge functions` prints it. Most are Excel's, under Excel's names, so a formula reads as it would in a cell. Some are not in Excel: `VARIANCE`, `VARIANCE_PCT` and `VARIANCE_STATUS` (which knows that a cost under budget is good news), `BREAKEVEN_UNITS`, `BREAKEVEN_REVENUE`, `SCENARIO`, `PREV` for the row above, `COUNTUNIQUE`, and the seven `MC.*` distributions `forge simulate` draws. A formula can hold a list in braces as in Excel, a row `{1,2,3}` or a column `{1;2;3}`: `=LARGE(x, {1,2,3})` ([ADR-064](architecture/ADR-064-ARRAY-CONSTANTS.md)). `TREND` and `GROWTH` are left out on purpose: they return arrays. `XMATCH` takes no wildcards and no binary search. Each function is checked against Gnumeric, LibreOffice, R or Python ([how we know the numbers are right](../README.md#how-we-know-the-numbers-are-right)). A worked example of the loan and regression functions is in `examples/capex-plan`.

**Dates, `+` and `&`** (ADR-054):

- A date is written `2026-01-31`, in a column or in a formula. Wherever a formula reads a number it is its day number, as in Excel: `=e - d` is the days between two dates, `=d + 30` the day number 30 days on, `=IF(d > "2026-06-01", 1, 0)` and `=d = DATE(2026, 1, 31)` compare days, `MIN`, `MAX` and `COUNT` take dates, and `COUNTIF(t.d, ">=2026-02-01")` counts them. Where a formula reads text it is that text: `=LEFT(d, 4)` is `2026`.
- `DATE(y, m, d)`, `EDATE`, `EOMONTH`, `WORKDAY` and `TODAY` give a date (`DATE` before 1900-03-01 gives its day number); a date plus or minus days gives a day number. `TEXT(d, "mmm d, yyyy")` writes either as you like.
- **A difference from Excel: before 1900-03-01 the calendar is the real one.** Excel counts a 29 February 1900 that never was; Forge, as LibreOffice and Google Sheets do, does not. `WEEKDAY(0)` is 1 (day 0 is 1899-12-31, a Sunday) where Excel gives 7, and `WEEKDAY(60)` and `EDATE(60, 0)` are `#NUM!` (day 60 names no day of the calendar) where Excel gives 4 and 60. From 1900-03-01 on, every serial is Excel's (ADR-054).
- **A scalar can be a date** (format 5.4.0, ADR-060): `last_actual: 2026-10-31`, or `value: 2026-10-31`. It is read as a cell of a date column is: `=YEAR(inputs.last_actual)` is 2026, `">" & inputs.last_actual` is a criterion on dates, `=LEFT(inputs.last_actual, 4)` is `2026`. A formula scalar whose value is a date (`=EOMONTH(last_actual, 12)`, `=DATE(2026, 10, 31)`) is a date too. Both print as dates in `calculate`, `report`, `compare`, `audit` and Forge Studio, are text in JSON (`"2026-10-31"`), are written back as dates in a 5.4.0 file (as the day number in an older one), and are date cells in the exported workbook. A date is a full day from 1900-03-01 on and has no `unit:`; a month (`2026-10`) is refused with the form to write. A scenario can give a date input another date. `sensitivity`, `goal-seek`, `break-even`, `tornado` and `probability-seek` do not vary a date input, and `variance` lists a date among the scalars it does not compare.
- `+` adds: `"5" + 1` is 6, and text that is not a number or a date is `#VALUE!`. `&` joins text: `=name & "-" & d`.
- `TEXT(value, format)` reads these Excel format codes: digits `0` and `#`, a point, `,` between digits, `%`, `E+00`, text in quotes (and `$ - + ( ) :` and spaces as they are), and for dates `yy yyyy`, `m mm mmm mmmm`, `d dd ddd dddd`, with names in English; and (ADR-061) up to three sections `positive;negative;zero` (the negative one has no minus of its own: `#,##0;(#,##0)`), a colour in brackets (`[Red]`, no text), `_x` (a space), `*x` (nothing) and a run of `,` after the last digit, each dividing by 1,000 (`0.0,,"M"`). Any other code (a fourth section, a condition such as `[>1000]`, a locale tag, times, fractions) is an error that says which part Forge does not read.

### How a number is shown (`format:`)

`format:`, beside `unit:` (format 5.4.0, ADR-061), says how a number is shown, with any code `TEXT` reads: `price: {value: 16, format: "$#,##0.00"}`, a data column `{value: [...], format: "0%"}`, a formula column `{formula: "=...", format: "#,##0;(#,##0)"}`, and a date code on a date (`"mmm yyyy"`). It never changes the value: `calculate`, the file it writes and every value in JSON stay as they are. `forge export` writes the code into each cell, `forge import` reads it back where a column's cells share one, `forge report`'s table and Markdown show the formatted text (CSV and JSON the value), and so do the terminal output of `forge calculate` (the formatted value, then the full value in brackets: `year.margin = 0.2%  (0.00203274189215848)`; a column's formatted values are separated by `;`, as a format may write commas), `forge scenarios` and `forge compare`'s table and Markdown, JSON has a `formatted` map beside the values, and Forge Studio shows what Forge formats. A code Forge does not read, a date code on a number and a number code on a date are refused. A formula column's long form keeps its `unit:` and `notes:` too (they were dropped).

---

## Games (format 5.5.0, ADR-068)

A `games:` section holds games played once: players, their strategies, and a payoff table whose cells are numbers or formulas over the model. It can also hold tournaments of repeated play (below). Because the cells are formulas, `scenarios`, `compare`, `tornado`, `sensitivity`, `goal-seek` and `simulate` work on a game as on any model: they move an input, and the payoffs move with it.

```yaml
_forge_version: "5.5.0"
inputs: {gain: 2, penalty: 4, audit_cost: 1, harm: 3}
games:
  inspection:
    players: [ai, human]
    strategies:
      ai: [comply, cheat]
      human: [audit, trust]
    payoffs:                     # the first player's strategy, then the second's
      comply: {audit: [0, =-inputs.audit_cost], trust: [0, 0]}
      cheat:  {audit: [=-inputs.penalty, =-inputs.audit_cost], trust: [=inputs.gain, =-inputs.harm]}
```

- **A cell** has one payoff per player, in the order of `players`. With more players, `payoffs:` nests one level per player. `symmetric: true` (every player with the same strategies) takes one payoff per cell, the first player's; with two players the second player's is read from the mirror cell. A strategy list can be one list for every player (`strategies: [stag, hare]`).
- **A symmetric game of many players** is written with one payoff for each strategy, a number or a formula over how many of the _other_ players play each strategy, `<game>.others.<strategy>` (ADR-073). Forge expands it into the whole table, so everything above works on it as on a table written out. A symmetric game of three or more players must be written this way, two players may be, and only that game's payoffs can read its counts. `others` is not a strategy name. [`examples/games/public-goods.yaml`](../examples/games/public-goods.yaml) has five players:

```yaml
games:
  pg:
    players: [a1, a2, a3, a4, a5]
    strategies: [contribute, keep]
    symmetric: true
    payoffs:                     # one player's payoff, for its own strategy
      contribute: =r * endowment * (pg.others.contribute + 1) / 5
      keep: =endowment + r * endowment * pg.others.contribute / 5
```

- **What Forge works out:** strictly dominated strategies, removed one at a time (by another of the player's own strategies; weak dominance is noted, not removed); every pure equilibrium, for any number of players; every mixed equilibrium for two players with at most ten strategies each, by support enumeration, the method nashpy uses; for a game marked symmetric with two strategies, of any number of players, every mixed equilibrium in which all players play alike, and whether a population returns to it (below); and each strategy's payoff when the others play each of theirs equally often. In a degenerate game, where a tie can give a whole line of equilibria, the list may be incomplete, and `degenerate` is 1.
- **A symmetric game of two strategies, of any number of players:** when every other player plays the first strategy with probability _x_, it pays more than the second by _g_(_x_) = Σₖ C(_n_−1, _k_) _x_ᵏ (1−_x_)ⁿ⁻¹⁻ᵏ _d_ₖ, where _d_ₖ is the difference with _k_ of the others playing it (ADR-073). Each root of _g_ between 0 and 1 is an equilibrium in which every player plays the first strategy with probability _x_. These follow the pure ones, by increasing _x_, and the list of them is complete: a root where _g_ touches 0 without changing sign is found too. `<game>.equilibrium_<k>.stable` is 1 when a population returns to that equilibrium after a small change in the shares (_g_ falls through 0 there) and 0 when it moves away; it exists for every equilibrium in which all play alike, pure or mixed, two players included. Mixed equilibria in which players mix differently are not looked for when there are more than two players, so such a game has no `equilibria` count, and the report says so. When the two strategies pay the same however many of the others play each (the public goods game at _r_ = _n_), every mix is an equilibrium: `degenerate` is 1, the tie is named and none of the mixes is listed. [`examples/games/volunteers-dilemma.yaml`](../examples/games/volunteers-dilemma.yaml) has five players, one of whom must volunteer: each does with probability 1 − 0.4^(1/4) = 0.2047, and nobody does with probability 0.318.
- **`forge game model.yaml`** prints each game's dominated strategies, equilibria, ties and even-mix payoffs (`--game NAME` for one game, `--scenario NAME`, `-o FILE` for YAML or JSON, which also has every cell's payoffs). Forge Studio shows the same on its Model view, worked out again as the inputs change, and its Games set opens the models of `examples/games`. A game of three or more players alike is drawn by count, one row for a player's own strategy and one column for each way the others split (the public goods game's 32 profiles are 10 numbers), with its pure equilibria listed by split; a game with `dynamics:` has a chart of the shares, generation by generation, and the path as a table.
- **The results are scalars** named under the game, which any formula and any command can read: `inspection.pure_equilibria`, `inspection.equilibria`, `inspection.degenerate`, `inspection.equilibrium_1.human.audit` (the probability; pure equilibria first, in table order, then mixed ones), `inspection.equilibrium_1.human.payoff`, `inspection.dominated.ai.cheat` (1 or 0), `inspection.even_mix.ai.cheat`, and, in a symmetric game of two strategies, `vd.equilibrium_6.stable` (1 or 0). `forge calculate` prints them and does not write them into the file. A name the game does not have (`equilibrium_2` of a game with one) is an error that says how many it has, so a sweep that crosses a change in the number of equilibria stops there rather than read another one under the same name.
- **Checked:** every equilibrium in the tests is checked with nashpy 0.0.43 or by hand. In the example above the human audits a third of the time and the AI cheats a third of the time; with the penalty at 8 the audit rate falls to a fifth and the cheating stays at a third.
- **Excel:** `forge export` does not write the payoff formulas, since Excel cannot find an equilibrium. The results are written as numbers as of the export and do not follow the inputs, and the export warns and names the games.
- **Not in this format:** mixed equilibria for three or more players in which players mix differently, and any with three or more strategies (their pure equilibria are found), extensive-form games (moves in turn), auctions and continuous strategies, dominance by a mix of strategies, and strategies written by the user. Strategy shares that change by generation are `dynamics:` (below).

### Strategies that spread (`dynamics:`)

In a symmetric game, of any number of players and strategies, the share of each strategy in a population, generation by generation, by the discrete replicator equation _x_′ₛ = _x_ₛ (_f_ₛ + _b_) / (_f̄_ + _b_). _f_ₛ is what strategy _s_ pays against the population, over every way the other players' strategies can fall; _f̄_ is the average and _b_ is `baseline` (0 if not given). It is exact arithmetic, with no step size. `start` gives every strategy's share, adding up to 1; `generations` is a whole number from 1 to 100,000; each of the three can be a formula, so a scenario or a tornado moves them. A strategy that is played and pays no more than minus the baseline would take its share below 0: it is refused with the strategy, the generation and a baseline that is enough (above minus the least payoff in the table). `<game>.dynamics.share.<strategy>` and `<game>.dynamics.payoff` are the shares and the average payoff after the last generation; `forge game` prints every generation, and `-o` writes them as `dynamics.path`. [`examples/games/hawk-dove.yaml`](../examples/games/hawk-dove.yaml) goes from 10% hawks to _V_/_C_ = 2/3; in [`examples/games/stag-hunt.yaml`](../examples/games/stag-hunt.yaml) every hunter hunts the stag from a start of 0.8 and the hare from 0.7, either side of the mix at 3/4. Checked every generation against egttools (`validation/games/dynamics.py`), and again in R from the payoffs alone (`validation/games/many_players.R`), which also finds the symmetric mixed equilibria as polynomial roots. Continuous time, mutation and finite populations are left out (ADR-073).

```yaml
games:
  hawk_dove:
    # players, strategies, symmetric: true and payoffs as above
    dynamics:
      start: {hawk: 0.1, dove: 0.9}   # every strategy, adding up to 1
      generations: 200
      baseline: 5                     # added to every payoff in the equation
```

### Tournaments

A tournament plays a symmetric game of two strategies (cooperate first, defect second) round after round, between built-in strategies, each against every other:

```yaml
games:
  dilemma:
    players: [me, you]
    strategies: [cooperate, defect]
    symmetric: true
    payoffs:
      cooperate: {cooperate: 3, defect: 0}
      defect: {cooperate: =5 - c, defect: =1 - c}
  axelrod:
    tournament:
      round: dilemma
      players:                     # a name, and the strategy it plays
        grim: grim_trigger
        tft: tit_for_tat
        ad: always_defect
        ac: always_cooperate
        rand: {plays: random, cooperate: 0.5}
      rounds: 200                  # or continuation: 0.99
      noise: 0                     # the chance that a move is flipped
      self_play: true
```

- **Strategies:** `always_cooperate`, `always_defect`, `tit_for_tat`, `suspicious_tit_for_tat` (starts by defecting), `tit_for_two_tats`, `grim_trigger` (defects for good once the other has; its own moves flipped by noise do not set it off), `win_stay_lose_shift`, `generous_tit_for_tat` (`forgive`: the chance of answering a defection with cooperation, 1/3 if not given) and `random` (`cooperate`, 1/2 if not given). They behave as the Python axelrod library's strategies of the same name. `rounds`, `continuation`, `noise` and a parameter can each be a formula.
- **Exact values:** each match is a Markov chain of at most nine states, stepped for `rounds` (up to 100,000) or solved for `continuation` (up to 0.9999). There is no seed, and a sweep over `noise` or `continuation` is smooth.
- **Results:** `axelrod.score.tft` (the expected payoff per round over its matches), `axelrod.rank.tft` (players that tie share a rank), `axelrod.cooperation.tft` (its share of moves that cooperate), `axelrod.match.tft.ad` (tft's payoff per round against ad) and `axelrod.stable.tft` (1 when collectively stable: no player does better against it than it does against itself, so (tft, tft) is an equilibrium of the match table). `forge game` prints the ranking, the match table and the stable players.
- **Checked:** against the axelrod library 4.14.0, every pair of the nine strategies, with noise, over fixed rounds and with a continuation, is within 2.4 standard errors of its average over seeded runs; kinship-protocol's tournament is worked out by hand where it is short (TitForTat against AlwaysDefect over 200 rounds: 199/200). `examples/games` has ten models with their numbers.

---

## API & Server Features

### HTTP REST API Server

Run `forge serve` for an HTTP API:

```bash
forge serve                                     # localhost only
FORGE_API_TOKEN=... forge serve --host 0.0.0.0  # other machines, token required
```

The API reads and writes the files that requests name, as the user running it. By default it listens on 127.0.0.1, rejects requests whose `Host` header is not this machine, and refuses, with 403 on every route, a request that a browser sends from a page of another origin than its own: another site, another port of this machine, or a file opened in the browser. So a web page cannot reach the tools unless `--cors-origin` lists its origin. Listening on another address needs a token; requests to `/api/v1/*` then send `Authorization: Bearer <token>`. Use `--cors-origin <origin>` to let a specific web app call it, once for each origin. `--root DIR` refuses any path outside `DIR`, after `..` and links are resolved, as for `forge mcp` ([MCP.md](MCP.md#keeping-files-inside-one-folder)).

**Endpoints:**

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/v1/validate` | POST | Validate YAML models |
| `/api/v1/calculate` | POST | Calculate formulas |
| `/api/v1/audit` | POST | Audit variable dependencies |
| `/api/v1/export` | POST | Export to Excel |
| `/api/v1/import` | POST | Import from Excel |
| `/api/v1/<tool>` | POST | Every other MCP tool, named as its command is: `goal-seek`, `break-even`, `simulate`, `decision-tree`, `edit`, `functions`, ... ([MCP.md](MCP.md) lists the tools) |
| `/api/v1/openapi.json` | GET | The OpenAPI 3.1 document of every endpoint |
| `/health` | GET | Health check |
| `/version` | GET | Server version |

**Example:**

```bash
curl -X POST http://localhost:8080/api/v1/validate \
  -H "Content-Type: application/json" \
  -d '{"file_path": "model.yaml"}'
```

`validate`, `calculate` and `audit` also take the model as text, so a client that is not on the same machine does not need a file there. Send `content` instead of `file_path`, and `includes` (a map from each `_includes` `as` name to that file's text) when the model has includes. The answer carries the numbers in `result`; `calculate` with `content` also returns the model with its values filled in as `calculated_content`.

```bash
curl -X POST http://localhost:8080/api/v1/calculate \
  -H "Content-Type: application/json" \
  -d '{"content": "_forge_version: \"5.1.0\"\nsales:\n  amount: [100, 200]\n  tax: \"=amount * 0.1\"\n", "dry_run": true}'
```

Give `file_path` or `content`, not both. Include paths in inline content must be relative and cannot use `..`.

**Response:** an answer is `{"success": true, "request_id": "...", "data": {...}}` with HTTP 200, and `data` says whether the operation worked (`valid`, `calculated`, `audited`, `exported`, `imported`) with the reason in `message`. A model that reads but does not pass is still 200 with `valid: false`. A request its tool fails (a missing file, a model that does not parse or calculate, an export with no model named) is HTTP 422 with `{"success": false, "request_id": "...", "error": "..."}`, `error` being the MCP tool's message, such as `Validation failed: ...`. A body with no `Content-Type` is read as JSON. Numbers have 15 significant digits.

**Each endpoint**, on a model `model.yaml` with `sales.price: 40`, `sales.units: 120` and `sales.revenue: {formula: "=sales.price * sales.units"}`:

`POST /api/v1/validate`: the formulas, the cycles and any value that differs from its formula.

```json
{"file_path": "model.yaml"}
```

```json
{"success": true, "request_id": "c93c5b29-4564-4836-919d-ab5fd463a53b",
 "data": {"valid": true, "file_path": "model.yaml", "message": "Validation successful",
          "result": {"passed": true, "scalars_valid": true, "table_count": 0,
                     "scalar_count": 3, "mismatches": [], "uncalculated": []}}}
```

`POST /api/v1/calculate`: every formula; without `"dry_run": true` the values are written into the file, with no `.bak` (for `content`, returned as `calculated_content`). `"scenario": "name"` applies a scenario's overrides first, including one for a value in an included file, and its results are never written, whatever `dry_run` says (ADR-074): the answer then holds no `calculated_content` and says `Calculated under scenario <name>; nothing was written`.

```json
{"file_path": "model.yaml", "dry_run": true}
```

```json
{"success": true, "request_id": "deae6616-ca91-4ee9-9dd8-f487f8826b4c",
 "data": {"calculated": true, "file_path": "model.yaml", "dry_run": true, "message": "Dry run completed",
          "result": {"tables": {}, "scalars": {"sales.price": 40.0, "sales.revenue": 4800.0, "sales.units": 120.0},
                     "unit_warnings": [], "file_updated": false, "dry_run": true}}}
```

When a formula reads a name that names nothing in the model under `IFERROR`, `IFNA`, `TYPE` or an `IS` function, the answer also has a `warnings` list beside `unit_warnings` (left out when empty), and `forge calculate` and `forge validate` print each as a warning: `=IFERROR(nothing_here, 7)` is 7, as in Excel, where the name is the error `#NAME?` that `IFERROR` replaces, but a misspelt name is no longer a silent 0.

`POST /api/v1/audit`: where one variable's value comes from, down to the inputs (and the included files).

```json
{"file_path": "model.yaml", "variable": "sales.revenue"}
```

```json
{"success": true, "request_id": "f2ce4d6f-b7e5-4b34-8e29-39278e7c6011",
 "data": {"audited": true, "file_path": "model.yaml", "variable": "sales.revenue", "message": "Audit completed",
          "result": {"variable": "sales.revenue", "var_type": "Scalar", "current_value": null,
                     "calculated_value": 4800.0, "formula": "=sales.price * sales.units",
                     "dependencies": [{"name": "sales.price", "dep_type": "Scalar", "formula": null, "value": 40.0, "children": []},
                                      {"name": "sales.units", "dep_type": "Scalar", "formula": null, "value": 120.0, "children": []}],
                     "is_valid": true}}}
```

`POST /api/v1/export`: a model to an Excel workbook. It names files, `yaml_path` and `excel_path`, on the machine that runs Forge. It also takes the model's text as `content` (with `includes`) instead, as the other endpoints do, and with no `excel_path` answers the workbook as base64 in `excel_base64`; a request that names both files is answered as before.

```json
{"yaml_path": "model.yaml", "excel_path": "model.xlsx"}
```

```json
{"success": true, "request_id": "c00d5d55-7cdb-4203-95bc-0d635a3f7c23",
 "data": {"exported": true, "yaml_path": "model.yaml", "excel_path": "model.xlsx", "message": "Export completed"}}
```

`POST /api/v1/import`: a workbook to a model, with the included files its sheets came from written beside it.

```json
{"excel_path": "model.xlsx", "yaml_path": "back.yaml"}
```

```json
{"success": true, "request_id": "15c17987-ab60-4b0f-9afc-1d45ef0c4c0e",
 "data": {"imported": true, "excel_path": "model.xlsx", "yaml_path": "back.yaml", "message": "Import completed"}}
```

**Every other tool** is served at `POST /api/v1/<name>`, its name as its command is (`forge_goal_seek` at `/api/v1/goal-seek`, `forge_decision_tree` at `/api/v1/decision-tree`, [the tool list](MCP.md)). The body is the tool's arguments, the same JSON an MCP client sends, with the model as `file_path` or as `content`; the answer is the tool's JSON in `data`. A tool that fails, or a body that is not its arguments, answers `422` with `{"success": false, "request_id": "...", "error": "..."}` and the tool's message; a body that is not JSON answers `400`. On `examples/starter.yaml`, the price at which `plan.profit` is 0:

```bash
curl -s localhost:8080/api/v1/goal-seek -d '{"file_path": "examples/starter.yaml",
  "target": "plan.profit", "value": 0, "vary": "plan.price"}'
```

```json
{"success": true, "request_id": "8c770130-2765-49b1-b250-f25296dff5cd",
 "data": {"achieved": -0.000060282648064458, "converged": true, "error": 0.000060282648064458,
          "iterations": 31, "solution": 24.9999994976446, "target": "plan.profit",
          "target_value": 0.0, "vary": "plan.price"}}
```

`GET /api/v1/openapi.json` is an OpenAPI 3.1 document of every endpoint, made from the same schemas MCP's `tools/list` gives each tool, so a client or an SDK generator needs nothing else ([ADR-081](architecture/ADR-081-EVERY-TOOL-OVER-REST.md)). The five endpoints above answer in their own shapes (`valid`, `calculated`, ...); the others answer as their tools do.

A model that cannot be read is HTTP 422 with `success: false` and the tool's message in `error`, for example `Validation failed: ...` for a file that is not there. The tests in `src/api/server.rs` (`bagel_over_http`) run each endpoint on `examples/bagel` and assert the numbers the command-line tests assert.

---

## Goal Seek, Break-Even and Sensitivity

Three questions about one input and one result, asked of any model without changing it:

- **Goal seek** (`forge goal-seek`): what must an input be for a result to reach a target? Forge searches by bisection between bounds it chooses, or `--min` and `--max`, until the result is within `--tolerance` (0.0001) of the target.
- **Break-even** (`forge break-even`): goal seek with a target of 0, where a result such as a profit or a margin crosses zero.
- **Sensitivity** (`forge sensitivity`): a result over a range of one input (`--range start,end,step`), or over a grid of two (`--vary2`, `--range2`).

A name can be written without its group (`price_per_dozen` for `assumptions.price_per_dozen`) when only one scalar has it. On the bagel shop ([`examples/bagel`](../examples/bagel/README.md)):

```bash
forge break-even examples/bagel/bagel.yaml --output-var year.profit --vary assumptions.price_per_dozen
# 15.97 a dozen breaks even
forge goal-seek examples/bagel/bagel.yaml --target year.profit --value 60000 --vary assumptions.staff_hours_per_day
# 24.27 staff hours a day give a profit of 60,000
```

The same are the MCP tools `forge_goal_seek`, `forge_break_even` and `forge_sensitivity` ([MCP.md](MCP.md)), and Forge Studio's Analyze tab, whose "Use this value" writes the answer into the model. For an uncertain model, `forge simulate --seek` finds the input that gives a result a chance of passing a threshold ([Seeking a probability](#seeking-a-probability)).

---

## Monte Carlo Simulation (`forge simulate`)

A model gets uncertain inputs as `MC.*` formulas; `forge simulate` samples them thousands of times, calculates the whole model for each sample, and reports each output's spread, the probability of thresholds, and which inputs drive it.

```yaml
_forge_version: "5.1.0"

assumptions:
  units:
    formula: "=MC.PERT(8000, 12000, 20000)"
  price:
    formula: "=MC.Triangular(45, 50, 52)"
  unit_cost:
    formula: "=MC.Normal(30, 3)"
  launch_cost: 150000

result:
  profit:
    formula: "=assumptions.units * (assumptions.price - assumptions.unit_cost) - assumptions.launch_cost"

monte_carlo:
  iterations: 10000
  sampling: latin_hypercube
  seed: 42
  correlations:
    # A lower price sells more units
    - variables: [units, price]
      coefficient: -0.5
  outputs:
    - variable: result.profit
      percentiles: [10, 50, 90]
      thresholds: ["> 0", "> 100000"]

scenarios:
  supplier_deal:
    unit_cost: 27
```

`forge simulate launch.yaml` prints (trimmed):

```text
      result.profit:
         Mean:      89,022.04
         Median:    84,598.81
         ...
            P10: 25,578.50
            P50: 84,598.81
            P90: 159,334.07
         P(result.profit > 0) = 97.22%
         P(result.profit > 100000) = 38.96%
         Drivers (rank correlation with the output):
            -0.694  assumptions.unit_cost
            +0.608  assumptions.units  (correlated -0.5 with assumptions.price)
            -0.044  assumptions.price  (correlated -0.5 with assumptions.units)
```

The price barely drives profit: a higher price brings fewer units (the correlation), and the two effects almost cancel. With `--scenario supplier_deal`, the unit cost is fixed at 27 and the mean profit rises to 127,059, with P(profit > 100,000) at 71%.

### Distributions

| Function | Parameters | Typical use |
|----------|------------|-------------|
| `MC.Normal(mean, std_dev)` | mean, standard deviation | Growth rates, cost variations |
| `MC.Triangular(min, mode, max)` | minimum, most likely, maximum | Three-point estimates |
| `MC.Uniform(min, max)` | minimum, maximum | Anything in a range, equally likely |
| `MC.PERT(min, mode, max)` | minimum, most likely, maximum | Three-point estimates, smoother than triangular |
| `MC.Lognormal(mean, std_dev)` | the mean and standard deviation of the value itself, not of its logarithm as R's `rlnorm` and Excel's `LOGNORM.INV` have them | Prices and values that cannot go negative |
| `MC.Exponential(mean)` | the mean of the value itself, not R's rate: `rexp(n, 0.1)` is `MC.Exponential(10)`; the mean must be above 0, and `--plan` takes it as the plan figure | Waits, times to failure, gaps between events |
| `MC.Discrete({values}, {probabilities})` | two array constants, a row `{0, 0.3}` or a column `{0; 0.3}` | A few specific outcomes: `MC.Discrete({0, 0.3}, {0.9, 0.1})` is 0 nine times in ten and 0.3 the tenth |

`MC.Lognormal(mean, std_dev)` takes the mean and standard deviation of the value itself, not of its logarithm as R's `rlnorm(meanlog, sdlog)` and Excel's `LOGNORM.INV(p, mean, standard_dev)` have them: `MC.Lognormal(100, 50)` draws values whose mean is 100 and whose standard deviation is 50. To convert, work out the two numbers once and type them in (an `MC.` function takes numbers, not formulas):

- From R's or Excel's `μ` and `σ` (of the logarithm): the mean is `EXP(μ + σ^2/2)` and the standard deviation is that times `SQRT(EXP(σ^2) - 1)`. `rlnorm(n, 4.6, 0.47)` is `MC.Lognormal(111.1, 55.24)`, whose median is `EXP(4.6)`, 99.48.
- From a median `m` and a coefficient of variation `v` (the standard deviation over the mean): the mean is `m * SQRT(1 + v^2)` and the standard deviation is that times `v`. A median of 100 that varies by half is `MC.Lognormal(111.8, 55.9)`.

Every argument is a finite number: `inf`, `NaN` and a literal too large for a number (`1E+400`) are refused with the scalar and the argument named, and so is a distribution whose `max - min` or whose draws would overflow (`MC.Normal(0, 1E+308)`).

An `MC.*` formula is a scalar with a formula (`units: {formula: "=MC.PERT(...)"}`); a bare string is an error in a scalar group. It can also be in an included file: the input is then named `@costs.ingredients.flour_per_kg`, and `examples/bagel/costs_risk.yaml` shows the pattern (it reads the certain prices from `costs.yaml` and makes two uncertain). A table column can be one too (`shock: "=MC.Normal(0, 0.06)"`): each row is then drawn on its own, as an input named `years.shock (row 2)`, so a column of yearly shocks is a path rather than one draw repeated, and the rows are independent; `examples/realestate/realestate_flex.yaml` shows it. The plan value of each row is the distribution's mode, mean or midpoint. `forge calculate` cannot evaluate `MC.*` and says to run `forge simulate`, naming each scalar and column. `forge calculate --plan` calculates the model once with each uncertain input at its plan figure, the one `forge simulate` gives each output's value at plan with, after the scenario if there is one, prints those figures and writes nothing: it is how Forge Studio shows an uncertain model on its cards (ADR-076). `forge scenarios`, `compare`, `goal-seek`, `break-even`, `sensitivity`, `tornado`, `audit` and `game` refuse an uncertain model the same way and take `--plan` too (`plan: true` in their MCP tools, REST and forge-wasm), each with every uncertain input at its plan figure: on `examples/bagel/bagel_simulate.yaml`, `forge break-even --output year.profit --vary price_per_dozen --plan` gives `bagel.yaml`'s 15.97. A scenario that sets an uncertain input fixes it at its own number. The MCP `forge_calculate` tool, the REST API and forge-wasm take `plan: true`, and their answer's `at_plan` lists the figures.

### Settings (`monte_carlo:`)

- `iterations` (100 to 1,000,000 in the file, default 10,000; `-n` accepts any count from 1), `sampling` (`latin_hypercube`, the default, spreads each input's samples evenly and gives steadier results for the same count; or `monte_carlo`), and `seed` for the same samples on every run.
- `outputs`: for each output, `variable` (a scalar, or a table column such as `months.profit`, which gives one result per row, printed as a table); `percentiles` (added to P5, P10, P25, P50, P75, P90 and P95, each 0 to 100); `threshold` or `thresholds` (`"> 0"`, `"<= 100000"`; operators `>`, `>=`, `<`, `<=`, `=`); `expected_shortfall` (`[5, 10]`: the mean of the worst 5% and 10% of runs, the lowest results, or the highest when the variable has `better: lower`; the worst ceil(n × p / 100) runs are averaged). An unknown key is an error.
- `correlations`: pairs of inputs and a coefficient between -1 and 1, applied as a Gaussian copula, so each input keeps its own distribution (the rank correlation that results is a little lower, (6/π) asin(ρ/2): 0.58 for 0.6). Coefficients that no set of inputs can have together, such as a with b 0.9, b with c 0.9 and a with c -0.9, or a coefficient of exactly 1 or -1, are refused before anything is drawn, naming the inputs. `examples/vineyard` shows what a correlation changes: the crop and the price at -0.7 cut the chance of a losing season from 33% to 26%, and the mean with it. A name can be the full name or its last part when that is unique, and an input of an included file can be paired with one of the model.

### Seeking a probability

`forge simulate model.yaml --seek "P(year.profit > 0) = 0.8" --vary price_per_dozen --min 14 --max 24` finds the value of one input at which an output meets a threshold with the probability asked for (`= 80%` works too). Every simulation uses the same seed, so the uncertain inputs are drawn the same way for every value tried; the probability then changes in steps, and bisection finds, to a millionth of the range, the value where it first reaches the goal. If the goal is not crossed between `--min` and `--max`, it says what the probability is at each end. On the bagel model (1,000 runs) the answer is a price of 18.354: just above the 800th lowest of the runs' break-even prices, which numpy computes from the same samples (`src/cli/commands/examples.rs` (its `bagel_example` tests)). The MCP `forge_simulate` tool takes `seek`, `vary`, `min` and `max`.

### Results

- For each output, in the order configured: mean, median, standard deviation, minimum, maximum, the percentiles, the probability of each threshold, and the **drivers**: every sampled input that varies, ranked by the size of its Spearman rank correlation with the output. The sign says which way the output moves. A rank correlation measures how consistently an input moves the output, with the other inputs varying too; for how far one input alone moves it, use `forge tornado`.
- **What each figure is**, so that one can be checked in Excel or R: the **standard deviation** is the sample's, dividing by n - 1 (Excel's `STDEV.S`, R's `sd()`; one draw has none). The **percentiles** interpolate between the sorted draws (Excel's `PERCENTILE.INC`, R's `quantile(type = 7)`), P0 and P100 being the minimum and the maximum; a percentile and an expected shortfall are whole numbers. A **threshold's probability** is the share of draws that meet it, strictly (`> 0`) or not (`>= 0`) as written. The **expected shortfall** at p is the mean of the worst p% of draws. The **drivers** are Spearman's rank correlation, with tied draws given the average of their ranks. The workbook's `Output_Samples` holds the first 1,000 draws, so `PERCENTILE.INC` and `STDEV.S` of that column give the printed figures when the run had 1,000 or fewer.
- `--scenario name` applies a scenario's overrides first (the simple `scenarios:` form, `name: {input: value}`). An override of an `MC.*` input fixes that input.
- `-o results.json`, `.yaml` or `.xlsx`; the workbook also holds histograms and the first 1,000 samples of every input and output. The MCP `forge_simulate` tool returns the JSON, and takes `scenario` too.
- A failed iteration stops the simulation with its number and the error; it is never counted as 0.

Checked on `examples/bagel/bagel_simulate.yaml`: the outputs Forge calculates for its own input samples match a numpy re-implementation of the model to 1e-10, and the threshold probabilities and drivers match numpy and `scipy.stats.spearmanr` on those samples (`src/cli/commands/examples.rs` (its `bagel_example` tests)).

Each iteration recalculates the model with the sampled values, including its included files; the formulas are parsed and ordered once for the whole simulation. The 12-month bagel model takes about 0.11 ms an iteration: 5,000 runs in about half a second, 100,000 in about 12 seconds.

### Choosing between options (`decision:`, format 5.7.0, ADR-083)

A model can declare one choice, and `forge simulate` says which option is best, what knowing every uncertain input first would be worth (the expected value of perfect information, EVPI) and what knowing each input alone is worth.

```yaml
_forge_version: "5.7.0"
decision:
  maximize: decide.ahead         # or minimize:, a scalar the model gives
  options:
    tfsa: {}                     # the file as written
    mortgage:
      description: Pay the 300 a month on the mortgage
      scalars: {decide.in_tfsa: 0}
```

- **The objective** is one scalar, named as `forge calculate` prints it, and its mean is what the best option maximizes (or minimizes). **The options** are named, two to twenty, each with the inputs it sets in `scalars:`. An option sets plain values only, never an uncertain input: a choice is not knowledge. An option is not a scenario, which is a state of the world with a probability.
- **Every option is calculated on the simulation's own draws,** after `--scenario` when one is given, so the options are compared on the same futures. It costs one calculation per option per draw, beyond the simulation.
- **The report** gives each option's mean and the share of runs it is best in; the best choice, and whether the simulation can tell it from the runner-up (it cannot when the difference is under three standard errors); the EVPI; and each uncertain input's value, largest first. The input values and the EVPI are printed as "about": an input's value is estimated by choosing on half of a group of draws and scoring on the other half, and a value under three standard errors is printed as the most it may be worth, "under about 512, which 5,000 runs cannot tell from 0" (the estimate, floored at 0, plus three standard errors; `under` in the JSON). An input the objective does not read, and one that never changes the choice, is worth 0 and is listed with that reason; an uncertain column is listed as not valued. Below 5,000 runs the values lean low, and the report says so.
- **The same figures** are `decision` in the `-o` JSON or YAML, in `forge_simulate` and `POST /api/v1/simulate` (each unless sent `decision: false`) and on Forge Studio's simulate card. `--draws <file.csv>` writes one row per draw, each uncertain input then the objective under each option, for a check of the arithmetic elsewhere.
- **Before 5.7.0**, a `decision:` with `maximize:` or `minimize:` and `options:` is refused with the format that has it, and a top-level group named `decision` is a group, as it was. `forge upgrade --to 5.7.0` refuses a file with such a group.

[`examples/questions/mortgage_or_tfsa_decision.yaml`](../examples/questions/mortgage_or_tfsa_decision.yaml) is read line by line in [the guide's page on what it is worth to find out](guide/what-it-is-worth-to-find-out.md), with [`examples/questions/food_truck_decision.yaml`](../examples/questions/food_truck_decision.yaml) for a model of two uncertain inputs, the one worth knowing first and the one worth 0.

---

## Scenario Analysis

Evaluate discrete, mutually exclusive futures with probability-weighted outcomes.

### Overview

Scenario Analysis models strategic decision-making through distinct future states (base/bull/bear cases) with assigned probabilities. Unlike Monte Carlo's continuous distributions, scenarios represent categorical outcomes with clear business narratives.

**Why Scenario Analysis for FP&A:**

- Board-friendly presentation format with clear storylines
- Models mutually exclusive strategic futures
- Runs under Monte Carlo too: `forge simulate --scenario`
- Simpler than full distributions when outcomes are categorical
- Calculates probability-weighted expected values

**Key Features:**

- Define as many scenarios as the question has, each with a probability between 0 and 1; the probabilities of those weighed must sum to 1
- Keep choices beside them: a scenario without a probability is left out of the weighting, named in the output, and compared with `forge compare`
- Override any scalar variable per scenario
- Calculate expected values across all scenarios
- Full integration with existing Forge models

### Configuration

```yaml
scenarios:
  base_case:
    probability: 0.50
    description: "Market grows 5%, we maintain share"
    scalars:
      revenue_growth: 0.05
      market_share: 0.20

  bull_case:
    probability: 0.30
    description: "Competitor exits, we gain market share"
    scalars:
      revenue_growth: 0.15
      market_share: 0.35

  bear_case:
    probability: 0.20
    description: "Recession, market contracts"
    scalars:
      revenue_growth: -0.10
      market_share: 0.15
```

### Scenarios and Monte Carlo

A scenario's overrides are numbers. To see a scenario's spread, give the uncertain inputs `MC.*` formulas and run `forge simulate --scenario name` (see Monte Carlo Simulation above).

### Naming what a scenario changes

A key under `scalars:` can be a bare name (`growth`, when exactly one group has a `growth`), a full name (`assumptions.growth`), or a value from an included file (`"@costs.prices.flour"`, quoted because YAML keys cannot start with `@`). The included file is then calculated with the new value, so formulas that read it change too. A name that matches nothing is an error that suggests the closest scalar; it used to be ignored, which gave the base numbers under the scenario's name.

### Stating what a scenario gives (`expect:`, format 5.6.0, ADR-074)

A model can say what it should give, for the file as written and for each scenario, and `forge validate` checks it. `value:` beside a formula is the result `forge calculate` last stored, so `validate` asks whether the file is up to date. `expect:` is written by a person and never by Forge, so `validate` asks whether the model still gives what was checked somewhere else: by hand, in a spreadsheet, with another library.

```yaml
_forge_version: "5.6.0"
c: 0

expect:                          # the file as written
  kinship.stag_share: =3/4
  kinship.crossover_c: 1

scenarios:
  c3:
    scalars: {c: 1.5}
    expect: {kinship.stag_share: =3/8, kinship.coop_wins: 1}
```

- **A name** is any scalar the calculation gives, named as `forge calculate` prints it: an input, a formula, or a game's result (`stag_hunt.equilibrium_3.me.stag`). A bare name is found as a scenario's override is. A name the model does not give is a difference, not a pass.
- **A value** is a number, or a formula over numbers only (`=2/11`, `=-19/15`). A formula that reads a name is refused: an expectation is stated, not worked out by the model.
- **The tolerance** is 10⁻⁶ × max(1, |expected|): absolute below 1, relative above. `value:` keeps its 0.0001.
- **`forge validate`** calculates the file and each scenario that has an `expect:`, and lists every result that differs, with the scenario, the name and both numbers: `❌ 1 of 11 expected results differ (the file as written and 4 scenarios)`, then `scenario c1`, `kinship.stag_share`, `Expected: 0.555556 (=5/9)`, `Forge: 0.625`. A scenario that does not calculate fails it, named. A scenario without an `expect:` is not calculated. The MCP tool `forge_validate`, `POST /api/v1/validate` and Forge Studio give the same report as data (`expectation_differences`), and `forge_calculate` gives the expectations of the run it calculates (`expectations`). Studio shows each one on its card, under the scenario applied, and keeps an edit that moves a result away from it.
- **`forge calculate --scenario` writes nothing.** It wrote the scenario's results into the file's own `value:`s, which `validate` then reported as out of date; under a scenario it now prints the results and says why it wrote none. `expect:` is never written by Forge: an expectation Forge rewrote would follow a bug.
- **Before 5.6.0**, a scenario's `expect:` is refused with the format that has it, and a top-level group named `expect` is a group, as it was. `forge upgrade --to 5.6.0` refuses a file with such a group, so that nothing reads differently.

[`examples/games/stag-hunt.yaml`](../examples/games/stag-hunt.yaml) states its mixed equilibrium, (3 − c) / 4, at each cost, and where the population ends, all worked out by hand.

### CLI Usage

```bash
# Run scenario analysis
forge scenarios revenue_model.yaml --output results.yaml

# Show one scenario (the expected values still cover all of them)
forge scenarios revenue_model.yaml --scenario bull_case

# Calculate the whole model under one scenario (nothing is written)
forge calculate revenue_model.yaml --scenario bull_case

# Print only some results (a scalar, a group, a table or one of its columns); `forge scenarios` takes it too
forge calculate examples/mortgage/mortgage.yaml --dry-run --only terms.payment

# Check what the file and each scenario state they should give (expect:)
forge validate revenue_model.yaml
```

### Output

For each scenario: its probability, its description, every scalar's value (`scalars`) and the calculated ones (`outputs`, the scalars that have a formula). Across scenarios: the probability-weighted `expected_values`, and for each output its `ranges` (lowest and highest) and `probability_positive` (the total probability of the scenarios where it is above zero). The MCP `forge_scenarios` tool returns the same fields as JSON.

## Budget vs Actual (`forge variance`)

`forge variance budget.yaml actual.yaml` calculates both models and compares every scalar they share: the actual, the budget, the difference, and the difference as a percentage of the size of the budget (so a result that got worse is negative even when the budget is negative, such as a planned loss).

Whether a difference is good depends on the scalar. Forge decides it in this order:

1. A `better:` field on the scalar, in either file: `better: lower` for costs, hours, churn; `better: higher` for revenue, profit, customers.
2. A group that says it: everything under a group named `expenses`, `costs`, `spending`, `opex`, `capex` or `outflows` (at any level, also as a word of a group name, as in `fixed_costs.rent`) is better lower. Under `income`, `revenue`, `sales`, `earnings` or `inflows`, a salary, wage or interest is better higher: a household earns them, where a business pays them.
3. A word in the scalar's last name segment that clearly means a cost (`cost`, `cogs`, `expense`, `opex`, `rent`, `wage`, `salary`, `payroll`, `labour`, `fee`, `tax`, `interest`, `depreciation`, `spend`, `debt`) or a result (`revenue`, `sales`, `profit`, `income`, `margin`, `ebit`, `ebitda`, `npv`, `irr`). So `income.tax` is better lower.
4. Otherwise the group of step 2, if any: `income.side_work` is better higher.
5. Otherwise the direction is unknown: the variance is reported with `is_favorable: null` and status "No direction", never guessed.

```yaml
assumptions:
  staff_hours_per_day:
    value: 34
    better: lower
```

A value exactly on budget is "On target" and is not counted as favorable. A scalar that is missing, or empty, in one of the two files is listed under `not_compared` rather than compared with 0. `--threshold` (default 10) marks variances whose percentage is at least that large. The percentage is `n/m` (not meaningful, as finance reports write it) when the budget is zero or the budget and the actual are on opposite sides of zero: a profit of 786 that became a loss of 28,314 is 29,100 worse, not "-3,700%". Such a change is always an alert, since it is larger than any share of the budget; read the variance. JSON, YAML and the MCP tool keep the computed `variance_pct` and add `pct_meaningful: false`; the Excel report writes `n/m` in the cell. `-o report.xlsx` or `-o report.yaml` writes the table. The MCP `forge_variance` tool returns the same fields, with `better` on each entry.

`examples/bagel/bagel.yaml` (the plan) and `examples/bagel/actual.yaml` (what happened) are a worked pair.

### Forge's own functions in a cell

`forge variance` uses these rules, and a formula can call them too. Each row below is run by `validation/repo` (`own_functions_page.rs`), so the page fails when a rule changes.

- `VARIANCE(actual, budget)` is `actual - budget`.
- `VARIANCE_PCT(actual, budget)` divides by the size of the budget, `|budget|`, so a result that got worse is negative even when the budget is a loss; a budget of 0 is an error.
- `VARIANCE_STATUS(actual, budget, [threshold, "cost" or "revenue"])` is 1 (favorable), 0 (on target) or -1 (unfavorable). It is on target when the variance as a share of `|budget|` is within the threshold: 1% (0.01) when none is given, so 101 against a budget of 100 is 0, not a miss. A number as the third argument is the threshold as a fraction (0.1 is 10%). `"cost"` flips the direction (under budget is favorable) and keeps the 1% band; `"revenue"`, in any case, is the default written out (over budget is favorable). `TRUE` is read as the threshold 1 and `"0.5"` as 0.5; any other text is `#VALUE!`, naming the three. A budget of 0 gives the sign of the actual.
- `BREAKEVEN_UNITS(fixed_costs, price, variable_cost)` is an error unless the price is above the variable cost.
- `BREAKEVEN_REVENUE(fixed_costs, margin)` is an error unless the margin is above 0 and at most 1.

| Formula | Result |
| --- | --- |
| `=VARIANCE(110, 100)` | 10 |
| `=VARIANCE_PCT(110, 100)` | 0.1 |
| `=VARIANCE_PCT(-80, -100)` | 0.2 |
| `=VARIANCE_PCT(5, 0)` | error |
| `=VARIANCE_STATUS(101, 100)` | 0 |
| `=VARIANCE_STATUS(99, 100)` | 0 |
| `=VARIANCE_STATUS(101.01, 100)` | 1 |
| `=VARIANCE_STATUS(98.9, 100)` | -1 |
| `=VARIANCE_STATUS(100.5, 100, "cost")` | 0 |
| `=VARIANCE_STATUS(95, 100, "cost")` | 1 |
| `=VARIANCE_STATUS(105, 100, "cost")` | -1 |
| `=VARIANCE_STATUS(90, 100, "revenue")` | -1 |
| `=VARIANCE_STATUS(110, 100, "revenue")` | 1 |
| `=VARIANCE_STATUS(160, 100, TRUE)` | 0 |
| `=VARIANCE_STATUS(160, 100, "0.5")` | 1 |
| `=VARIANCE_STATUS(105, 100, "other")` | error |
| `=VARIANCE_STATUS(105, 100, 0.1)` | 0 |
| `=VARIANCE_STATUS(112, 100, 0.1)` | 1 |
| `=VARIANCE_STATUS(5, 0)` | 1 |
| `=VARIANCE_STATUS(-5, 0)` | -1 |
| `=VARIANCE_STATUS(0, 0)` | 0 |
| `=BREAKEVEN_UNITS(10000, 50, 30)` | 500 |
| `=BREAKEVEN_UNITS(10000, 30, 30)` | error |
| `=BREAKEVEN_REVENUE(10000, 0.4)` | 25000 |
| `=BREAKEVEN_REVENUE(10000, 0)` | error |
| `=BREAKEVEN_REVENUE(10000, 1.5)` | error |
| `=BREAKEVEN_REVENUE(10000, 1)` | 10000 |

---

## Decision Trees

Sequential decision modeling with backward induction and optimal path finding.

### Overview

Decision Trees model sequential decisions and chance events as a tree structure. The engine uses backward induction to calculate expected values at each node and identifies the optimal decision path.

**Why Decision Trees for FP&A:**

- Model sequential decisions (decide → learn → decide again)
- Find optimal decision paths automatically
- Quantify value of information and flexibility
- Clear visualization of decision logic
- Support multi-stage investment decisions

**Key Features:**

- Three node types: Decision (you control), Chance (uncertainty), Terminal (endpoints)
- Backward induction algorithm (roll back from leaves)
- Automatic optimal path identification
- Branch costs and probabilities
- DAG validation (no cycles allowed)

### Tree Structure

**Node Types:**

| Type | Description | Branches |
|------|-------------|----------|
| Decision | Choice point under your control | Choose branch with highest EV |
| Chance | Uncertain outcome | Weighted by probabilities (must sum to 1.0) |
| Terminal | End state with value | No further branches |

### Configuration

```yaml
_forge_version: "5.1.0"

decision_tree:
  name: "R&D Investment Decision"

  root:
    type: decision
    name: "Invest in R&D?"
    branches:
      invest:
        cost: 2000000        # $2M upfront investment
        next: tech_outcome
      dont_invest:
        value: 0             # Terminal: do nothing

  nodes:
    tech_outcome:
      type: chance
      name: "Technology works?"
      branches:
        success:
          probability: 0.60
          next: commercialize
        failure:
          probability: 0.40
          value: -2000000    # Lost the $2M investment

    commercialize:
      type: decision
      name: "How to commercialize?"
      branches:
        license:
          value: 5000000     # License IP for $5M
        manufacture:
          cost: 3000000      # Build factory for $3M
          value: 8000000     # Then earn $8M
```

### CLI Usage

```bash
# Analyze decision tree
forge decision-tree investment.yaml --output analysis.yaml

# Visualize tree (generates graphviz DOT format)
forge decision-tree investment.yaml --visualize tree.dot
```

### Output Format

```yaml
decision_tree_results:
  root_expected_value: 200000    # $0.2M - optimal decision value

  decision_policy:
    root: "invest"               # Optimal: Invest in R&D
    commercialize: "license"     # If successful, license (not manufacture)

  node_results:
    commercialize:
      type: decision
      expected_value: 5000000    # max($5M license, $8M-$3M manufacture) = $5M
      optimal_choice: "license"

    tech_outcome:
      type: chance
      expected_value: 2200000    # 0.6*$5M + 0.4*(-$2M) = $2.2M

    root:
      type: decision
      expected_value: 200000     # max($2.2M - $2M invest, $0 don't) = $0.2M
      optimal_choice: "invest"
```

**Interpretation:**

- Expected value of investing: $0.2M (positive, should proceed)
- Optimal strategy: Invest $2M, then license if successful
- Manufacturing is suboptimal due to $3M additional cost
- Value of R&D program: $200K after accounting for failure risk

---

## Real Options

Value managerial flexibility using financial options theory.

### Overview

Real Options Analysis values the flexibility to make future decisions (defer, expand, contract, abandon, switch, stage). Based on Black-Scholes and binomial tree methods, it quantifies the value of strategic optionality.

**Why Real Options for FP&A:**

- Traditional NPV assumes you're locked in - Real Options values flexibility
- Quantifies value of waiting for uncertainty to resolve
- Models staged investments and reversible decisions
- Captures upside from expansion options
- Values downside protection from abandonment rights

**Key Features:**

- Six option types: Defer, Expand, Contract, Abandon, Switch and Compound (ADR-096), each with the inputs named below
- Two valuation methods: Black-Scholes and a binomial tree. `method: monte_carlo` is accepted but is not a simulation yet: it values each option on a binomial tree of 200 steps, and `monte_carlo_iterations` is refused, saying why, as it changes nothing
- Models volatility and time value explicitly
- Supports American and European exercise styles
- Integrates with Monte Carlo uncertainty

### Option Types

| Option | Description | Example | Value Driver |
|--------|-------------|---------|--------------|
| Defer | Wait before investing | Wait 2 years for market clarity | Uncertainty resolution |
| Expand | Scale up if successful | Build Phase 2 after Phase 1 | Upside capture |
| Contract | Scale down if weak | Reduce capacity in downturn | Downside protection |
| Abandon | Exit and recover salvage | Sell assets if project fails | Loss limitation |
| Switch | Run the project in another mode | Change a plant's fuel, and back | Choosing the better mode |
| Compound | Invest in stages | A pilot, then the plant | Losing only the pilot if it disappoints |

Each kind needs its own inputs, named in the option:

| Option | Inputs it needs |
|--------|-----------------|
| Defer | `exercise_cost`, the cost to invest, and `max_deferral`, the years it can wait (0 to invest now) |
| Expand | `exercise_cost`, the cost to expand, and `expansion_factor`, 1 or more (1.5 when left out) |
| Contract | `exercise_cost`, what contracting saves, and `contraction_factor`, the share kept, 0 to 1 (0.5 when left out) |
| Abandon | `salvage_value` |
| Switch | `switch_to`, the other mode (its `current_value`, `volatility`, `correlation` with the underlying and `dividend_yield`, 0 when left out); `exercise_cost`, the cost to switch; and `switch_back_cost`, the cost to switch back (without it the switch is once and for all) |
| Compound | `stages`, two or more `{cost, at}`: each stage's cost and the latest year it can start, rising to at most `time_horizon`; the last one buys the project |

An input an option needs that is left out, an amount or a wait below 0, a factor outside its bounds and two options of one name are refused, naming the option and the field. The binomial tree is Cox-Ross-Rubinstein's, with `binomial_steps` steps (100 when left out), centred on the forward where its probability would leave 0 to 1.

### Configuration

```yaml
_forge_version: "5.1.0"

real_options:
  name: "Factory Investment"
  method: binomial              # or 'black_scholes', 'monte_carlo'
  binomial_steps: 100           # Granularity for binomial tree

  # Underlying asset (the project without flexibility)
  underlying:
    current_value: 10000000     # $10M PV of expected cash flows
    volatility: 0.30            # 30% annual volatility
    risk_free_rate: 0.05        # 5% risk-free rate
    time_horizon: 3.0           # 3-year decision window
    dividend_yield: 0.02        # 2% continuous cash yield

  # Options to value
  options:
    - type: defer
      name: "Wait up to 2 years before building"
      max_deferral: 2.0         # Can wait up to 2 years
      exercise_cost: 8000000    # $8M to build if we proceed

    - type: expand
      name: "Double capacity if demand exceeds forecast"
      expansion_factor: 2.0     # 2x scale-up
      exercise_cost: 12000000   # $12M to expand

    - type: abandon
      name: "Sell assets if project fails"
      salvage_value: 3000000    # $3M salvage value

    - type: contract
      name: "Halve capacity if demand is weak"
      contraction_factor: 0.5   # keep half
      exercise_cost: 2000000    # $2M saved by contracting
```

### Valuation Methods

**Black-Scholes** (Closed-form, fastest):

- European options only (exercise at expiration)
- Continuous distributions
- Best for: Simple defer/abandon options

**Binomial Tree** (Default, flexible):

- American options (early exercise allowed)
- Path-dependent payoffs
- Best for: Most real options

**Monte Carlo** (accepted, not a simulation yet):

- Values each option on a binomial tree of 200 steps
- `monte_carlo_iterations` is refused, as it changes nothing

### CLI Usage

```bash
# Value real options
forge real-options factory.yaml --output valuation.yaml

# Show the traditional NPV line even when it is not set
forge real-options factory.yaml --compare-npv

# One option only
forge real-options factory.yaml --option "Double capacity if demand high"
```

### Results

For `examples/real-options.yaml` ($12M project, $10M to build, so `traditional_npv: 2000000`):

| Option | Option value | Project value with it |
|--------|--------------|-----------------------|
| Wait up to 2 years before building (defer) | $3.25M | $3.25M (waiting already includes building now) |
| Double capacity if demand high (expand) | $7.12M | $9.12M ($2M NPV + $7.12M) |
| Sell assets for salvage value (abandon) | $0.002M | $2.00M ($2M NPV + $0.002M) |

Best option: expand, project value $9.12M. Decision: `ACCEPT (with Double capacity if demand high)`. `-o results.yaml` writes the same result as YAML (`traditional_npv`, each option's `value` and `project_value`, `best_option`, `project_value_with_options`, `decision`).

How the project value is worked out:

- **Defer** already includes investing today as one choice, so the project value with it is the option value. Adding the NPV would count it twice.
- **Expand, abandon, contract** are held on top of a project you build now, so the project value is `traditional_npv` + option value.
- The options overlap (you cannot both wait and expand a factory you have built), so Forge compares them and reports the best one. It never adds them up.
- Without `traditional_npv` in `real_options`, Forge still values every option but leaves the decision open.

The "exercise when" lines are rules of thumb, not the optimal exercise boundary from the tree. An abandon's is the salvage value itself: an option to sell is exercised only below what the sale brings. An expand's is where the added share of the project is worth its cost, cost / (factor - 1), and a contract's where the share given up is worth what it saves, savings / (1 - factor).

---

## Tornado Diagrams

One-way sensitivity analysis with visual ranking of input impact.

### Overview

Tornado Diagrams identify which input variables have the biggest impact on an output. Each input is moved to its low and then its high value while every other input keeps the model's own value, and the inputs are listed by how far that moves the output, largest first: a "tornado" shape.

**Why Tornado Diagrams for FP&A:**

- Prioritize which assumptions to refine
- Executive-friendly visualization of key drivers
- Validate models (unexpected sensitivities indicate errors)
- Focus due diligence on high-impact variables
- Support "what matters most" conversations

**Key Features:**

- One-way sensitivity (vary one input at a time)
- Automatic ranking by impact magnitude
- Low/high range testing for each input
- A bar chart printed in the terminal
- Integration with existing Forge models

### Configuration

From [`examples/tornado.yaml`](../examples/tornado.yaml):

```yaml
_forge_version: "5.1.0"

tornado:
  output: valuation.npv         # the variable to analyze

  inputs:                       # each low must be below its high
    - name: revenue_growth
      low: 0.05
      high: 0.20

    - name: operating_margin
      low: 0.15
      high: 0.30

    - name: discount_rate
      low: 0.08
      high: 0.15

    - name: tax_rate
      low: 0.20
      high: 0.35

    - name: initial_investment
      low: 800000
      high: 1500000
```

The base case, the middle of the tornado, is the model's own value of each input (here `assumptions.revenue_growth: 0.10` and the rest), not the midpoint of its range.

### CLI Usage

```bash
# Print the tornado diagram
forge tornado tornado.yaml

# Analyze another output than the section's
forge tornado tornado.yaml --output-var valuation.npv

# Write the results to a YAML file
forge tornado tornado.yaml --output sensitivity.yaml
```

### Output

`forge tornado examples/tornado.yaml` prints:

```text
📊 Tornado Diagram:
   Base value: -625,000.00

   assumptions.initial_investment |██████████████████████████████| swing 700,000.00  (output -425,000.00 at low, -1,125,000.00 at high)
   assumptions.operating_margin   |████████████                  | swing 281,250.00  (output -718,750.00 at low, -437,500.00 at high)
   assumptions.revenue_growth     |███████                       | swing 163,686.79  (output -673,140.94 at low, -509,454.15 at high)
   assumptions.tax_rate           |███                           | swing 75,000.00  (output -600,000.00 at low, -675,000.00 at high)
   assumptions.discount_rate      |██                            | swing 67,523.31  (output -603,645.07 at low, -671,168.37 at high)
```

The printed swing is the size of the whole range between the output at the input's low and at its high (700,000 from -425,000 to -1,125,000), not half of it. With `--output`, the file holds `output`, `base_value`, and for each input (`bars`, largest first) `input_name`, `input_low`, `input_high`, `output_at_low`, `output_at_high`, `swing` (high less low, so negative when a higher input lowers the output) and `abs_swing`; then `total_variance`, the sum of the `abs_swing`s.

**Interpretation:**

- The investment alone moves NPV by 700,000, more than the next two together
- Focus estimating effort on the investment and the operating margin
- Tax rate and discount rate have the least impact over these ranges
- A swing depends on the range given: a wider range for an input gives a longer bar

---

## Elasticity

Which input matters most per 1% of it, with no range to choose.

`forge elasticity <file> --output-var <output>` takes each scalar with a value and no formula that the output reads, and calculates the output 1% above and 1% below it, the others at the file's values. The elasticity is the percent the output moves for 1% more of the input, (Y(1.01 x) - Y(0.99 x)) / (0.02 Y): it has no unit, so inputs in dollars, units and rates share one ranking, largest size first. An input at 0, a date, or an output at 0 has none: its row says so and is listed last. A model with `MC.*` inputs needs `--plan`; `--format json` gives the same as JSON. It is also the MCP tool `forge_elasticity` and `POST /api/v1/elasticity`.

It answers a different question from `forge tornado`: the tornado moves each input over a range you write and says how far the output swings, so a wider range gives a longer bar; elasticity says how sensitive the output is to a proportional change, whatever the range. Lesson 4 runs it on the bagel shop: [the elasticity](guide/04-what-if.md#elasticity-which-input-matters-per-1).

---

## Bootstrap Resampling

Non-parametric confidence intervals from historical data.

### Overview

Bootstrap Resampling generates confidence intervals by resampling from historical data with replacement. Unlike Monte Carlo (which assumes distributions), Bootstrap is non-parametric - it lets the data speak for itself.

**Why Bootstrap for FP&A:**

- No distribution assumptions required
- Works with complex, non-normal data
- Handles multimodal or fat-tailed distributions
- Validates parametric model results
- Robust to outliers and skewness

**Key Features:**

- Resamples historical data with replacement
- Computes any statistic (mean, median, percentiles, etc.)
- Generates confidence intervals
- Needs at least 2 observations (more make a better interval: the example has 30)
- Reproducible with the `seed`

### Configuration

```yaml
_forge_version: "5.1.0"

bootstrap:
  iterations: 10000             # Number of bootstrap samples
  seed: 12345                   # For reproducibility
  confidence_levels: [0.90, 0.95, 0.99]
  statistic: mean               # or 'median', 'std', 'var', 'min', 'max', 'percentile'
  method: percentile            # the interval: percentile (default), basic or bca

  # Historical data to resample from
  data: [
    0.05, -0.02, 0.08, 0.03, -0.05,
    0.12, 0.01, -0.01, 0.06, 0.04,
    0.09, 0.02, -0.03, 0.07, 0.05,
    0.11, 0.03, 0.01, 0.08, -0.02,
    0.06, 0.04, 0.09, 0.02, 0.07,
    0.05, -0.01, 0.10, 0.03, 0.06
  ]
```

### Supported Statistics

| Statistic | Description | Use Case |
|-----------|-------------|----------|
| mean | Sample average | Expected value estimation |
| median | 50th percentile | Robust central tendency |
| std | Standard deviation | Volatility estimation |
| var | Variance | Risk quantification |
| percentile | Custom percentile | Tail risk analysis |
| min | Minimum value | Worst-case scenarios |
| max | Maximum value | Best-case scenarios |

### Example: Revenue Growth Bootstrap

```yaml
_forge_version: "5.1.0"

# Historical quarterly revenue growth rates (last 7.5 years)
bootstrap:
  iterations: 10000
  seed: 42
  statistic: mean
  confidence_levels: [0.90, 0.95, 0.99]

  # 30 quarters of historical growth
  data: [
    0.05, -0.02, 0.08, 0.03, -0.05,
    0.12, 0.01, -0.01, 0.06, 0.04,
    0.09, 0.02, -0.03, 0.07, 0.05,
    0.11, 0.03, 0.01, 0.08, -0.02,
    0.06, 0.04, 0.09, 0.02, 0.07,
    0.05, -0.01, 0.10, 0.03, 0.06
  ]
```

`bootstrap:` is read by `forge bootstrap` alone. A formula cannot read its result: write the figure it gives (the mean, an interval's limit) into an input of the forecast.

### CLI Usage

```bash
# Run the analysis, and write the full result
forge bootstrap historical.yaml -o results.yaml

# Override the iterations, the seed or the confidence levels
forge bootstrap historical.yaml -n 50000 --seed 7 --confidence 0.80,0.95
```

`forge bootstrap --help` lists the options and the YAML keys, `percentile_value:` for `statistic: percentile` included. The statistic is set in the model (`statistic:`), not by a flag.

### Output Format

`-o results.yaml` writes the keys below (the example's model, seed 42). `distribution:` holds the 10,000 statistics, one per iteration, and is left out here.

```yaml
original_estimate: 0.041        # the statistic of the data
bootstrap_mean: 0.0410501       # mean of the bootstrap statistics
bootstrap_std_error: 0.007759   # their standard deviation
bias: 0.0000501                 # bootstrap_mean less original_estimate
method: percentile
confidence_intervals:
- level: 0.9
  lower: 0.0283333
  upper: 0.054
- level: 0.95
  lower: 0.0256667
  upper: 0.056
- level: 0.99
  lower: 0.0213333
  upper: 0.061
iterations: 10000
statistic: mean
sample_size: 30
confidence_levels:
- 0.9
- 0.95
- 0.99
seed: 42
```

**Interpretation:**

- Historical average growth: 4.1% per quarter
- 95% confidence interval: [2.6%, 5.6%]
- No distribution assumptions required
- Bootstrap standard error: 0.78% (precision of the mean estimate)

---

## Bayesian Networks

Probabilistic graphical models with variable elimination inference.

### Overview

Bayesian Networks model probabilistic dependencies between variables as a directed acyclic graph (DAG). Each node represents a variable; edges represent causal relationships. The engine performs exact inference using variable elimination.

**Why Bayesian Networks for FP&A:**

- Model causal relationships between business drivers
- Update beliefs as evidence arrives
- Diagnose root causes of outcomes
- Answer "what if we observe X?" questions
- Quantify how failures cascade through the system

**Key Features:**

- Define discrete and continuous nodes
- Conditional probability tables (CPTs)
- Parent-child relationships (must be DAG)
- Variable elimination inference algorithm
- Evidence propagation and belief updating

### Network Structure

**Node Types:**

| Type | Description | Requires |
|------|-------------|----------|
| Discrete | Finite states with probabilities | States, prior or CPT |
| Continuous | Gaussian distribution | Mean, standard deviation |

**Root nodes** (no parents): Require prior probabilities
**Child nodes** (have parents): Require conditional probability tables (CPTs)

### Configuration

A child's CPT has one row per state of its parent. A node can have several parents; then each row is named by one state of each parent, in the order of `parents`, separated by commas (`yes, off`), and every combination of parent states needs a row. Forge rejects a missing, duplicated or misnamed row instead of giving wrong numbers. The same network is in `examples/bayesian.yaml`.

```yaml
_forge_version: "5.1.0"

bayesian_network:
  name: "Credit Risk Assessment"

  nodes:
    economic_conditions:            # root: has a prior
      type: discrete
      states: ["good", "neutral", "bad"]
      prior: [0.30, 0.50, 0.20]

    company_revenue:                # child: one CPT row per economic condition
      type: discrete
      states: ["high", "medium", "low"]
      parents: ["economic_conditions"]
      cpt:
        good:    [0.60, 0.30, 0.10]
        neutral: [0.30, 0.50, 0.20]
        bad:     [0.10, 0.30, 0.60]

    default_probability:
      type: discrete
      states: ["low", "medium", "high"]
      parents: ["company_revenue"]
      cpt:
        high:   [0.85, 0.12, 0.03]
        medium: [0.40, 0.45, 0.15]
        low:    [0.10, 0.30, 0.60]
```

### Inference Queries

`forge bayesian` asks the network what the command line asks. The file can also name queries of its own, whose answers are scalars of the model (see [A network that reads and feeds the model](#a-network-that-reads-and-feeds-the-model)).

```bash
# Probabilities for every node
forge bayesian examples/bayesian.yaml

# One node, no evidence
forge bayesian examples/bayesian.yaml --query default_probability

# One node given evidence (repeat -e for more than one)
forge bayesian examples/bayesian.yaml -q default_probability -e economic_conditions=bad

# Backwards: given a high default risk, how likely is each economy?
forge bayesian examples/bayesian.yaml -q economic_conditions -e default_probability=high

# Save the results
forge bayesian examples/bayesian.yaml -o inference.yaml
```

### Results for this network

| Query | Result |
|-------|--------|
| `default_probability` | low 48.25%, medium 29.70%, high 22.05% |
| `default_probability` given `economic_conditions=bad` | low 26.50%, medium 32.70%, high 40.80% |
| `economic_conditions` given `default_probability=high` | good 16.73%, neutral 46.26%, bad 37.01% |

These match a hand enumeration of the joint distribution. A bad economy is 20% likely beforehand; seeing a high default risk raises it to 37%.

### A network that reads and feeds the model

A network is part of the model (ADR-074). Three things make it so:

- **A probability can be a formula over the model's scalars.** Any entry of a `prior` or a `cpt` row is a number or a formula (`"=outlook.p_bad"`). The formulas are worked out after the scalars they read, under the scenario applied. Each row must then still add up to 1, with every entry from 0 to 1. Otherwise the calculation fails, naming the node (and, in `forge validate` or `forge bayesian --scenario`, the scenario). Text that is not a formula is refused when the file is read.
- **`forge bayesian --scenario <name>`** works the network out under a scenario's overrides. The MCP tool `forge_bayesian` and forge-wasm's `bayesian` take `scenario` too.
- **Named queries give posteriors as scalars.** Each query under `queries` names a `node` and, optionally, `evidence` (a state of each node known). It gives `bayesian_network.<query>.<state>` for each state of the node, which formulas, `expect:`, `forge simulate` outputs and `forge tornado` read like any scalar. The network is calculated as a game is: after the cells its formulas read, before the formulas that read its results. A network that reads its own results is a cycle, and is refused. Queries are checked when the file is read: a node or state that does not exist is named, with the query.

`examples/expected_loss.yaml` feeds a probability of default given the economy into an expected loss:

```yaml
_forge_version: "5.6.0"
outlook: {p_bad: 0.2, p_neutral: 0.5}
loan: {exposure: 1000000, recovery: 0.4}

bayesian_network:
  nodes:
    economy:
      states: [good, neutral, bad]
      prior: ["=1 - outlook.p_neutral - outlook.p_bad", "=outlook.p_neutral", "=outlook.p_bad"]
    revenue: {states: [high, medium, low], parents: [economy], cpt: {...}}
    default: {states: ["no", "yes"], parents: [revenue], cpt: {...}}
  queries:
    any_year: {node: default}
    bad_year: {node: default, evidence: {economy: bad}}
    after_default: {node: economy, evidence: {default: "yes"}}

loss:
  expected:
    formula: "=bayesian_network.any_year.yes * loan.exposure * (1 - loan.recovery)"
```

| Result | As written | Recession (`p_bad` 0.5, `p_neutral` 0.3) |
|--------|-----------:|------------------------------------------:|
| `bayesian_network.any_year.yes` | 0.0975 | 0.1254 |
| `loss.expected` | 58,500 | 75,240 |
| `bayesian_network.bad_year.yes` | 0.173 | 0.173 |
| `bayesian_network.after_default.bad` | 346/975 | 865/1254 |

The file works the same figures out with Bayes' rule in formulas of its own (`by_hand`), and its `expect:` pins both, in the file and in each scenario, so `forge validate` checks variable elimination against arithmetic. An included file's network gives its results by the include's alias, as its other scalars do: `@alias.bayesian_network.<query>.<state>`. A file has one network, in any of its documents. Left out (ADR-074): `=BAYES()`, evidence that changes by scenario or comes from a formula, and soft evidence.

### Network Topology

```text
[Economic Conditions] → [Company Revenue] → [Default Probability]
```

Evidence at any node updates beliefs throughout the network.

---

## AI Integration

### MCP Server

Model Context Protocol server for AI agents, JSON-RPC over stdin/stdout:

```bash
forge mcp
```

Claude Desktop configuration:

```json
{
  "mcpServers": {
    "forge": {
      "command": "forge",
      "args": ["mcp"]
    }
  }
}
```

The tools (validate, calculate, audit, export, import, and the analyses) and how to call them are in [MCP.md](MCP.md); `forge schema` and `forge examples` give an agent the format and runnable models.

---

## Developer Tools

### Watch Mode

Real-time file monitoring:

```bash
forge watch model.yaml           # Watch single file
forge watch .                    # Watch all YAML files
forge watch model.yaml --calculate  # Auto-calculate on save
```

### Audit Trail

`forge audit <file> <name>` shows what a scalar or a table column (`months.profit`) is calculated from, all the way down, with calculated values:

```text
forge audit examples/bagel/bagel.yaml year.margin

   └─ year.profit (Scalar) = 786.320362 =SUM(months.profit)
      └─ months.profit (Column[months]) = 12 rows: -7908.027 … 3572.327657 =revenue - costs
         └─ months.revenue (Column[months]) = 12 rows: 22440 … 36543.774187 =dozens * assumptions.price_per_dozen
         ...
            └─ months.labour (Column[months]) = 12 rows: 20424 … 20424 =assumptions.staff_hours_per_day * assumptions.open_days_per_month * @costs.labour.loaded_wage
               └─ @costs.labour.loaded_wage (Included scalar) = 21.275 =wage_per_hour * (1 + payroll_load) [costs.yaml]
                  └─ @costs.labour.wage_per_hour (Included scalar) = 18.5 [costs.yaml]
```

- Names resolve the way the calculator resolves them: in a row formula a bare name is a column of the same table first; in a scalar formula, a scalar of the formula's own group first. Function names are not dependencies.
- A value of an included file shows its value, its formula and its file, and is followed inside that file, and into the files it includes.
- A node that appears again further down is shown once and then marked `(see above)`.
- The value in the file is compared with the calculated one: a stale value says to run `forge calculate`. A model that does not calculate (one with `MC.*` inputs, say) shows the file's values and says why. The MCP `forge_audit` tool and `POST /api/v1/audit` return the same tree as JSON, with `values` for columns and `source` for included values.

---

## Excel Integration

### Export (`forge export`)

```bash
forge export model.yaml output.xlsx
```

- Each table is a worksheet: one column per data or formula column, in the order of the model file, header in row 1.
- Each scalar group (`assumptions:`) is a worksheet with `Name` in column A and `Value` in column B, one scalar per row in file order. Scalars without a group go on a `Scalars` sheet.
- Table sheets come first, in file order, then the scalar sheets in the order their groups first appear. `forge import` reads the sheets in workbook order, so a model keeps its column and scalar order through export and import; only the tables move ahead of the scalar groups.
- Row formulas become cell formulas row by row. A scalar is an absolute cell (`'assumptions'!$B$3`). In a scalar formula a column is its full range (`'projections'!$D$2:$D$4`), which ends at the column's own last value when it is shorter than its table. Names resolve the way `forge calculate` resolves them.
- The model is calculated first, and each formula cell carries Forge's result, so viewers that do not recalculate show the right numbers.
- A formula Excel cannot express with the same meaning is written as its calculated value, with the Forge formula in a cell note, and listed as a warning. This covers functions Excel lacks or evaluates differently (`MC.*`, `NOW`), a `VLOOKUP` or `HLOOKUP` whose table Excel would not read as one column or one row (Forge reads it so: `VLOOKUP` is written as a formula over a table column or a column constant `{1;2;3}`, `HLOOKUP` over a row constant `{1,2,3}` only, since a table column is a column of the sheet), a lookup that touches a date, a `LAMBDA` that is not called where it is written, `COUNTUNIQUE` of anything but one column in a scalar, a date read in a way that has no rule (below), array indexing `[ ]`, and `IRR(-cost, flows)` (Excel reads the second argument as a guess). An uncertain input (`MC.*`) is written as its plan value (an uncertain column, as its plan values, with its formula in a note), the one `forge simulate` shows the outputs at (the `value:` beside it, or its distribution's mode, mean or midpoint), so the workbook calculates the plan; `forge import` brings it back as that value, without the distribution.
- **Dates are dates** (ADR-054). A column in which every value is a date from 1900-03-01 on, typed in or calculated (`EDATE(d, 1)`, `DATE(y, m, d)`, a period column, `TODAY()`), is written as date cells, and so is a scalar that is a date (ADR-060), with the format set by Forge, not guessed by the spreadsheet: Excel's day number, shown as `2026-01-31`. Months (`2026-01`), earlier dates and a column that mixes dates with other text (`n/a` in some rows) stay text. A formula reads each date the way Forge reads it there: the cell where a number is read (`=YEAR(A2)`, `=B2 - A2`, `=IF(B2 > A2, 1, 0)`); the date's text where text is read, written so that it does not depend on Excel's language (`=LEFT(TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + DAY(A2), "0000-00-00"), 4)` for `=LEFT(d, 4)`); `DATE(2026, 6, 1)` for a date written in the formula where a number is read (`d > "2026-06-01"`), and in a criterion (`">" & DATE(2026, 2, 1)` for `">2026-02-01"`). A formula column of dates must give dates: `=UPPER(d)`, whose dates are text made by a text function, is written as values, and so is any formula that reads a date in a way with no rule (`SUMPRODUCT(t.d, t.v)`, a date inside a `LAMBDA`). A column that holds dates as text (`n/a` among them, or a date before 1900-03-01) is read as text by Excel: a formula that reads a number from it (`YEAR(maturity)`, `maturity > DATE(2026, 6, 1)`, `MAX(loans.maturity)`) is written as values, and one that reads its text (`maturity = "n/a"`, `LEFT(maturity, 4)`, `COUNTIF(loans.maturity, "n/a")`) stays a formula. The same holds for any text column with a digit in it (`"5"`, `2026-01`), which Excel turns into numbers its own way; a comparison with `<` or `>` on text, which Excel orders above every number, is written as values too. `forge import` reads date cells as dates and these formulas back as they were written; a workbook's own formula that reads a date cell as text (`=LEFT(A2, 4)` is `4605` in Excel), or a number from a date held as text (`=A2 > DATE(2026, 6, 1)` is TRUE for any text), is imported as its values, with a warning.
- `LET` is written as Excel's `LET`, with its names stored as Excel stores them (`_xlpm.x`). A `LAMBDA` called where it is written, `LAMBDA(p, r, p * (1 + r))(1000, 0.05)`, is written as the `LET` that computes the same, `LET(p, 1000, r_, 0.05, p * (1 + r_))`: the values are worked out first, then the body, in both. Excel 2021 has `LET`; only Excel 365 has `LAMBDA`. A name Excel refuses (`r`, `c`, `x1`), one used twice in the formula, or one that is also a value the formula reads, gets `_` added in Excel; a `LET` that is the whole value or calculation of another is merged into it. `forge import` reads them back as a `LET`.
- `COUNTUNIQUE(t.c)` in a scalar is written as `ROWS(UNIQUE(range))` for a column of numbers, and as `SUMPRODUCT(1 / MMULT(--EXACT(range, TRANSPOSE(range)), ROW(range)^0))` for a column of text, because Forge counts `a` and `A` as two values and Excel's `UNIQUE` as one. `forge import` reads both back as `COUNTUNIQUE`. A column of dates is counted as the numbers its cells hold.
- Forge's own `VARIANCE`, `VARIANCE_PCT`, `VARIANCE_STATUS`, `BREAKEVEN_UNITS` and `BREAKEVEN_REVENUE` are written as the Excel expression that computes the same (`BREAKEVEN_UNITS(f, p, v)` becomes `IF((p - v) <= 0, NA(), f / (p - v))`), so those cells follow their inputs in Excel; where Forge gives an error, Excel gives #N/A. `VARIANCE_STATUS` needs its third argument written as a number, `"cost"` or `"revenue"`, since only then is its meaning known; otherwise it is written as its value.
- `PREV(value, first)` is written row by row as what it means: `first` in the first row, and `value` read in the row above in every other row (`=(G2)`), the way a schedule is built by hand. `ROW()` is written `(ROW() - 1)`, the number of the table's row. A period column is written as its dates, like every date column. A column that only reads the row above comes back from `forge import` as the `PREV(value, first)` it was. A `PREV` whose number of rows back is calculated is written as values.
- Forge names that Excel spells otherwise are translated: `AVG` to `AVERAGE`, `POW` to `POWER`, `E()` to `EXP(1)`, and `COLUMNS(table)` to the table's range. `STDEV.S`, `STDEV.P`, `VAR.S`, `VAR.P` and `RANK.EQ` are written with the prefix Excel stores them with.

Checked in CI by forge-e2e-gnumeric: each case's model is exported, the workbook is recalculated by Gnumeric (or, for the cases Gnumeric 1.12 cannot judge, such as `LET`, `UNIQUE`, `XLOOKUP` and `DATEDIF`, by LibreOffice 24.8 or later), and the result must equal the expected value, as must Forge's own result before export and after export and import.

### Import (`forge import`)

```bash
forge import spreadsheet.xlsx output.yaml
```

- A sheet whose header is `Name`, `Value` becomes a scalar group; any other sheet becomes a table.
- A workbook Forge did not write is read the same way, with what people put around their tables taken out (roadmap T1-EXAMPLE-EXCEL-ROUNDTRIP, `examples/inherited-budget`):
  - **Titles.** Rows above the header that hold one cell of text, or only headings merged over several columns, or nothing, are titles and are left out. The header after them holds text in two cells at least, and is the last such row before the first number, date or formula. A sheet whose first row holds a value is read with that row as its header, and the import says so.
  - **Labels.** A sheet with text in the first column of every row and `Value`, or nothing, over the second is a sheet of scalars, one per label, named from it: `Opening volume` is `assumptions.opening_volume`, `Gross margin %` is `gross_margin_pct` (a label met again gets `_2`). So is one with any header, in any language (`Hypothèse`, `Valeur`; `项目`, `数值`), when the other sheets read its values one cell at a time: at least once, never as part of a range of it, and never row by row beside their own rows (`Prix!B2` from row 2 is how a table reads another table; `$B$2`, a fixed row, is an input read from anywhere). `Prix unitaire` on a sheet `Hypothèses` is `hypothèses.prix_unitaire`, and `=B2*Hypothèses!$B$2` in a table is `=volume * hypothèses.prix_unitaire`. A sheet of labels no other sheet reads, headed in another language, is still a table. Beside the values, a column headed `Unit` (or `Unité`, `Einheit`, `Unidad`, `Unidade`, `Unità`, `单位`, `単位`) is kept as each scalar's `unit:`, and `Notes` or `Comment` (or `Remarque`, `Notiz`, `Nota`, `Commento`, `备注`, `備考`, and their plurals) as its `notes:`; any other column is named in a warning.
  - **Names.** A header that is a name already (`Revenue`, `cogs`) is kept as it is when every header of the sheet is one; otherwise every header is made a name the same way (`Volume (kg)` is `volume_kg`).
  - **A blank row** between rows of formulas is a spacer and is left out; a formula that reads the month above across it reads the row above. In a table without formulas a blank row stays a row of empty cells (ADR-059).
  - **A total row.** The last row of a table is its total when one of its cells reads a range of its own column (`=SUM(D4:D16)` in column D), which no row of a table Forge wrote does. Its cells come in as scalars of the group `{table}_total` (named after the row's label: `Total` gives `monthly_total`): `monthly_total.revenue: =SUM(monthly.revenue)`, and a formula elsewhere that reads `Monthly!D17` reads `monthly_total.revenue`.
  - **Named ranges** are read as what they name: `=list_price` with `list_price` naming `Assumptions!$B$7` is `assumptions.price`.
  - **Formulas that differ by row.** A column whose rows hold two or three formulas in runs (one until June, another from July), or a formula with up to three single rows typed over it, comes in as the one formula that picks by row, with a warning that names the rows: `=IF(ROW() <= 6, assumptions.price, assumptions.price * 1.04)`, `=IF(ROW() = 10, 21000, assumptions.staff)`. A column of numbers with a formula here and there, or a formula that changes row by row, comes in as its values, with a warning.
- References are translated with every sheet's layout, so `'assumptions'!$B$3` comes back as `assumptions.base_revenue` and a column range as `table.column`.
- **An Excel table's structured references and a whole column** are read: `=SUM(SalesTbl[revenue])` and `=SUM(Sales!D:D)` come back as `=SUM(sales.revenue)`. `Table[col]`, `Table[[#Data],[col]]` and, in a row of the table, `Table[[#This Row],[col]]` and `Table[@col]` are read; a whole column (`Sales!D:D`, or `D:D` on the table's own sheet) is read inside `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `PRODUCT` and `MEDIAN`, which leave out the header. Imported as a value, with a warning: `[#All]`, `[#Headers]` and `[#Totals]`, `COUNTA`, `ROWS`, `MATCH`, `INDEX` and `COUNTIF` over a whole column, a bare column in a scalar, and a table with a totals row.
- A table column is a row formula only if every row holds the same formula, or its first rows differ from the rest in the way `forge export` writes a `PREV`: those first rows hold the first value and the others read a row above. Such a column comes back as the `PREV` that was written, `PREV(closing, loan.principal) + x` or `PREV(x, 0, 2)`, checked against every first row before it is kept. A running balance built by hand (`=A2`, then `=B2+A3`) is not one `PREV`, because its first row is `amount` and not `0 + amount`, so it comes in as `=IF(ROW() = 1, amount, PREV(balance, 0) + amount)`, the same calculation. Any other column of differing formulas is imported as its values, with a warning.
- A range is a table's column only when it runs from the table's first data row to the column's last cell. A range over part of a column, `SUM(D11:D16)` of a twelve-month table or a running total `SUM($A$2:A5)`, is imported as its values, with a warning (before 10.0.0-rc.32 it was read as the whole column, a wrong answer).
- A formula Forge cannot express (a single cell of a table in a scalar formula, a range over part of a column, `ROW()` in a table with a blank row in it) is imported as its value, with a warning. So is a formula that uses a function Forge defines differently from Excel (`COLUMN`, except `COLUMN()` in a table's row and `COLUMN` of a table column's header cell on a sheet whose table starts in column A with a header over every column, which come back as Forge's `COLUMN()` and `COLUMN(t.z)`; `VLOOKUP` and `HLOOKUP`, whose table in a workbook may be wider than one column or row, `OFFSET`, `INDIRECT`, `NOW`, `UNIQUE`, `SORT`, `FILTER`, `SEQUENCE`). Excel's `ROW()` in a table is read as `(ROW() + 1)`, since a table's first row is the sheet's second.
- The YAML is model format 5.1.0: an input is a plain number (`price: 16`), a formula keeps its last result (`{formula: "=...", value: 600000}`), and whole numbers stay whole.
- A model exported with `forge export` and imported again calculates to the same numbers (tested on the examples and the forge-e2e-gnumeric models). The YAML keeps the model's order but is not identical: comments are not in the workbook, and formulas are respaced.
- `--multi-doc` writes one file with a document per sheet; it calculates exactly like the single file (ADR-052). `--split-files` writes a file per sheet, and refuses, writing nothing, when a formula in one part uses another part's table or scalars, since separate files cannot refer to each other's tables.

---

## Type System

**Column Types:**

| Type | Example | Notes |
|------|---------|-------|
| Numbers | `[100, 200, 300]` | f64 precision |
| Text | `["Q1", "Q2", "Q3"]` | UTF-8 strings |
| Dates | `["2025-01-31", "2025-02-28"]` | YYYY-MM-DD, or YYYY-MM as a label (date functions need a day) |
| Periods | `{start: 2026-12, count: 300, unit: month}` | The dates the periods start on (format 5.2.0) |
| Empty cells | `[985, 1032, null]` | In a column of numbers (format 5.3.0): skipped by aggregates, 0 to a formula |
| A date as a scalar | `last_actual: 2026-10-31` | Read as a cell of a date column is (format 5.4.0) |
| A number format | `{value: 16, format: "$#,##0.00"}` | How it is shown, never its value (format 5.4.0) |
| Booleans | `[true, false, true]` | Logical values |
| Mixed kinds | `["n/a", 100, true, null]` | Numbers, text and true/false in one column of data (format 5.7.0): each cell keeps its kind |

A column holds one kind (numbers, text, dates or booleans), unless it is written in format 5.7.0 with more than one of numbers, text and true/false, as in the last row.

---

## CI/CD Integration

### GitHub Action

```yaml
name: Validate Models
on: [push, pull_request]

jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: mollendorff-ai/forge/.github/actions/validate@main
        with:
          files: "models/*.yaml"
```

---

## Editors

Forge models are YAML files, so any editor with YAML support works. Two things help:

- **The schema**: [`schema/forge.schema.json`](../schema/forge.schema.json) (which checks a file against the schema of the format its `_forge_version` names) gives completion of keys and marks a misspelt key or a text where a number belongs as you type, in any editor that runs yaml-language-server (VS Code with the YAML extension, Zed, Neovim, Helix). Put this first line in a model, or see [schema/README.md](../schema/README.md) for the settings:

  ```yaml
  # yaml-language-server: $schema=https://raw.githubusercontent.com/mollendorff-ai/forge/main/schema/forge.schema.json
  ```

- **VS Code**: [`editors/vscode`](../editors/vscode/README.md) highlights formulas (functions, names, `@include` values, numbers) inside any YAML file and applies the schema to `*.forge.yaml` files. It is not on the Marketplace yet; the README says how to build and install it.

There is no language server: run `forge validate` and `forge calculate` in a terminal, or `forge watch` to recalculate on every save.

---

## Known limitations

- `forge export` writes a formula that Excel cannot express with the same meaning (Monte Carlo functions, Forge's one-column `VLOOKUP`, `IRR(-cost, flows)` and a few others) as its calculated value, an uncertain input (`MC.*`) as its plan value, and lists it. `forge import` brings such a cell back as that value: the distribution stays in the YAML file.
- `forge export` does not write `scenarios` (Excel has no equivalent); it lists them as not exported. Keep the YAML file as the source of truth.
- A two-dimensional array constant such as `{1,2;3,4}` is refused (Forge has no two-dimensional values), and `forge import` brings a formula with one in as its values.
- `forge calculate` does not draw `MC.*` distributions (for example `examples/monte-carlo.yaml`): it says so and points to `forge simulate`, or calculates the model at plan with `--plan`, each uncertain input at its `value:`.
- Each analytics command has been checked once end to end, on the `examples/bagel` models, against calculations written outside Forge. That is one model each, not broad coverage.
- Some analytics specs are not yet compared with R: elasticity, the exponential distribution, one-point ranges ([VALIDATION.md](../VALIDATION.md)).

What is planned, and in what order, is in each lane's [roadmap](../.asimov/roadmap/).

---

## CLI Reference

The commands are listed at the top of this page under [Commands](#commands); `forge --help` and `forge <command> --help` are always current.

---

For full documentation, see [README.md](../README.md)
