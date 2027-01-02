# Sweeps against Gnumeric and LibreOffice

Cases made by a program, many at a time, to find answers where Forge disagrees
with both spreadsheet engines. A confirmed case goes into
`validation/gnumeric/tests` with its expected value, by hand.

## Generated cases, in CI (ADR-062)

`generate.py` draws each function's arguments from a seed, weighted toward the
edges (month ends, Feb 29, zero, halves, 1E±12, multi-byte text, wildcards,
columns with empty cells), over a catalogue of 178 entries (170 functions,
some called two ways, as AND of values and of a column), and judges each case
against both engines (LibreOffice alone where `JUDGES` says why). Forge
alone against the judges, or all three different, fails unless a rule in
`known.py` covers it: one class of input each, with its reason and where it is
tracked.

```bash
cargo build --release
cd validation/sweep
FORGE=../../target/release/forge python3 -I generate.py --seed 1 --per-function 20 --fail   # as a pull request runs it (3 s)
FORGE=../../target/release/forge python3 -I generate.py --seed 202646 --per-function 200    # a week's run (22 s)
FORGE=../../target/release/forge python3 -I generate.py --seed 202646 --per-function 200 --only DATEDIF   # replay one function
```

The `Formulas vs Gnumeric` job in `.github/workflows/validation.yml` runs seed
1 on every pull request and push, and the week's seed (ISO year and week) on
Mondays; Run workflow takes a seed and a count to replay one. The same seed,
`--per-function` and commit give the same cases.

The same job then runs `excelin.py --fail` (every function on the inputs no
one thought to write, 4,446 cases) on every event: it fails on a difference
`known.py` does not name, and prints the case with its replay
(`python3 -I excelin.py --only FN`).

## The standing sweeps, each with --fail (AU-SWEEPS-FAIL-ON-NEW)

Each script below prints what it finds, and with `--fail` exits 1 when Forge
differs from the outside figure in a case nothing holds; it then prints that
case (`NEW`) with its formula or its check. What holds a case:

- **The grids** (`dates`, `fin`, `vdb`, `stats`, `mathf`, `lookup`, `text`,
  `numtext`, through `harness.report`): a case where Forge stands alone
  against both engines, or all three differ, or that Forge refuses as a model,
  fails unless a rule of `known.py` (the formula split into its function and
  arguments, as `generate.py` draws them) or the grid's own `HELD`
  (`harness.Held`) covers it. The engines split against each other is
  reported, not failed. A refused case is taken out and the grid calculated
  again, so one refusal no longer stops a grid (`lookup.py` stopped at
  `INDEX(lk.pr,0)` from 2026-12-13 to 2026-12-17 and judged nothing).
- **The scripts with Excel's figure, a derivation, R or QuantLib**: a
  difference of Forge's fails unless their `HELD` names the roadmap item that
  holds it (or `JUDGED` the reason it is not filed). An engine alone off
  Excel's figure (`finedge.py`, `operators.py`) is printed for a person to
  judge, and does not fail: a new LibreOffice does not fail the check of Forge.
- **`excel_asked.py`**: a row where Forge is not Excel, whose note says Forge
  agrees or names an item in a lane's `done:` (unless the note says why it
  still differs, `, built: ...`). A text answer, which a scalar cannot hold,
  is read from a one-row table.

Times on a cloud container (4 cores), the release build of main at 51631708,
LibreOffice 26.2.5, Gnumeric 1.12.56, R 4.3.3 with mgcv, QuantLib 1.44, each
script run alone with `--fail`.

| Script | Cases | Needs | Time |
| --- | ---: | --- | ---: |
| `generate.py --seed 1 --per-function 20` | about 3,500 | LibreOffice, Gnumeric | 2 s |
| `excelin.py` | 4,446 | LibreOffice, Gnumeric, openpyxl | 8 s |
| `dates.py` | 5,201 | LibreOffice, Gnumeric | 2 s |
| `fin.py` | 2,758 | LibreOffice, Gnumeric | 1 s |
| `finedge.py` | 199 | LibreOffice, Gnumeric | 2 s |
| `vdb.py` | 1,368 | LibreOffice, Gnumeric | 1 s |
| `stats.py` | 1,234 | LibreOffice, Gnumeric | 1 s |
| `mathf.py` | 1,009 | LibreOffice, Gnumeric | 1 s |
| `lookup.py` | 846 | LibreOffice, Gnumeric | 1 s |
| `text.py` | 2,823 | LibreOffice, Gnumeric | 4 s |
| `numtext.py` | 71 | LibreOffice, Gnumeric | 1 s |
| `arrayf.py` | 159 | LibreOffice 26, openpyxl | 1 s |
| `refs.py` | 79 | LibreOffice 26, openpyxl | 1 s |
| `mixedcol.py` | 87 | LibreOffice, Gnumeric, openpyxl | 1 s |
| `rc50.py` | 267 | LibreOffice, Gnumeric, openpyxl | 3 s |
| `rc51.py` | 330 | LibreOffice, openpyxl | 2 s |
| `rc53.py` | 462 | LibreOffice | 3 s |
| `native.py` | 124 | LibreOffice, Gnumeric | 1 s |
| `operators.py` | 2,267 | LibreOffice 26, openpyxl | 7 s |
| `excel_asked.py` | 72 | none | 1 s |
| `aliases.py` | 223 | LibreOffice, Gnumeric | 2 s |
| `analyses.py` | 269 | PyYAML, openpyxl | 2 s |
| `simulate.py` | 383 | R with jsonlite and mgcv | 7 s |
| `trees.py` | 267 | PyYAML | 1 s |
| `realopt.py` | 952 | QuantLib, PyYAML | 15 s |
| `stages.py` | 1,056 | numpy, scipy | 3 s |
| `games.py` | 864 | none | 3 s |
| `prints.py` | about 2,400 printed numbers | none | 1 s |
| `scales.py` | 568 | none | 4 s |
| `webs.py` | 3,000 webs of formulas; 300 workbooks | LibreOffice, with `--books` | 5 s; 25 s |
| `kept.py` | about 910 | none | 3 s |
| `files.py` | 5,000 | none | 20 s |
| `documents.py` | 600 models, about 8,500 checks | PyYAML | 25 s |
| `filebooks.py` | 200 workbooks, 600 variances, 200 scenarios served | LibreOffice, openpyxl, PyYAML | 30 s |
| `webtrees.py` | 1,500 trees, 1,350 networks, about 128,000 checks | numpy, PyYAML | 25 s |
| `seeks.py` | 2,500 searches, 600 models, about 17,800 checks | PyYAML | 5 s |
| `renames.py` | about 7,000 renames | none | 25 s |
| `decisions.py` | about 184,000 figures | none | 8 s |
| `writeups.py` | 2,000 write-ups | none | 22 s |
| `periods.py` | 2,000 schedules; 200 workbooks | LibreOffice, with `--books` | 5 s; 14 s |
| `oneway.py` | 2,204 | PyYAML | 1 s |
| `workbooks.py` | 20 workbooks | LibreOffice, Gnumeric, openpyxl | 9 s |
| `modelchangers.py` | 713 changes | PyYAML | 29 s |
| `waysin.py` | 243 cases, 56 reports | none | 105 s |
| `boot.py` | 937 | PyYAML | 113 s |

All of them take about 7 minutes, one after the other; all but the last three,
about 2 minutes and 50 seconds.

```bash
cargo build --release
cd validation/sweep
FORGE=../../target/release/forge python3 -I dates.py --fail # 5,201 date cases
FORGE=../../target/release/forge python3 -I fin.py --fail # 2,758 financial cases
FORGE=../../target/release/forge python3 -I finedge.py --fail # 199 financial cases at the edges (dated flows, two roots, type 1, each basis), each with its figure from Excel's page or a derivation
FORGE=../../target/release/forge python3 -I vdb.py --fail # 1,368 VDB cases
FORGE=../../target/release/forge python3 -I stats.py --fail # 1,234 statistical and conditional cases
FORGE=../../target/release/forge python3 -I mathf.py --fail # 1,009 math cases
FORGE=../../target/release/forge python3 -I lookup.py --fail # 846 lookup cases
FORGE=../../target/release/forge python3 -I text.py --fail # 2,823 text cases
FORGE=../../target/release/forge python3 -I numtext.py --fail # 71 cases of a number read as text
FORGE=../../target/release/forge python3 -I arrayf.py --fail # 159 array function cases, each with Excel's figure
FORGE=../../target/release/forge python3 -I refs.py --fail # 79 cases of OFFSET, INDIRECT, ROW, COLUMN, ROWS, COLUMNS and ADDRESS, each with Excel's figure
FORGE=../../target/release/forge python3 -I mixedcol.py --fail # 87 cases of row formulas whose rows give different kinds of value (text, TRUE, a date, an error), each with Excel's figure
FORGE=../../target/release/forge python3 -I rc50.py --fail # 193 cases of what 10.0.0-rc.50 changed in formulas (the + sign, typed text, AND over text, "" in criteria, ISREF, LET names, NaN as a word), each with Excel's figure, and 74 checks of forge elasticity, MC.Exponential and goal-seek's new edges
FORGE=../../target/release/forge python3 -I rc51.py --fail # 330 cases of what 10.0.0-rc.51 changed in formulas (a function of one value over an array, ISNONTEXT and ISERR, INDEX row 0 and OFFSET as references, ACCRINT's calc_method, array shapes, the order of types, dates before 1900-03-01, XMATCH's closest matches), each with Excel's figure
FORGE=../../target/release/forge python3 -I rc53.py --fail # 450 cases of what 10.0.0-rc.52 and rc.53 changed in formulas (numeric text in ranges, text an operator or an argument reads, date-shaped text handed on, LET names that hold an error, serials past either end, row formulas over whole columns), each with Excel's figure and recalculated from the exported workbook, and 12 values of information as forge simulate prints them
FORGE=../../target/release/forge python3 -I native.py --fail # 124 cases of Forge's own functions, PREV, SCENARIO, LET and LAMBDA, each with its figure derived from the definition
FORGE=../../target/release/forge python3 -I analyses.py --fail # 269 cases of scenarios, variance, break-even, goal-seek, simulate --seek, compare, insights and audit, by hand and R
FORGE=../../target/release/forge python3 -I simulate.py --fail # 383 checks of forge simulate's figures (statistics, percentiles, thresholds, expected shortfall, drivers, the decision, --seek), exactly against R on the run's own draws (needs r-cran-jsonlite and r-cran-mgcv)
FORGE=../../target/release/forge python3 -I trees.py --fail # 267 checks of forge decision-tree (trees solved by hand, --vary's switches by algebra) and forge bayesian (networks enumerated exactly in fractions)
FORGE=../../target/release/forge python3 -I realopt.py --fail # 952 checks of forge real-options: each kind by black_scholes against Merton's formula and QuantLib, by binomial and monte_carlo against a textbook tree of the same steps, at the edges (needs QuantLib: pip install QuantLib)
FORGE=../../target/release/forge python3 -I stages.py --fail # 1,056 checks of forge real-options' compound and switch: Geske's value by direct integration, Margrabe's formula, a tree of stages and Rubinstein's two-value tree
FORGE=../../target/release/forge python3 -I games.py --fail # 864 two-player games with payoffs of a hundred to a trillion, their equilibria found exactly in fractions; the strategies in another order; a sum added to every payoff
FORGE=../../target/release/forge python3 -I prints.py --fail # every number twelve analyses print, on models of twelve sizes, against their own results file, and against the same model at another size; the real options' exercise rules by hand
FORGE=../../target/release/forge python3 -I scales.py --fail # 568 checks that an answer does not depend on the unit of money: every amount times k, for 50 functions and every analysis
FORGE=../../target/release/forge python3 webs.py --fail --books # 3,000 random webs of scalars and tables written in any order, every value worked out in Python; 300 of them exported, recalculated by LibreOffice (soffice) and imported back
FORGE=../../target/release/forge python3 kept.py --fail # one model under 50 awkward names; what calculate stored, validated at every size; the cells of a formula that fails in an exported workbook
FORGE=../../target/release/forge python3 -I files.py --fail # 1,000 models of two to four files that include one another, one input changed by a scenario, tornado, sensitivity and an edit, each against Python
FORGE=../../target/release/forge python3 documents.py --fail # 600 of webs.py's models cut into several YAML documents: every value, what is written and every analysis as for one document; and the other ways YAML lets a document start
FORGE=../../target/release/forge python3 filebooks.py --fail # files.py's models: their workbooks recalculated by LibreOffice, as written and with an input changed, and imported back; forge variance of two of them; a scenario through forge mcp and forge serve
FORGE=../../target/release/forge python3 webtrees.py --fail # 1,500 random decision trees solved again in fractions (every value, choice, path, and where --vary's choices change) and 1,350 random Bayesian networks of up to 40 nodes, their posteriors summed by numpy
FORGE=../../target/release/forge python3 -I seeks.py --fail # 2,500 goal seeks and break-evens on functions whose roots Python knows, and 600 models of several files: weighted scenarios, comparisons and elasticities, each against Python
FORGE=../../target/release/forge python3 renames.py --fail # chains of renames over webs.py's models, whose every value must stay under its new name
FORGE=../../target/release/forge python3 decisions.py --fail # 600 simulated decisions over several files: each option in every draw, the means, the best choice and the value of perfect information, worked out again in Python
FORGE=../../target/release/forge python3 writeups.py --fail # 2,000 Markdown write-ups filled in by forge calculate and checked by forge validate, against Python's decimal rounding, every other byte kept
FORGE=../../target/release/forge python3 periods.py --fail --books # 2,000 random schedules (period columns, PREV up to five rows back, columns that feed one another), row by row in Python; 200 of them recalculated by LibreOffice and imported back
FORGE=../../target/release/forge python3 -I boot.py --fail # 937 checks of forge bootstrap on samples small enough to enumerate every resample: each figure exactly on the run's own resamples, the intervals as boot.ci defines them, the resamples against the exact distribution
FORGE=../../target/release/forge python3 -I oneway.py --fail # 2,204 checks of forge tornado and forge sensitivity against hand figures (linear, an interaction, a table column, --plan, ranges as R's seq())
FORGE=../../target/release/forge python3 -I excelin.py --fail # 4,446 cases: every function, one argument at a time given TRUE, numeric text, text, an empty cell, a date with a time of day, a row, a column and a 2-D constant, and each optional argument left out; judged by both engines and, for the aggregates, by Excel's own rule (as CI runs it)
FORGE=../../target/release/forge python3 -I operators.py --fail # 2,267 cases of the operators, every pair, against Excel's operator table
FORGE=../../target/release/forge python3 -I excel_asked.py --fail # 72 cases only Excel could judge, against the maintainer's Excel (answered 2026-12-09 and 2026-12-12)
python3 -I summarize.py work/dates_result.json         # counts by function
python3 -I samples.py work/dates_result.json 5         # examples of each kind
```

`excel_asked.py --write <file>.xlsx` writes its questions as one narrow sheet
for the maintainer's Excel on a phone (columns #, Excel, Forge); each round's
answers are kept in the script, with the release they were asked about.

Needs `ssconvert` (Gnumeric) and `soffice` (LibreOffice) on the path, as the
Gnumeric suite does. A Forge scalar is a number, so a formula that gives text
runs as a column of a one-row table instead (`report_text` in `harness.py`),
and its text is compared as text, or as a number when it reads as one: compare
lengths with `LEN` where the digits matter (`numtext.py`).

The first run, on 2026-11-13, found the wrong answers fixed then (holidays in
`NETWORKDAYS` and `WORKDAY`, `WEEKDAY` types 11 to 17, `DATEDIF` "YM", `DATE`
with a year below 1900, `TIME` past a day, `EFFECT` and `NOMINAL` with a
fractional `npery`, `IPMT`/`PPMT` periods out of range, `DDB` after the life),
whose cases are in `validation/gnumeric/tests/edge/edge_date_finance_sweep.yaml`.
What it left open is listed in ADR-062 (T1-EXCEL-CHECKS).

The second run, on 2026-11-14, over the statistical, lookup, math and text
functions, found the wrong answers fixed then (wildcards in criteria, `MATCH`,
`SEARCH`, `XMATCH` and `XLOOKUP`; `XLOOKUP`'s search mode; `FIND` and `SEARCH`
counting bytes; two crashes, in `REPLACE` and `FIND`; text arguments out of
range; `ROUND` and the like on binary values; `FLOOR` and `CEILING` with a
negative or zero significance; a number as text with 17 digits; `CONCAT` of a
column; `VALUE`), whose cases are in
`validation/gnumeric/tests/edge/edge_text_lookup_sweep.yaml`. Left as they are:
`TEXT` with a time or fraction format (refused with a message: Forge has dates
only), and an approximate `MATCH` or a binary `XMATCH` on values that are not
sorted the way they need (Excel's answer there comes from its binary search).

`arrayf.py` (UNIQUE, FILTER, SORT, SEQUENCE, RANDARRAY, and functions of one
value given an array) works otherwise: Gnumeric 1.12 has none of the five and
`forge export` writes them as values, so it writes its own workbook with
openpyxl (`python3-openpyxl`), the five under Excel's `_xlfn.` names, for
LibreOffice 26 to recalculate (Ubuntu's 24.2 lacks them: install it from
noble-backports as `validation.yml` does). Each case carries Excel's figure;
the script prints each case where Forge or LibreOffice differs from it, with
the roadmap item that holds the difference, and counts those no item holds.

`analyses.py` checks commands no spreadsheet has: `forge scenarios`,
`forge variance`, `forge break-even`, `forge goal-seek`, `forge simulate --seek`,
`forge compare`, `forge insights` and `forge audit`, each through the command
line and its MCP tool (`forge mcp`, over its standard input). Its models are
small enough to solve on paper; each figure is worked in a comment beside it,
or comes from R (`uniroot` for the roots, `qnorm`, `weighted.mean`).
`simulate --seek` is judged on the run's own draws, read from the workbook of a
plain run with the same seed. It needs no spreadsheet, only PyYAML and
openpyxl. It prints each case where Forge differs, with the
roadmap item that holds it, and counts those no item holds.

`operators.py` checks the formula grammar: every pair of the twelve binary
operators in both orders, bare and with each grouping, the sign and % beside
each, and each operator on every kind of operand (a number, numeric text,
text, "", TRUE, FALSE, an empty cell). Excel's figure comes from `excel()` in
the script, Microsoft's page "Calculation operators and precedence in Excel"
written as a program; LibreOffice 26 recalculates the same formulas in a
workbook written with openpyxl. Gnumeric 1.12 is no judge here: it groups `^`
right to left. Each case runs alone through Forge, as a column so its answer
keeps its kind, and again as a scalar. Each difference from Excel is matched
to the roadmap item that holds it, and checked to be that item's reading
(the script works out Forge's answer under it); with `--fail` it exits 1
when a difference is held by no item or a scalar answers otherwise than its
column. A difference of LibreOffice's that is not what its own reading gives
(TRUE as 1, 0^0 as 1) is printed to judge.

## Aliases, constants, the clock (AU-MAP-SWEPT-FAMILIES)

`aliases.py` holds what the generated sweep cannot judge: AVG against AVERAGE
and POW against POWER on the arguments `generate.py` draws, PI and E against
Python's `math`, TODAY and NOW against each other, DATE and Python's clock,
COUNTUNIQUE against a set. It also fails when a function of the seven families
(math, trigonometric, text, date, statistical, aggregation, conditional) is in
neither `generate.py`'s catalogue nor its own list.

```bash
FORGE=../../target/release/forge python3 -I aliases.py --fail
```

## The model changers (AU-MAP-MODEL-CHANGERS)

`modelchangers.py` upgrades a copy of every example and Gnumeric spec to each
format and edits its inputs (`--set`, `--rename`, `--add` then `--delete`,
`--uncertain` then `--certain`), and compares the model's own calculation
before and after: only what the change asked for may move (each moved value's
`forge audit` tree holds the edited input).

```bash
FORGE=../../target/release/forge python3 -I modelchangers.py --fail
```

## The ways in (AU-MAP-WAYS-IN)

`waysin.py` runs each analysis as the command, as the MCP tool and as the REST
route, on every example that has it, with only the arguments the command is
given, and fails when a figure the command prints is not in the tool's or the
route's answer (to the digits the command prints). `forge report` is checked
against `forge calculate` the same way.

```bash
FORGE=../../target/release/forge python3 -I waysin.py --fail
```

## Workbooks Forge did not write (AU-MAP-IMPORT-EXPORT)

`workbooks.py` makes 20 workbooks with openpyxl (merged cells, a 1904 date
system, a named range, a structured reference, an error cell, a hidden sheet,
lookups across sheets, formats), has LibreOffice recalculate each, imports it
with Forge, calculates and exports it, and compares the values sheet by sheet;
the exported workbook is then recalculated by Gnumeric and compared with what
Forge wrote. A difference `KNOWN` does not name exits 1 with `--fail`.

```bash
FORGE=../../target/release/forge python3 -I workbooks.py --fail
```
