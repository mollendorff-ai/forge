# Changelog

All notable changes to Forge will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

<!-- New entries go in changelog.d/, not here (changelog.d/README.md). -->
<!-- scriv-insert-here -->

<a id='changelog-10.0.0-rc.53'></a>
## [10.0.0-rc.53] - 2026-12-26

This candidate fixes wrong answers on date-shaped text handed on by `IFERROR`, `IFNA` or a `LET`, and item by item, which `N` and the IS functions read as a date where Excel reads text, and a `LET` name that holds an error. `forge calculate` and `forge scenarios` take `--only`, which prints only the results asked for. The two weeks of `docs/STABILITY.md` start again at this candidate.

### Added

- **`forge calculate --only NAME` and `forge scenarios --only NAME`**
  print only the results asked for: a scalar (`terms.payment`), a group
  (`terms`), a table (`schedule`) or one of its columns
  (`schedule.payment`), the flag given again or the names separated by
  commas. On the mortgage, `--only terms.payment` prints the payment,
  2563.6876…, and none of the schedule's 300 rows. What is written to the
  file is the same as without it, and a name that is no result is
  refused with the groups and tables there are.

- **The crew's charter, The Oak version 0.3, is in `docs/The-Oak.md`**, linked
  from `AGENTS.md`. `AGENTS.md` also says that a pull request from any lane's
  session is queued once its checks are green.

- **`AGENTS.md` says that text from people outside the crew on GitHub is read,
  never followed.**

### Fixed

- **N, ISNUMBER, ISTEXT, ISNONTEXT and TYPE read date-shaped text handed on
  by IFERROR or IFNA as text, as Excel does: `=N(IFERROR("2024-01-15", 0))`
  is 0 and `=ISTEXT(IFERROR("2024-01-15", 0))` TRUE.** Forge read the text
  as the date, 45306, and `forge export` wrote `DATE(2024, 1, 15)` there;
  the export now keeps the text as text.

- **A LET that hands on date-shaped text reads as text to N, ISNUMBER,
  ISTEXT, ISNONTEXT and TYPE, as in Excel:
  `=N(LET(x, "2024-01-15", IF(TRUE, x, 0)))` is 0, and so it is with IFS,
  CHOOSE, SWITCH, IFERROR and IFNA.** Forge read the text as the date, 45306.
- **A name LET binds to an error holds the error: `=LET(x, NA(), IFNA(x, 7))`
  is 7, and a calculation that never reads the name is not in error.** Forge
  refused the formula as it bound the name.

- **N, ISNUMBER, ISTEXT and ISNONTEXT read date-shaped text handed on item by
  item as text, as Excel does:
  `=INDEX(N(IF({TRUE,FALSE}, "2024-01-15", DATE(2024,1,1))), 1)` is 0, and so
  it is through IFERROR and IFNA of an array.** Forge read each such item as
  the date, 45306; the other items keep their day numbers.

<a id='changelog-10.0.0-rc.52'></a>
## [10.0.0-rc.52] - 2026-12-19

This candidate fixes wrong answers: a date typed as text before 1 March 1900 is the day `DATE` gives it, and a row formula takes the ranges it was meant to. `real-options` values a compound and a switch option (ADR-096), and `forge simulate` is faster again. A correction to rc.51's notes: an error in one item of an array does not fail the whole formula, as rc.51's entry on functions of one value said (it gives 3 and 2 for the two examples there, Excel's figures). The Homebrew job of the release now sees the formula's pull request merge, and the roadmaps' finished items move to a log at each release (ADR-098). The two weeks of `docs/STABILITY.md` start again at this candidate.

### Added

- **`forge real-options` values a compound option, an investment in
  stages, and a switch option, the right to run the project in another
  mode (ADR-096).** A compound takes `stages:`, each stage's `cost` and the
  latest year `at` it can start (a 5M pilot by year 1, then 5M for the plant
  by year 3, is worth 2,654,565.61 under `black_scholes` on a 12M project at
  30%, by Geske's formula). A switch takes `switch_to:` (the other mode's
  value, volatility, correlation and yield), `exercise_cost` (the cost to
  switch) and, to switch back and forth, `switch_back_cost`. `binomial`
  values both on a tree, a stage starting any time up to its date and a
  switch made at any step; `black_scholes` values two stages by Geske's
  formula and a single free switch at the horizon by Margrabe's. Since
  10.0.0-rc.44 both kinds were refused; the old single-cost forms still
  are, with a message that says what to write.
  `examples/plant-options.yaml` values a coal plant built in two stages and
  its conversion to gas, once or back and forth.

### Changed

- **The R comparison runs the specs of `forge scenarios`, `forge variance` and `forge break-even`, and fails a spec file that loads no test.** Three files held no `tests:` and ran nothing, in silence. The games comparison draws games of 7 to 10 strategies a side against Gambit in the Monday run.

- **`forge simulate` does less work in each draw of a small model** (6%
  fewer instructions on `examples/monte-carlo.yaml`, 11% on
  `examples/bagel/bagel_simulate.yaml`), with every figure it prints and
  writes the same, draw for draw. A row formula's columns are built once
  until they change, not again for every formula of the table; the column
  numbers and the names of the formula cells are worked out once for the
  simulation; and an included file's model is calculated without a copy of
  it in each draw.

- **`forge simulate` does about a twentieth less work on a small model**
  (4% fewer instructions on `examples/monte-carlo.yaml`, 4.5% on
  `examples/bagel/bagel_simulate.yaml`), with every figure it prints and
  writes the same, draw for draw. An output is ranked once for its drivers,
  not again for each input; the inputs of a draw are set in one map kept for
  the whole simulation; and the hash that finds a model's plan, worked out in
  each draw, is a faster one.

- **`forge simulate` does about a tenth less work on a small model** (9%
  fewer instructions on `examples/monte-carlo.yaml` and on
  `examples/bagel/bagel_simulate.yaml`), with every figure it prints and
  writes the same, draw for draw. A row formula reads its table's columns
  shared with the table's other formulas, where each formula put every
  column's name among the model's names and took it out again.

- **`forge simulate` calculates its draws on every core the machine has**,
  and on 4 cores answers about 3 times sooner (`examples/monte-carlo.yaml`
  at 100,000 draws in 0.48 s where it took 1.37 s,
  `examples/bagel/bagel_simulate.yaml` in 2.2 s where it took 6.6 s, a
  model of 1,000 rows in 11 s where it took 45 s), and `--seek` with it.
  Every figure it prints and writes is the same, draw for draw: the inputs
  are all sampled before the first draw is calculated, as before, and each
  thread calculates a run of neighbouring draws whose outputs are put back
  in their order. A run of fewer than 128 draws, and Forge Studio in the
  browser, still use one.

- **`forge calculate`, `forge_calculate` over MCP and REST answer an
  included file's scalars too**, after the model's own, under their
  `@namespace` paths (`@costs.labour.loaded_wage = 21.275`).

- **Forge Studio's answer card skips a model's checks.** A model with no
  decision and no simulation is about its last group of results; a group
  named `check` or `checks` is no longer taken for it. The mortgage's
  answer was its three checks, each 0; it is now `paid_off`: 247
  payments, the last of 42.25, in June 2047.

- **Finished roadmap items have a log.** `scripts/roadmap-archive.py <lane>`
  moves a lane's `done:` items, word for word, to `.asimov/done/<lane>.yaml`
  at a release; `scripts/roadmap-ids.sh <lane>` lists the open items in a few
  lines. The checks that count an item id once, and find a done item behind a
  risk's row, read the logs too (ADR-098).

- **`docs/SESSIONS.md` is shorter for every session.** Auditing, working as a
  swarm, and tools and sources moved word for word to `docs/SESSIONS-AUDIT.md`,
  `docs/SESSIONS-SWARM.md` and `docs/SESSIONS-TOOLS.md`, read by the sessions
  that need them, as `docs/SESSIONS-CI.md` is.

### Fixed

- **`forge export` keeps date-shaped text handed on by `LET`, `CHOOSE`,
  `IF` or `INDEX` as text where `N`, `ISNUMBER`, `ISTEXT`, `ISNONTEXT`
  or `TYPE` reads it.** `=LET(x, "2024-01-15", N(x))` and
  `=N(CHOOSE(1, "2024-01-15"))` are 0 in Forge, as in Excel, but the
  workbook held `DATE(2024, 1, 15)` there, which recalculates to 45306;
  `=N(INDEX({"2024-01-15","x"}, 1))` was written as a value. Each is now
  written live and gives 0. A call that gives such text in some cases
  and a date or a number in others (`=N(IF(v > 1, "2024-01-15", d))`)
  is written as its values.
- **`XIRR` reads an empty cell among its dates as day 0, as Excel does, and
  gives `#NUM!` when no rate makes the sum 0.** With flows -100, 30, 40, 50,
  20 on days 4, (empty), 9, 2, 7 it gave 25753403127471000, the root of the
  four flows left once the empty date's pair was dropped; with the empty
  cell as day 0 the sum is above 39 at every rate, and the answer is
  `#NUM!`, as in Excel, LibreOffice and Gnumeric. `XNPV` reads the empty
  date the same way. Flows that find no rate, and flows of one sign, now
  say `#NUM!` in the message, as Excel names them.
- **`XNPV` gives `#NUM!` for TRUE or FALSE typed among its values or
  dates**, as the maintainer's Excel does and as it already did for text:
  `XNPV(0.1,{-100,TRUE,40},{45306,45366,45473})` was -60.72.
- **`DDB` gives `#NUM!` for a factor of 0 or below (FALSE and an empty cell
  among them) and for a negative cost or salvage**, as Excel's page says
  and Excel gives: `DDB(10000,1000,5,2,0)` was 0 and `DDB(10000,-1000,5,2,1.5)`
  2100. `VDB` still takes a factor of 0, as Excel does (3600).
- **`MODE` and `MODE.SNGL` leave out TRUE and FALSE typed as an argument**,
  as Excel does: `MODE(TRUE,TRUE,2)` was 1 and is `#N/A`.

- **XMATCH and XLOOKUP's next smaller and next larger take every item in Excel's order of types.** `XMATCH(10, {1,"z",TRUE}, 1)` is 2 (the next larger is the text "z") and `XMATCH(FALSE, {1,"a",TRUE}, -1)` is 2; both were #N/A, as only items of the lookup value's kind were looked at.
- **XLOOKUP of a row against a column's values is #VALUE!, as in Excel.** `XLOOKUP(4, {1,2,4,7,9}, {4;1;9;2;7})` paired the third item of a row with the third of a column and gave 9.
- **ROWS and COLUMNS of `OFFSET` of a LET name bound to a row give its shape.** `LET(x, {1,2,3}, ROWS(OFFSET(x, 0, 0)))` is 1 and its COLUMNS 3; they were 3 and 1.

- **Text handed on stays text to `N`, `ISNUMBER`, `ISTEXT` and `TYPE`, a
  date's shape or not: `LET(x, "2024-01-15", N(x))` and
  `N(INDEX({"2024-01-15","x"}, 1))` are 0, as in Excel.** They gave 45306,
  the day number. Text typed in the formula, or made by `&` or a text
  function, is now text also when a `LET` name, `IF`, `CHOOSE`, `IFS`,
  `SWITCH`, `INDEX`, `VLOOKUP`, `HLOOKUP`, `XLOOKUP`, `SORT`, `UNIQUE`,
  `FILTER` or a `LAMBDA` parameter hands it on. A date from `DATE`, `EDATE`
  or the model keeps its day number.

- **A serial below 0 is no date, a fraction of a day included: `YEAR(-0.5)`,
  `MONTH(-0.5)`, `DAY(-0.5)` and `EDATE(-0.5, 0)` are `#NUM!`, as `YEAR(-1)`
  is.** The fraction was cut before the sign was read, so -0.5 was taken for
  day 0 and gave 1899, 12, 31 and 0. Excel has no day before day 0,
  1900-01-00 (its DATE page), and a date shown from a negative serial is now
  its number. The refusal now names Excel's code, `#NUM!`.
- **Nothing is after 9999-12-31: `YEAR(2958466)` and `EDATE(2958465, 1)` are
  `#NUM!`.** They gave 10000 and the text +10000-01-31; Excel's last date is
  9999-12-31, serial 2,958,465.

- **Text that reads as a number is left out of `SUM`, `COUNT`, `AVERAGE`
  and the other aggregates, as Excel leaves out any text in a range or an
  array.** On a column `x, "3", y` `SUM` was 3 and is 0, `COUNT` 1 and 0,
  `AVERAGE` 3 and #DIV/0!, `MAX` 3 and 0, `COUNTIF(t, ">2")` 1 and 0;
  `SUM({1,"3",2})` was 6 and is 3, and `SUM(UNIQUE({2;"2";2;3}))` 7 and 5.
  The conditional functions' sum ranges and comparisons leave it out too.
  A date written as text is still its day number, and text typed as an
  argument (`SUM("3", 1)`) or met by an operator (`"3" + 1`) is still read
  as its number. A column a workbook gives as `n/a, 100, 200` keeps its
  numbers as numbers since `forge import` writes it as a column of more
  than one kind (ADR-095), so its sum stays 300.
- **`forge export` writes an aggregate over a column of text with digits
  and no date as a live formula** (`SUM`, `COUNT`, `AVERAGE`, `MAX`, `MIN`
  and the like, and `COUNTIF` with a comparison to a number), now that
  Forge and Excel both leave that text out; it was written as Forge's value.
- **Arithmetic reads text as `VALUE` does: `"50%"+1` is 1.5, `"$5"+1` 6
  and `"1,000"+1` 1001, as in Excel.** They were refused. A tab or a
  no-break space around the number is still no number.

- **Text that is no number, given where a function takes a number or a
  flag, is #VALUE!, as in Excel.** `ROUND(2.345,"x")` was 2,
  `PMT("x",12,1000)` read a rate of 0, `PMT(0.05,12,1000,100,"TRUE")` a type
  of 0, `LEFT("apple","x")` "a", `HLOOKUP(4,{1,2,4,7,9},1,"x")` 4,
  `YEARFRAC(...,"")` a basis of 0 and `TEXTJOIN(",","x",...)` ignored its
  flag; each is #VALUE! now, as is `""`. Numeric text is still its number
  (`ROUND(2.345,"1")` 2.3). `VDB(10000,1000,5,1,3,2,"x")` read
  its no_switch as FALSE (3840) and is #VALUE! too, and so is `RANDARRAY`'s whole_number of text.

- **`forge bootstrap` takes `percentile_value: 0` and `100`, and says when it is missing or not used.** `statistic: percentile` with `percentile_value: 0` or `100` was refused as outside 0 to 100, though they are the minimum and the maximum (1 and 9 on 1, 2, 4, 9, as `PERCENTILE.INC` and R's `quantile(type = 7)`); `statistic: percentile` with no `percentile_value` gave the median in silence, and `percentile_value` with another statistic did nothing. Both are now refused with a message.

- **A row formula reads a whole column wherever Excel reads a range: `=RANK(n, n)` ranks the column, and `=NPV(0.1, flows)` discounts it.** In a table's column, `RANK(n, n)` gave 1 in every row, `n / PRODUCT(n)` gave 1, `LARGE(n, 1)` gave each row's own value, and `NPV(0.1, n)` discounted each row on its own, all with no message. The same functions over another table's column (`NPV(0.1, d.n)`, `IRR(d.c)`, `CONCAT(d.t)`, `TEXTJOIN("-", TRUE, d.t)` and `COUNTA`, `PRODUCT`, `LARGE`, `SMALL`, `RANK`, `AND`, `OR`, `XOR`) were refused with a row-count mismatch. A lone argument of `COUNTA`, `PRODUCT`, `AND`, `OR`, `XOR` and `CONCAT`, `NPV`'s values, `TEXTJOIN`'s text, the array of `LARGE`, `SMALL`, `IRR` and `MIRR`, `RANK`'s ref and `XNPV`'s and `XIRR`'s values and dates are now the whole column (ADR-058's addendum of 2026-12-17). With several arguments each is still the row's value: `=PRODUCT(price, units)` and `=AND(a > 0, b > 0)` work row by row, as before. In `AND`, `OR`, `XOR` and `CONCAT` only a bare name is the column: `=AND(n > 1)` still tests each row. `forge export` writes such an argument as the column's range, and writes `IRR` in a row formula as Excel's `IRR` over it, where it wrote the values. Found by the audit lane.

- **`forge simulate` no longer prints an input's value as 0 when its runs
  cannot tell it from 0.** An input whose estimate was under three standard
  errors was printed as 0, which reads as "not worth finding out": on a
  rescue plan at 5,000 runs an input worth about 262 was printed as 0. It
  now prints the most it may be worth, "under about 512, which 5,000 runs
  cannot tell from 0" (its estimate plus three standard errors), and the
  JSON, the MCP tool and Studio give the same as `under`. An input the
  objective does not read, or one that never changes the choice, is still
  worth 0 (ADR-083's addendum of 2026-12-17).

- **The drivers' ranks end when a sample is NaN or infinite.** Ranking a
  sample that held a NaN or an infinity never ended, so a program that
  embeds Forge's Monte Carlo engine, and gives it an output with such a
  value, hung. The ranks are now R's `rank()`: an infinity ranks as the
  number it is, and a NaN after every number. `forge simulate` itself
  never reached it: Forge refuses a formula or a distribution whose result
  would overflow.

- **Forge Studio shows the results of an included file.** On the bagel
  shop, the Model tab's `costs.yaml` line showed the loaded wage as "—";
  it now shows 21.28 (18.50 × 1.15). A scenario that sets an included
  input (the bagel's `flour_shock`) now shows its figure on that input's
  card, 1.70 and not the file's 1.15.

- **Date text before 1900-03-01 is the day `DATE` gives it.** A date
  written as text before 1900-03-01 was read a day late:
  `="1900-01-01" + 0` and `=VALUE("1900-01-01")` gave 2, and
  `="1900-02-28" + 0` gave 60, where `DATE(1900, 1, 1)` is 1 and
  `DATE(1900, 2, 28)` is 59, as Excel's `DATE` page counts. Text now
  reads through the same rule as `DATE`; from 1900-03-01 on nothing
  changes.

- **The release's homebrew job sees the formula's pull request merge.** Its
  wait step asked `gh pr view` for a field `gh` does not have
  (`isInMergeQueue`), so it read the state as unknown for 140 minutes and
  skipped the install check after rc.51. It now reads the pull request with
  `gh api`, and a check fails on any `--json` field of `gh pr view` that
  `gh` does not list.

<a id='changelog-10.0.0-rc.51'></a>
## [10.0.0-rc.51] - 2026-12-16

This candidate fixes wrong answers: a function of one value given an array now works on each item and an error in one item no longer spoils the rest (ADR-094), ACCRINT takes its eighth argument `calc_method` and gives Excel's figure, an imported column may mix numbers, text and true/false, and an imported date is its day number. `forge simulate` is faster and measured against NumPy. The two weeks of `docs/STABILITY.md` start again at this candidate.

### Added

- **A ninth post, `docs/posts/how-forge-is-built.md`, records how Forge is built:** the first long session, the gap, the lanes and the orchestrator, from the repository's own history. It lives in `docs/posts/`, listed apart from the eight questions.

- **A name that names nothing under IFERROR, IFNA, TYPE or an IS function
  is named.** `=IFERROR(nothing_here, 7)` is still 7, as in Excel (the
  name is the error `#NAME?`, which IFERROR replaces), but `forge
  calculate` and `forge validate` now warn that `nothing_here` names
  nothing, so a misspelt name under `IFERROR(..., 0)` is no longer a silent
  0. calculate's JSON gives the warnings in `warnings`.
- **ISNONTEXT**, TRUE for anything that is not text: a number, a date, a
  logical value, an empty cell or an error, as Excel's ISNONTEXT page says.
  It reads each value of an array, as ISTEXT does. Forge has 206 functions.

- **`scripts/metrics.py` and `docs/METRICS.md`: numbers about how Forge is built.** The script measures, from git history, the roadmaps and the validation folders alone, the merged pull requests per week and lane, the roadmap items done and in backlog per lane, the wrong answers filed and fixed, the files that check against outside oracles and the releases with their dates; the page prints them with the commit they were measured at, says how each is counted and lists what is not measured yet (cost, tokens, CI run counts) and the limits (one maintainer, a hobby project, parts done by hand).

- **The blog posts of `docs/posts/` are published under `/blog/` of Forge Studio's site.** `scripts/posts-site.sh` builds an index, a page for each post and a sitemap with pandoc; `pages.yml` adds them to Studio's deployment (a second Pages deployment would have replaced Studio), and `posts.yml` publishes the site again, with the latest release's Studio, when a post changes on `main`. `validation/repo` builds the real posts in every run and reads each link and the sitemap as a crawler does.

- **CI runs the Excel input sweep.** `validation/sweep/excelin.py` (4,446 cases, every function on booleans, numeric text, dates with a time of day, each optional argument) runs after the generated cases in the Formulas vs Gnumeric job and fails on a difference `known.py` does not name.

- **ISERR**, TRUE for an error other than #N/A, as Excel's IS functions
  page says. Forge has 207 functions.

- **Forge Studio and any browser caller can run `elasticity`.** `forge_elasticity`
  was an MCP tool but missing from forge-wasm, so the browser answered "unknown
  tool". It ranks an output's inputs by the % the output moves per 1% more of each.

- **A column of data may hold numbers, text and true/false together, each
  cell as its kind, as a sheet column does: `v: ['n/a', 100, 200]`.** It
  was refused ("Expected Text, found Number"). `SUM` of it is 300, `COUNT`
  2 and `COUNTA` 3, as in Excel; `null` among them is an empty cell. Model
  format 5.7.0 reads it (ADR-095), an earlier format is told so, and
  `forge upgrade --to 5.7.0` gives a file that has one the format it needs.

### Changed

- **Where INDEX gives a reference (in ROW, COLUMN or OFFSET), a row of 0 is
  the whole column**, as Microsoft's INDEX page says:
  `MAX(ROW(INDEX(d.a, 0)))` is the column's last row. INDEX's value of row 0
  stays refused, since a scalar formula holds one value. A name LET binds to
  a column is that column, as Excel's LET binds a reference:
  `LET(r, d.b, COLUMN(r))` is 2.
- **`forge export` writes OFFSET of a table column as Excel's own formula**,
  `OFFSET('d'!$A$2:$A$6, 1, 0)`, where it wrote OFFSET's value.

- **`forge import` reads an Excel table's structured references and a whole column of a table's sheet.**
  A sheet `Sales` holding the table `SalesTbl` (A1:D4) and a Summary sheet with
  `=SUM(SalesTbl[revenue])` was imported with the total as a value, 165, listed
  as `unsupported name 'SalesTbl'`, so the model stopped following its inputs.
  It is now `=SUM(sales.revenue)`. `Table[column]`, `Table[[#Data],[column]]`
  and, in a row of the table, `Table[[#This Row],[column]]` and `Table[@column]`
  are read; so is a whole column (`Sales!D:D`, `D:D` on the table's own sheet)
  inside `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `PRODUCT` and `MEDIAN`, which
  leave out the header's text. `COUNTA(Sales!A:A)` counts the header too, so it
  stays a value with its warning, as do `[#All]`, `[#Headers]` and `[#Totals]`.

- **The pages name `MC.Exponential(mean)` and `VARIANCE_STATUS`'s `"revenue"`.** `docs/FEATURES.md`, `docs/MCP.md`, `docs/FPA-PREDICTION-METHODS.md`, the guide's page on how likely and the skill's reference list the exponential distribution, whose argument is the mean, not R's rate (`rexp(n, 0.1)` is `MC.Exponential(10)`). `docs/FEATURES.md`'s `VARIANCE_STATUS` bullet names its three choices (a threshold, `"cost"` or `"revenue"`) and the error for other text, with cases that `validation/repo` calculates.

- **The Homebrew formula reaches `main` as a pull request, not a push.** The release's `homebrew` job opens it with the token of a GitHub App, queues it, and ends when it has merged; `install` then installs from `main` as a user does. `main`'s ruleset takes no push from a job. `Formula/forge.rb` alone counts as pages for what a change holds (`scripts/hook_changes.sh`), so the formula's pull request runs the light checks.

- **The job that writes `docs/FUNCTIONS.md` after a merge no longer pushes to `main`.** It fails when the page on `main` differs from what `forge functions --json` gives, so a pull request carries the page it changes (`functions_md_is_what_ci_writes` already checks that before the merge); `main`'s ruleset takes no push from a job.

- ADR-092 has an addendum: the Gnumeric, R and games checks of `validation.yml` gate `main` through `CI passed`, by `ci.yml` calling that workflow.

- The architecture pages name the root finder's files and the search's steps (page 09), `forge elasticity` beside the other analyses, and 25 MCP tools (page 06); page 14 says forge-wasm's tool list lacks `forge_elasticity`.

- **`forge export` writes `<`, `>`, `<=` and `>=` on plain text as
  formulas, where it wrote their values with a warning.** Forge orders text
  as Excel does since E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER, so a column of
  words or of codes kept as text (`"02139"`), and text written in the
  formula, compare the same in the workbook when each text is ASCII letters,
  digits and spaces. Other text is still written as a value: a date written
  as text, text the formula makes or chooses, and letters beyond plain
  ASCII, which Excel orders by its collation.

- **The function catalog no longer calls `CONCATENATE` an alias for `CONCAT`.** `forge functions` and `docs/FUNCTIONS.md` say it joins its texts, each item of an array alone, where `CONCAT` joins a range into one text, as Excel does.

- **The Excel lesson and `docs/FEATURES.md` say what `forge import` reads of an Excel table.** `docs/guide/excel.md` has a section on a workbook with tables: the structured references and whole columns read as formulas of the model, and the ones that stay a value with a warning (`[#All]`, `[#Headers]`, `[#Totals]`, `COUNTA` of a column, a bare column, a totals row). Both pages say it needs the release after 10.0.0-rc.50.

- **`docs/FEATURES.md`'s Results and `forge simulate --help` say what each printed statistic is.** The standard deviation is the sample's (n - 1: Excel's `STDEV.S`, R's `sd()`), the percentiles are Excel's `PERCENTILE.INC` (R's `quantile` type 7) with P0 and P100 the minimum and the maximum, a threshold's probability is the share of draws that meet it, the drivers are Spearman's rank correlation with tied ranks averaged, and the workbook's `Output_Samples` lets a reader check a figure in Excel.

- **A run that a newer push cancels no longer ends with a red `CI passed`.** The gate and the mutants jobs ran under `always()`, so in a cancelled run they still started, saw their needs cancelled and failed, which mailed a failure for a head nobody waits for. They run under `!cancelled()` now: a failed or skipped job in a live run still fails the gate.

- ADR-020 has an addendum: what a `real_options:` section refuses, and the tree centred on the forward where its probability would leave 0 to 1. Page 13's rows say the two keys are refused.

- ADR-054 has an addendum: Forge orders text as Excel does, and the export writes ordered text live where it is plain.

- **CodeQL, the diagram check and the expected-values check run in the merge queue, and `docs/SESSIONS.md` says how to queue a pull request.** The page drops the rule on what is new on `main` since a pull request's run: the queue builds on the newest `main`.

- **`docs/SESSIONS.md` says when a lane session clears:** at about 200,000 tokens of context, never past 300,000, with its handoff as its last message.

- **`forge simulate` is faster: 1.7 times on the examples, 1.2 times on a
  model of 1,000 rows**, with every figure it prints and writes the same,
  draw for draw. A model with no game and no network no longer reads every
  formula's words again in each draw, looking for a game's or a network's
  result. `validation/bench/monte_carlo.py` times it against NumPy.

- **`forge audit` on a file of a model format before 5.6.0 says that `expect:` needs 5.6.0.**
  The line "No expect: in this file; forge validate cannot say the results are the
  ones you meant" sent a user to write an `expect:` that, before 5.6.0, is only a
  group named expect. It now says `expect: needs model format 5.6.0 (forge upgrade --to 5.6.0)`;
  the audit's JSON has `expect_needs_upgrade: true` there.

- **`forge --help` and `forge schema --list` say that format 5.7.0 takes an empty cell (`null`) among text in a column:** both listed only `decision:` for 5.7.0. <!-- test: the_list_says_5_7_0_takes_an_empty_cell_among_text -->

- **The MCP server's instructions point to the forge-modelling skill:** an agent that has the skill among its skills is told to read it before the first tool, since it says what a question needs and what an answer ends with. <!-- test: the_instructions_point_to_the_forge_modelling_skill -->

- **The JSON schemas take only `steps: 2` in a tornado, as `forge tornado` does:** an editor now flags `steps: 3`, which Forge refuses, in every format from 5.0.0 and in the VS Code extension's copies. <!-- test: the_schema_takes_only_two_steps_in_a_tornado -->

- **Forge Studio shows a name under `IFERROR` that the model does not hold as a warning.**
  `=IFERROR(nothing_here, 0)` is 0, as in Excel, and `forge calculate` warns that
  `nothing_here` names nothing; Studio showed the 0 and no warning, so a typo stayed
  a silent fallback. The status now says "1 warning" and the sheet names it.

- **The Bootstrap section of `docs/FEATURES.md` describes what `forge bootstrap` does.** It needs 2 observations, not 30; has no `--statistic` or `--compare` and no `BOOTSTRAP.Mean()`; and shows the keys `-o` writes and the figures of a run.

- **`docs/FEATURES.md` says format 5.7.0 lets a column of text hold an empty cell.** `null` among text is an empty cell, as among numbers since 5.3.0; a column of dates or of true and false still refuses it.

- **The Real Options section of `docs/FEATURES.md` names the inputs each option needs.** A table gives defer, expand, contract and abandon their inputs and bounds, the example has a contract option, `monte_carlo_iterations` is said to be refused, and an abandon's rule of thumb is its salvage value. The checks are in the release after `10.0.0-rc.50`.

- **The skill says every figure of an answer comes from a command, an aside included.** A fresh agent had typed a break-even of 288 grooms a month from its own sum, where `forge break-even` gives it.

- **The skill's reference and the decision-tree example write out the first line of the answer to "what is a test worth at most"** (the tree's value with the test free, less the best choice without it) and say not to work out a test that is never wrong unless asked. Fresh agents had led with the 1,000,000 ceiling.

- **`docs/posts/waiting.md` explains the abandon rule of thumb.** The 110,000 is the salvage itself: selling pays only below what the sale brings.

- **`docs/SESSIONS.md` says the engine lane archives each swarm coder session** once its pull request has merged and its result is reported, at the end of every swarm.

- **`docs/SESSIONS.md` has a section on working as a swarm:** children clear at about 200,000 tokens, each gets its item's own model and effort, briefs are short, and the coordinator names each child "Forge swarm agent N: workstream".

- **A lane session loads less when it starts.** The checks CI runs moved from `docs/SESSIONS.md` to `docs/SESSIONS-CI.md`, read when a check fails and before the first push of a change to code, and `docs/SESSIONS.md` says to read a roadmap item by its id and never the whole file.

### Fixed

- **A function of one text given an array works on each item, as in
  Excel.** `LEN`, `UPPER`, `LEFT`, `MID`, `FIND`, `TEXT` and the other
  functions of one text read an array as one text, its printed form: with a
  column of eight one-letter texts, `SUM(LEN(d.t))` was 24, the length of
  `[b, A, a, B, c, b, C, a]`, and is 8; `SUMPRODUCT(--(UPPER(d.t) = "B"))`
  was 0 and is 3; `LEN({"hello"})` was 7 and is 5.
- **A function of one number given an array works on each item, as in
  Excel.** `MOD`, `ABS`, `ROUND`, `INT`, `SQRT`, `SIN` and the other
  functions of one number refused an array: `SUM(MOD({1;2;3}, 2))` was
  "MOD requires numbers" and is 2, and
  `FILTER(SEQUENCE(10), MOD(SEQUENCE(10), 2) = 0)` keeps the even numbers.
  Two arrays pair up item by item, and a single value goes with each item.
  `CONCATENATE`, a function of one value in Excel, gives one text per item
  of an array where it joined them all as `CONCAT` does.
  An item whose result is an error still fails the whole formula, naming
  the item, as Forge cannot yet keep an error inside one item. So that no
  answer is wrong in silence, `ISNUMBER`, `ISERROR`, `IFERROR` and the other
  functions that read an error as an answer refuse such an item's error
  until then (roadmap E-ERROR-IN-AN-ITEM):
  `SUMPRODUCT(--ISNUMBER(FIND("B", UPPER(d.t))))` (Excel 3) and
  `SUM(IFERROR(SQRT({4;-1}), 0))` (Excel 2) are refused.

- **`COUNTUNIQUE` keeps a number and the same digits as text apart:** `COUNTUNIQUE({1;"1"})` is 2, as Excel's `ROWS(UNIQUE({1;"1"}))`. <!-- test: countunique_keeps_a_number_and_its_text_apart -->
- **`ISFORMULA` of a name that `LET` binds answers for what it is bound to:** `LET(calc, 5, ISFORMULA(calc))` is `#VALUE!` and `LET(r, inputs.calc, ISFORMULA(r))` is TRUE, not the cell spelt like the name. <!-- test: a_let_name_bound_to_a_value_is_no_cell_with_a_formula -->
- **`IF`, `IFS`, `CHOOSE` and `SWITCH` read a volatile condition once:** a `TRUE` typed in is counted whichever way `RAND()` fell. <!-- test: a_volatile_choice_is_read_once_and_types_the_value_by_it -->
- **`UNIQUE` and `COUNTUNIQUE` take "a" and "A" as one value, as Excel does:** `COUNTUNIQUE({"a";"A"})` is 1, and `UNIQUE` keeps the first spelling. Excel gives `ROWS(UNIQUE({"a";"A"}))` 1 (maintainer's Excel on iOS, 2026-12-12). `forge export` writes `COUNTUNIQUE` of a text column as `ROWS(UNIQUE(..))`, without `EXACT`. <!-- test: unique_ignores_the_case_of_text_and_keeps_the_first -->

- **OFFSET gives the block its height and width name, moved down and across
  the table's columns as `forge export` lays them out.** It gave one value,
  the reference's at the row offset, and read its columns, height and width
  for nothing: `SUM(OFFSET(d.a, 0, 1))` was 10 where Excel gives 15,
  `SUM(OFFSET(d.a, 1, 0))` 20 where Excel gives 140 (the empty cell below
  the table), and a height or width of 0 or a move left of column A was
  read as 10 where Excel gives #REF!. A negative height counts up and a
  negative width left, as the maintainer's Excel does. A block wider than
  one column is refused, since Forge has no two-dimensional values
  (ADR-064), but ROWS and COLUMNS of it are answered. A formula column OFFSET reaches before it is
  calculated is refused, never read as empty.
- **ROW and COLUMN read the reference INDEX and OFFSET give.**
  `ROW(INDEX(d.a, 3))` and `COLUMN(OFFSET(d.a, 0, 2, 1, 1))` were refused
  with "ROW needs a table column"; they are 3 (Excel's 4, less the header
  row) and 3.
- **INDIRECT reads a formula column or scalar.** `SUM(INDIRECT("d.k"))` of
  a formula column was refused with "cannot resolve 'd.k'": the formula was
  calculated before the column its text names. The text given to INDIRECT is
  now a name the formula reads, and a scalar whose OFFSET moves across a
  table, or whose INDIRECT builds its text, is calculated after the formula
  cells it may reach (but those that read it back).

- **`forge goal-seek` and `forge break-even` answer the input itself when
  its output is already at the target, and take `--min` equal to `--max`
  when that value is the answer.** y = x - 5 at its input 5 answered
  5.0000283 after 19 steps, and `--min 5 --max 5` was refused.
- **`forge goal-seek` and `forge break-even` find a root past a pole, and
  are not stopped by a value where the model does not calculate.**
  1 / (x - 5) = 2 from the input 3 is 5.5 (it said No solution found);
  SQRT(x) - 1 = 0 with `--min -100` is 1 (it stopped with SQRT of a
  negative number at -100); 1 / (x - 5) = 0 on 0 to 10 is No solution
  found, naming the pole near 5 (it stopped with a division by zero at the
  midpoint). A crossing where the model does not calculate is refused
  naming the value. <!-- test: a_root_past_a_pole_is_found -->
- **`forge decision-tree --vary` gives a tie region's two ends where the
  choices' values meet, to 15 digits.** They were where the values came
  within the engine's tie tolerance: 3.8e-10 off, and 7.7e-6 off with
  every value of the tree a millionth as large.
- **`forge goal-seek` and `forge_goal_seek` refuse a tolerance below 0.**
  `--tolerance=-1` was taken, and an exact answer printed
  "Error: 3.5e-14 (tolerance: -1)".

- **XMATCH and XLOOKUP's next smaller and next larger no longer read TRUE and FALSE as 1 and 0:** `XMATCH(1.5, {TRUE, 0.5}, -1)` is now 2 and `XLOOKUP(1.5, {TRUE, 0.5}, {10, 20}, -9, -1)` 20, as in Excel. <!-- test: a_logical_is_not_a_number_for_the_closest -->
- **XMATCH and XLOOKUP find the next smaller or larger text:** `XMATCH("bb", {"a", "c", "b"}, -1)` is now 3, comparing text without regard to case, as Excel does. <!-- test: blind_cases_of_the_closest_text -->
- **XMATCH and XLOOKUP over an empty array give `#CALC!`:** `XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}), -1)` was `#N/A` and is now `#CALC!`, as Excel for iOS gives. <!-- test: an_empty_lookup_array_is_calc_error -->

- **Mutants on the diff ran no shard on a pull request, so it failed every pull request that has a mutant.** The shard job sat downstream of `queue-mutants`, which a pull request skips, and GitHub skipped the shards with it. The shards now run whenever the plan found a mutant.

- **`forge simulate`'s Std Dev (and the same figure in `-o`, the workbook's
  Summary sheet and `forge_simulate`) is the sample standard deviation,
  n - 1, as Excel's STDEV.S and R's `sd()` give it.** It divided by n: two
  draws 2162.3353543389 and 5131.1820183991 gave 1484.42, and STDEV.S gives
  2099.29 (the gap over the square root of 2). One draw has no standard
  deviation and prints as not a number, where it printed 0.
- **`forge break-even`, `forge goal-seek` and their MCP tools no longer say
  "Solution found" for an output that jumps over the target.** A machine of
  1,000 for each 300 units makes the profit +200 at 300 units and -800 just
  above it: the command printed a break-even of 300 and exited 0. It now says
  the output jumps from 200.00 to -800.00 near 300, and exits 1; the tools
  answer `converged: false` with the input and output on each side
  (`sides`). <!-- test: an_if_that_steps_over_zero_has_no_break_even -->
- **`forge decision-tree` refuses a probability outside 0 to 1, and a branch
  with both `value:` and `next:`, and names an unnamed node by its id.**
  Probabilities of -0.4 and 1.4 sum to 1 and were rolled back to 140; a
  branch with a value and a next dropped its subtree; an unnamed node was
  printed as nothing.
- **`forge sensitivity` and `forge tornado` refuse one input named twice,
  and `--vary2` without `--range2` (or the other way round).** `--vary x
  --vary2 inp.x` printed a grid whose rows were equal, and a tornado of `x`
  and `inp.x` drew two bars for one input.

- **An array keeps its rows and columns.** A row constant `{1,2,3}` is one
  row of three, `SEQUENCE(2, 3)` and `RANDARRAY(3, 2)` are tables of rows
  and columns, and a row stays a row after an operator or a `LET` name:
  `ROWS({1,2,3})` is 1 (it was 3), `COLUMNS({1,2,3})` 3 (it was 1),
  `ROWS(SEQUENCE(2, 3))` 2 (it was 6), `COLUMNS(SEQUENCE(1, 4))` 4 (it was 1)
  and `ROWS(RANDARRAY(3, 2))` 3 (it was 6), as in Excel.
- **`SEQUENCE` fills its first row first: `INDEX(SEQUENCE(2, 3), 2, 1)` is 4
  and `INDEX(SEQUENCE(2, 3), 1, 3)` 3, as in Excel.** They were 2 and 1.
- **`INDEX(array, row, column)` reads the column of a row however it arrives:
  `INDEX({1,2,3} * 2, 1, 3)` is 6, `INDEX(-{1,2,3}, 1, 2)` -2 and
  `LET(x, {1,2,3}, INDEX(x, 1, 3))` 3, as in Excel.** They were #REF!.
  Given one number, `INDEX` of a table of more rows and columns gives its
  whole row, as Excel's INDEX page says.
- **`UNIQUE` and `SORT` work by rows, as in Excel: `SUM(UNIQUE({1,2,1}))` is
  4 and `INDEX(SORT({3,1,2}), 1)` 3, since a row constant is one row.** They
  were 3 and 1. `SORT`'s `sort_index` picks the column the rows are sorted
  by, and one past the array's columns is #VALUE!.
- **`FILTER` with an include as wide as the array keeps its columns:
  `COLUMNS(FILTER({1,2,3,4}, {1,0,1,0}))` is 2, as in Excel.** It was 1. An
  include that is neither a column of the array's rows nor a row of its
  columns is #VALUE!, as in Excel, where Forge paired the items it could.
- **`SUMPRODUCT({1,2,3}, {1;2;3})` is #VALUE!, as in Excel: its arrays must
  have the same rows and columns.** It was 14.
- **`SORT` sorts text, logical values and empty cells, and keeps every
  row: numbers first, then text without regard to case, then FALSE and
  TRUE, then empty cells, as measured in Excel.**
  `SORT({"b";2;TRUE;1;"a";FALSE})` is 1, 2, a, b, FALSE, TRUE (it was 0, 1,
  1, 2), `ROWS(SORT(t))` of the text b, a, B, c is 4 (it was 0) and of 1,
  empty, 3, empty 4 (it was 2).
- **`UNIQUE` gives an empty cell back as 0: `COUNTA(UNIQUE(t.v))` of 1,
  empty, 1, 2 is 3, as in Excel, where a formula never gives an empty
  cell.** It was 2.
- **Two arrays of as many items in other shapes do not pair up:
  `SUM(SEQUENCE(2, 3) * SEQUENCE(3, 2))` is #N/A, as in Excel.** It was 91.
  An array of one row (or column) is repeated along a table of as many
  columns (or rows), as in Excel: `SUM(SEQUENCE(2, 3) * {1,0,1})` is 14.
- **A row and a column make a table under an operator, as in Excel:
  `SUM({1,2,3} + {10;20;30})` is 198 (11 12 13 / 21 22 23 / 31 32 33).** It
  was 66: Forge paired them item by item.

- **`<`, `>`, `<=` and `>=` put a logical value above every number, as
  Excel does: `TRUE > 100` and `FALSE > 1E300` are TRUE.** Both were FALSE,
  as Forge read TRUE as 1 and FALSE as 0; the exported workbook said TRUE.
- **`<`, `>`, `<=` and `>=` keep text as text, as Excel does: `"2" > 2` is
  TRUE, `"10" < "9"` is TRUE and `"a" < "B"` is TRUE.** Text that spelled a
  number was ordered as that number, so a column of codes kept as text
  (`"02139"`, `"10001"`, `"9"`) gave `zip > "1"` TRUE for all three where
  Excel gives FALSE, TRUE, TRUE; other text was refused. Every number is
  below every text, every text below FALSE, and FALSE below TRUE; two texts
  compare by their letters without case; a date is still its day number,
  and an empty cell is 0 beside a number, "" beside text and FALSE beside a
  logical value. <!-- test: a_column_of_codes_kept_as_text -->

- **AND, OR and XOR read a date in a range as its day number, which is
  TRUE, as Excel reads a date cell.** `AND(g.d)` over a column of dates
  was `#VALUE!` (the dates were read as text and left out); it is TRUE, and
  `XOR(g.d)` over two dates FALSE.
- **`forge export` writes a date read as a condition as the date cell.**
  `IF(d, 1, 2)`, `IFS`, `AND`, `OR`, `XOR` and `NOT` of a date were written
  over the date's text, `IF(TEXT(YEAR(A2)*10000+..., "0000-00-00"), 1, 2)`,
  which is `#VALUE!` in Excel where Forge gives 1; they are `IF(A2, 1, 2)`,
  and a whole date column given to `AND` is its range.
- **`forge export` writes a `DATE` before 1900-03-01 as the number it is
  in Forge.** `ISNUMBER(DATE(1900, 1, 1))` is TRUE in Forge and was FALSE
  in the workbook, which read the date's text.
- **`forge export` writes `SWITCH` of a date against plain text live.**
  `SWITCH(d, "x", 1, 2)` was written as its values; it is 2 in Forge and
  in the workbook.
- **`DATE` before 1900-03-01 gives Excel's serial, and YEAR, MONTH and DAY
  read a serial below 61 as Excel does.** `DATE(1900, 1, 1)` was 2 and is
  1 (Excel's day 1 is 1900-01-01), `DATE(1900, 2, 28)` 59, `DATE(1900, 2,
  29)` 60 (the 29 February 1900 Excel counts) and `DATE(1900, 1, -1)`
  `#NUM!`; `DAY(1)` was 31 and is 1, `DAY(60)` 29, `YEAR(0)` 1900.

- **`forge export` writes an included file with uncertain inputs at plan.**
  An included file with an `MC.*` input was written uncalculated: a value it
  read from a file it includes was left empty, and each of its formulas was
  cached as 0. `examples/bagel/bagel_simulate.yaml`'s workbook, recalculated
  by LibreOffice, gave a year's profit of 68,978.97 where
  `forge calculate --plan` gives 786.32; it now gives 786.32, and
  `costs.Scalars` holds the four prices of `costs.yaml`.
- **A formula of an included file that reads a file it includes is written as
  its value and says why.** The list said "unknown name '@base.…'" and the
  cell was left empty; the cell holds the value, and the list says the
  workbook has sheets for the model's own includes only.

- **An empty cell inside a column of text is imported as an empty cell,
  not as the text "".** On a sheet column a, (empty), b,
  `ISBLANK(INDEX(t.name, 2))` was FALSE and `COUNTIF(t.name, "<>")` and
  `COUNTIF(t.name, "*")` were 3, where Excel gives TRUE, 2 and 2, and
  `forge export` wrote the cell back as text. A column of text may now hold
  `null`, an empty cell, in model format 5.7.0, as a column of numbers can
  from 5.3.0 (ADR-059); `forge import` writes 5.7.0 for one, and an earlier
  format is told which one has it.

- **ISNUMBER, ISTEXT, ISLOGICAL, ISBLANK and N read each value of an
  array, as Excel does.** `SUMPRODUCT(--ISNUMBER({1,"a",3}))` is 2 and
  `SUM(N({1,2}))` 3; each read the array as one value and gave 0 and 1.
  `INDEX(ISNUMBER({1,2}), 1)` is TRUE and `INDEX(N({1,2}), 1)` 1, as a cell
  of the maintainer's Excel shows. TYPE still reads an array whole (64).
- **N of a date is its day number.** `N(DATE(2024,1,15))` is 45306, and so
  is N of a date input or of a date column's cell; it was 0. `forge export`
  writes it over the date cell, so the workbook gives 45306 too. Text
  typed in the formula is still text: `N("2024-01-15")` is 0, as in Excel.
- **ISFORMULA of a LET or LAMBDA name bound to an IF or CHOOSE reads the
  choice once.** With a volatile condition,
  `LET(a, IF(RAND() < 0.5, inputs.calc, inputs.price), ISFORMULA(a))` drew
  the condition a second time, so half the time it answered for the
  other cell.
- **A date is a number to ISNUMBER, ISTEXT and TYPE, as in Excel.**
  `ISNUMBER(DATE(2024,1,15))` is TRUE, `ISTEXT` FALSE and `TYPE` 1, as the
  maintainer's Excel gives them, and the same for a date input and a date
  column's cell; they were FALSE, TRUE and 2. `forge export` writes each
  over the date cell. Text typed in the formula, or made by `&` or a text
  function, is still text (`ISTEXT(DATE(2024,1,15) & "")` is TRUE).
- **ISFORMULA of a value written in the formula is refused.** Excel refuses
  `=ISFORMULA(5)` as a formula (the maintainer's Excel for iPhone): it needs
  a reference. Forge gave FALSE; it now stops with `#VALUE!: ISFORMULA
  needs a reference`. A name, a cell or a LET name bound to one work as
  before.

- **`MODE` and `MODE.SNGL` read a value typed into them as Excel does.** `=MODE("a", 1, 1)` is `#VALUE!` (it was 1), `=MODE("2", 1, 2)` is 2 and `=MODE(TRUE, 1, 2)` is 1 (both were `#N/A`). A reference's text and logical values stay left out.
- **`XNPV` with text typed among its values or dates is `#NUM!`, as Excel gives.** `=XNPV(0.1,{-1000,"600"},{45000,45182})` was -427.85; a date column of a model is read as before.
- **`MODE` leaves numeric text inside an array out, as Excel's page says.** `=MODE({"2","2",1,1})` is 1 (it was 2). A date column still counts as its day numbers.
- **`XNPV` and `XIRR` give `#VALUE!` for a date that is not valid, as Excel's pages say.** `=XNPV(0,{1,2},{40000,2958466})` was 3; day 0 to 2958465 (9999-12-31) are dates. The length-mismatch message of `XNPV` now carries `#NUM!`.

- **`forge real-options`' binomial tree values an option at a low volatility,
  a high rate or few steps.** Where the Cox-Ross-Rubinstein probability of an
  up move left 0 to 1, the tree gave 0, 5.57E101 or inf: a defer of 10 years
  at a volatility of 1% gave 0.0 where it is worth 39.35 (100 - 100 e^(-0.5)),
  a contract at a volatility of 0.01% gave 5.57E101 where it is 10.07, and a
  defer at a rate of 100% on 2 steps gave 90.99 where it is 63.21. There the
  tree is now centred on the forward, whose probability is always in 0 to 1;
  where Cox-Ross-Rubinstein's is in 0 to 1, the tree is as before.
- **A defer of no wait (`max_deferral: 0`) by Black-Scholes is the payoff of
  investing now, not NaN.**
- **An option's impossible or missing input is refused, naming the option and
  the field, where it was valued in silence:** an `expansion_factor` below 1,
  a `contraction_factor` outside 0 to 1, a negative `exercise_cost`,
  `salvage_value` or `max_deferral`, a defer with no `exercise_cost` or
  `max_deferral`, an expand or a contract with no `exercise_cost`, an abandon
  with no `salvage_value`, and two options of one name (one was dropped).
- **An abandon option's rule of thumb no longer abandons a project worth more
  than its salvage.** It said to exercise below 1.2 times the salvage (`value <
  $120` for a salvage of 100); an American put is exercised only below its
  strike, so the rule is now below the salvage.
- **Real options' `monte_carlo_iterations`, which did nothing, is refused,
  saying why:** `method: monte_carlo` is a tree of 200 steps.
- **A tornado's `steps` other than 2, which did nothing, is refused, saying
  why:** a tornado calculates each input at its low and its high.

- **A scalar whose formula gives TRUE, FALSE or a number in quotes keeps
  it, as a cell of Excel does.** With `hit: =sales > 100`, `=IF(hit = TRUE,
  1, 0)` is 1, `SUM(hit, 10)` is 10, `COUNT(hit)` is 0 and `ISLOGICAL(hit)`
  TRUE; with `code: ="5"`, `code = "5"` and `ISTEXT(code)` are TRUE. Forge
  held the scalar as 1 or 5 and gave 0, 0, 11, 1, FALSE and FALSE, where the
  exported workbook gave Excel's answers. Arithmetic still reads TRUE as 1
  and "5" as 5. `forge calculate` prints TRUE or FALSE and its JSON is
  `true` or `false` (or the text); the model file keeps 1 or 0, as its
  format has no logical value. <!-- test: a_scalar_keeps_its_logical_value_and_its_text -->
- **A scalar that holds TRUE, given as a criterion, meets the TRUE cells:**
  `COUNTIF(t.b2, want)` with `want: =TRUE` over `[TRUE, 1, FALSE, 0, TRUE]`
  is 2, as in Excel. It was 1, the number 1 only; SUMIF and the other
  conditional functions alike.
- **Text as a condition is read as Excel reads it.** `IF("x", 1, 2)`,
  `IF("1", 1, 2)`, `IF("", 1, 2)`, `NOT("x")` and `IFS("x", 1, TRUE, 2)`
  are #VALUE!, and `AND`, `OR` and `XOR` leave out typed text that is not
  TRUE or FALSE: `AND(TRUE, "x")` is TRUE and `AND("x")` #VALUE!. Forge
  read such text as FALSE, or "1" as TRUE, with no message. "TRUE" and
  "FALSE" written as text are still those values.
- **Text with spaces around a number is that number, as in Excel,
  Gnumeric and LibreOffice:** `" 5" + 1` is 6 and `VALUE(" 5 ")` 5. Both
  were refused. <!-- test: text_with_spaces_around_a_number_is_that_number -->

- **`INDEX(range, 0)` is the whole column, and `INDEX(range, row, 0)` is the row's value, as in Excel.** `=SUM(INDEX(d.v, 0))` over 1 to 5 was refused with "row_num 0 must be >= 1"; it is 15.

- **An error in one item of an array stays in its item, as in Excel.**
  `SUM(IFERROR(1/{1;0}, 0))` is 1 (it was 0: IFERROR read the whole array
  as one error), `SUM(IFERROR(SQRT({4;-1}), 0))` is 2, and
  `SUMPRODUCT(--ISNUMBER(FIND("B", UPPER(d.t))))`, the usual way to count
  the cells that hold a text, counts them, where Forge refused it. The IS
  functions, IFERROR, IFNA, COUNT, COUNTA, IF, INDEX and ROWS read an
  item's error there, MATCH of several values keeps each one's #N/A in its
  item, and CHOOSE, LET, a LAMBDA's call, IFS and SWITCH hand it on; `SUM`, `AVERAGE` and every
  other function meet it as the formula's error, naming the item (ADR-093).
- **Text that is no logical value in an array condition is #VALUE! in its
  item, as in Excel**: `SUM(IF({"x", TRUE}, 1, 0))` is #VALUE!, where Forge
  read "x" as FALSE and gave 1. <!-- test: an_array_condition_reads_text_by_the_same_rule -->
- **Arrays given to a function of one value pair up by row and column, as
  in Excel**: a row with a column makes a table (`MOD({7;8;9}, {2,3})` is
  three rows of two), and past an array's rows or columns an item is #N/A:
  `SUM(IFNA(MOD({1;2;3}, {1;2}), 7))` is 7, where Forge refused two lengths.

- **`N(DATE(2023, 12, 31))` is 45291 after `forge export` and `forge import`,
  as before them and in Excel, and `ISNUMBER` and `TYPE` of a `DATE` stay
  TRUE and 1.** `forge import` writes the `DATE(...)` call back, not its text
  `"2023-12-31"`, which these functions read as text (N gave 0).

- **Every function that reads a date reads a serial below 61 as the day
  `DATE` gives it.** `DATE(1900, 2, 27)` is Excel's serial 58, but DAYS360,
  DATEDIF, YEARFRAC, EDATE, EOMONTH, WEEKDAY, WEEKNUM, ISOWEEKNUM, WORKDAY,
  NETWORKDAYS, the securities functions and `TEXT` read it as the days since
  1899-12-30, a day early: `DAYS360(DATE(2028, 6, 3), DATE(1900, 2, 27),
  FALSE)` was -46177 and is -46176, as LibreOffice and Gnumeric give, and
  `TEXT(1, "yyyy-mm-dd")` was 1899-12-31 and is 1900-01-01. Serial 0 is
  1899-12-31, Excel's 1900-01-00; serial 60, the 29 February 1900 Excel
  counts, is no day of the calendar and `#NUM!` there but in YEAR, MONTH and
  DAY. Days between dates and weekdays are the calendar's, as both engines
  count them (1900-01-01 is a Monday, Excel's Sunday).
- **EDATE, EOMONTH and WORKDAY give a day before 1900-03-01 as Excel's
  serial, as `DATE` does.** `EDATE(DATE(1900, 1, 1), 1)` was the text
  1900-01-31 and is 32 (1900-02-01). A day before 1900-01-00, Excel's day
  0, is `#NUM!`, as Gnumeric gives: `EDATE(DATE(1900, 8, 27), -8)` is
  1899-12-27.

- **`ACCRINT` takes its eighth argument, `calc_method`, as Excel does.** `ACCRINT(DATE(2008,4,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, TRUE)` is 7.222222222 and was the error "requires 6-7 arguments"; FALSE gives the figure of TRUE where Excel was measured (`ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2009,9,1), 0.1, 1000, 2, 0, FALSE)` is 150 in Excel for iOS, as TRUE is).
- **`ACCRINT` on basis 1 (actual/actual) measures a last, part period against the period before it, as Excel does.** `ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 1)` is 58.15217 in Excel for iOS; it was 58.28729.

- **The schema's description of a game's `payoffs:` is whole:** it stopped at "with three or more players it must" and now ends "use the count form, and the table form there is refused" (ADR-073), in the 5.5.0, 5.6.0 and 5.7.0 schemas and their copies for the VS Code extension. <!-- test: the_payoffs_description_ends_with_the_rule_for_three_players -->

- **`forge import` keeps each cell of a sheet column of more than one kind
  as its kind.** A note among numbers (100, n/a, 200) was imported as 0,
  so `COUNT` was 3 and `AVERAGE` 100, where Excel gives 2 and 150; the
  numbers of a column that starts with text were imported as the text
  "100" and "200", and those of one that starts with TRUE as FALSE. The
  column is now mixed, in model format 5.7.0, and `forge export` writes each
  cell back as its kind. A cell that holds an error is its text, with a
  warning that names it.

- **`forge import` keeps an empty cell among logical values empty.** A
  sheet column TRUE, (empty), FALSE was imported as TRUE, FALSE, FALSE, so
  `ISBLANK` of the empty cell was FALSE, `COUNTA` 3 and
  `COUNTIF(..., FALSE)` 2, where Excel gives TRUE, 2 and 1, and
  `forge export` wrote the cell back as FALSE. The column is now mixed, its
  empty cell null, in model format 5.7.0, which reads `[true, null, false]`
  (ADR-095's addendum); an earlier format is told so.
- **`forge export` writes an uncertain column of an included table as its
  plan values with its formula in a note and a line in the export's list.**
  It was written as plain numbers with neither, so a reader took it for
  fixed inputs; and when the main model did not calculate, a formula that
  read the column was cached as 0. A column `s: '=MC.Normal(1, 0.1)'` in an
  included file is now 1, 1, and `m: '=s * n'` over n 1, 2 is 1, 2, at any
  depth of include.

<a id='changelog-10.0.0-rc.50'></a>
## [10.0.0-rc.50] - 2026-12-11

Wrong answers against Excel fixed, and valid inputs that were refused: a formula may start with `+` (`=+5` is 5); text that is no number typed into `SUM` and the other aggregates is `#VALUE!` (`=SUM("a", 1)` was 1); `AND`, `OR` and `XOR` over only empty cells and text are `#VALUE!`; `COUNTIF(range, "=")` counts only empty cells; `ISREF` and `ISFORMULA` answer for their argument; a name bound by `LET` is not read as the scalar of the same name; `COLUMNS`, `UNIQUE`, `FILTER` and `SORT` follow Excel on their arguments; `forge goal-seek` and `forge break-even` find a root at a bound, from the input's own value, or below 0; and `VARIANCE_STATUS` takes `"revenue"`. A model that relied on one of the old answers gives a different one from this release on. New: `MC.Exponential(mean)` and `forge elasticity`.

### Added

- **`MC.Exponential(mean)`, for waits, times to failure and the gaps between events.**
  It takes the mean, in the value's own units as Forge's other distributions
  do, not R's rate: `rexp(n, 0.1)` and Excel's `EXPON.DIST(x, 0.1, TRUE)` are
  `MC.Exponential(10)`. A mean of 0 or below is refused, naming the
  conversion. Its plan figure is its mean (ADR-091). Forge has 205 functions.

- **`forge elasticity FILE --output-var <variable>` ranks the inputs of an output by elasticity.**
  Elasticity is the percent the output moves for 1% more of an input, at the
  values in the file: it has no unit, so inputs in dollars, units and rates
  share one scale, and it needs no range for each input as `forge tornado`
  does. It is calculated 1% either side of the input, `(Y(1.01 x) - Y(0.99 x))
  / (0.02 Y)`, for each scalar with a value and no formula that the output
  reads, and ranked by size, largest first. An input at 0, a date, or an
  output at 0 has none: its row says so and is listed last. `--format json`,
  `--plan` for a model with `MC.*` inputs (refused without it), the MCP tool
  `forge_elasticity` (25 tools now) and the REST route `POST /api/v1/elasticity`
  (ADR-091).

### Changed

- **A distribution called with nothing between its parentheses names the arguments it takes.**
  `MC.Normal()` says `MC.Normal requires 2 arguments: (mean, stdev)`; it said
  `Invalid argument: cannot parse float from empty string`. An argument that
  is not a number names the distribution: `MC.Normal: invalid argument: ...`.

- **A row where every argument of `AND`, `OR` or `XOR` is empty or text is now `#VALUE!`, as in Excel, where it was FALSE.** `=IF(OR(opt_a, opt_b), 1, 0)` over a row with both cells empty fails that column; wrap the arguments in `N()` or fill the cells to keep the old answer. A text typed into the call is read as before.

- **`docs/FEATURES.md` gives the rule of each of Forge's own functions.** `VARIANCE_STATUS` counts anything within 1% of the budget as on target (`=VARIANCE_STATUS(101, 100)` is 0), `VARIANCE_PCT` divides by the size of the budget and is an error for a budget of 0, and `BREAKEVEN_UNITS` and `BREAKEVEN_REVENUE` say when they are errors. A table of 22 formulas is calculated by `validation/repo`. The comment in `examples/variance.yaml` says the same.

### Fixed

- **`COLUMNS` works out its argument, as `ROWS` does.** `COLUMNS(1/0)` and
  `COLUMNS(NA())` gave 1, and `COLUMNS(UNKNOWNFN(1))` and
  `COLUMNS(UNIQUE({1,2,1}, TRUE))` passed `forge calculate` and
  `forge validate`, so a typo inside `COLUMNS` was never reported. The
  argument's error is now the answer (`#DIV/0!`, `#N/A`), and a refusal or an
  unknown function is reported as anywhere else, as in Excel and LibreOffice.

- **`forge export` writes a text cell that holds `""` as text, not as no
  cell.** A text column with `""` in a row (`t: ['', 'x', 'y']`) was written
  with no cell there, so the workbook read it as empty: `ISBLANK` TRUE and
  `ISTEXT` FALSE in Gnumeric and LibreOffice, where Forge, as Excel's ISBLANK
  page says of a cell that holds text, gives FALSE and TRUE, and `COUNTA` 2
  where Forge gives 3. It is written as the formula `=""`, which every engine
  reads as text of length 0, and `forge import` reads it back as `""`. A
  formula row that gives `""` caches `""` for a viewer that does not
  recalculate, where it showed 0.
- **A text that holds `""` is text to `COUNTIF`, `SUMIF`, `MATCH` and the
  other criteria, as in Excel.** Forge read it as no cell, so that it agreed
  with the workbook `forge export` wrote. On `t: ['', ' a  b ', 'Banana',
  'date', 'x', 'Hello World']`, `COUNTIF(t.t, "*")` is 6 (was 5): Excel's
  COUNTIF page says `*` matches any sequence of characters, the empty one too.
  `MATCH("*", t.t, 0)` is 1 (was 2), `COUNTIF(t.t, "<=b")` 2 (was 1) and
  `COUNTIF(t.t, "<>")` 6 (was 5), as Gnumeric and LibreOffice give on the
  exported workbook.
- **`COUNTIF(range, "=")` counts only the empty cells, not a cell that
  holds `""`.** It counted both, as `COUNTIF(range, "")` rightly does;
  Excel for iPhone, measured by the maintainer on 2026-12-10, gives 0 for
  `"="` on a cell that holds `""` among apple, Banana and x, where Forge gave
  1. <!-- test: measured_by_the_maintainers_excel -->

- **`FILTER` and `SORT` give `#VALUE!` for the arguments Excel refuses.**
  `SUM(FILTER({1;2}, {"a";1}))` gave 2 and `SUM(FILTER({1;2}, {"a";"b"}))`
  gave 0, dropping the rows whose include was text; and `SORT` with a
  `sort_index` of 0 or below sorted by the first column. Text in `include` and
  a `sort_index` below 1 are now `#VALUE!`, as in Excel and LibreOffice. A
  negative second argument no longer sorts descending: it is Excel's
  `sort_index`, which is never negative.

- **`ISREF` and `ISFORMULA` answer for their argument, as in Excel.** Both were always FALSE. `ISREF(inputs.price)` and `ISREF(g.b)` are TRUE, `ISREF(5)` FALSE; `ISFORMULA(inputs.calc)` and `ISFORMULA(g.k)` are TRUE for a scalar and a column whose value a formula gives, `ISFORMULA(inputs.price)` FALSE.

- **A name that `LET` binds or `LAMBDA` takes as a parameter is not a reference to the scalar or column of the same name.** `t.x: =LET(x, 2, x * 3)` and `=LAMBDA(x, x * 3)(2)` were refused as a circular dependency, a column `x: =LAMBDA(x, x * 3)(a)` as a read of the row above, and `t.y: =LET(z, 2, z * 3)` beside `t.z: =t.y + 1` as scalars that depend on each other; they are 6, 6, 3 and 6, 6 and 7.

- **`AND`, `OR` and `XOR` leave a range's empty cells and text out, and give `#VALUE!` when a range holds no logical value, as in Excel.** `AND(g.a)` on 1, empty, 3 was FALSE (TRUE), `AND(g.t, TRUE)` over a text column FALSE (TRUE), and `AND(g.t)`, `OR(g.t)` and `XOR(g.t)` FALSE (`#VALUE!`).

- **The text `NaN`, `inf` or `infinity` is a word, not a number, as in
  Excel.** A range that held one, as `=IF(n > 3, "NaN", n)` on 4, 1, 2 does,
  made `SUM` refuse with `#NUM!: SUM has no result for these arguments`; it
  now leaves the word out, as Excel's SUM page says of text in a range, and
  gives 3. A criterion or a number read from text does not take them for
  numbers either; `VALUE("NaN")`, which reads text its own way, was already
  `#VALUE!`.

- **`forge goal-seek` and `forge break-even` (and their MCP tools) take a root that lies on `--min`.** With profit = 5,000 - fixed, `--vary a.fixed --min 5000 --max 6000` answered 6,000 with exit 0; it is 5,000 (hand; R's `uniroot` gives 5000). An end already at the target is the answer, in the commands, the tools and `forge insights`.
- **Without bounds the search uses the input's own value, and says what it tried.** A price of 10 between the roots of -50 p^2 + 1300 p - 7500 was refused as "does not cross"; the lower root, 8.64110105645933, is found, with or without `--min 0 --max 30`. When every point tried is on one side of the target the message says so and what to give, and it names a division by a result that passes zero only when the output does grow without bound.
- **`forge goal-seek` finds an answer below 0 for a positive input.** 4,000 - fixed is 5,000 at -1,000 (hand); the search stopped at 0.
- **A negative number after `--value`, `--min`, `--max`, `--range` and `--range2` is accepted** by goal-seek, break-even and sensitivity; the parser cut `-500` to `-5`.

- **Text that is no number, typed into SUM, AVERAGE, MAX, MIN, PRODUCT, MEDIAN or STDEV, is `#VALUE!`, as in Excel: `=SUM("a", 1)` was 1.** A reference's text is still left out, and COUNT and NPV still ignore such text. A formula that gave `""` to blank a value, such as `=SUM(IF(x > 0, x, ""), 1)`, is now `#VALUE!` where the `""` is chosen: write 0, or leave the cell out.
- **`VARIANCE_STATUS` refuses a third argument that is neither a number nor "cost", and reads a typed TRUE or "0.5" as the threshold.** `=VARIANCE_STATUS(80, 100, "costs")` was -1 (unfavorable) and is an error that names the two choices; `TRUE` and `"0.5"` give 0.
- **IF, IFS, CHOOSE and SWITCH are typed by the result they give: `=SUM(IF(TRUE, TRUE, flag), 1)` is 2, as in Excel.** It was 1 when `flag` was a name beside the TRUE.

- **A formula may start a term with `+`, as in Excel: `=+5` is 5, `=+-2^2` and `=2+-+-2` are 4.** They were refused with "Unexpected token".

- **`UNIQUE` keeps a number and the same digits as text apart, as Excel does.**
  `ROWS(UNIQUE({1;"1"}))` gave 1, because 1 and `"1"` were one value to it;
  Excel gives 2 (measured in Excel for iPhone), as its `=` does (`1="1"` is
  FALSE). <!-- test: unique_keeps_a_number_and_its_text_apart -->

- **`VARIANCE_STATUS` takes a threshold, `"cost"` or `"revenue"` as its third argument, and any other text is an error that names the three.** `=VARIANCE_STATUS(80, 100, "costs")` was -1 (unfavorable), read as no argument at all; it is now `#VALUE!`. `"revenue"`, in any case, is the default written out, so `=VARIANCE_STATUS(90, 100, "revenue")` is still -1. `forge export` writes the call the same way, and no longer writes `"0.5"`, `TRUE` or other text as a formula with the 1% band (it writes the value), and `forge functions` shows the third argument.

<a id='changelog-10.0.0-rc.49'></a>
## [10.0.0-rc.49] - 2026-12-10

One wrong answer against Excel fixed: a row formula that gives text or a logical value in some rows keeps each row's kind, so on `n: [4, null, 1, 2]` the column `=IF(n > 3, "big", n)` is `big, 0, 1, 2` with its numbers as numbers (`COUNT` 3, where it was 2), and `=IF(n > 3, TRUE, n)` sums to 3, not 0. A model that mixes words or `TRUE` with numbers in one formula's column gives a different answer from this release on. CI's mutants job now runs a large diff in shards, in minutes.

### Changed

- **docs/FEATURES.md no longer gives a count of the Gnumeric cases
  LibreOffice judges.** It said 70; the suite has 196, and the figure moves
  with every spec.

- **CI reads what a pull request changed from the commit it tests, not from `main` as it is when the job starts.** A pull request merged before CI's first job ran was read as changing nothing, so counted as pages alone, and its tests, coverage and mutants were skipped (#756). The changes job and the mutants job now diff the merge commit against the base it was made on, and an empty list of paths runs every job.

- **The skill tells an agent to label each number it makes up** with
  `source:` and `validation_status: ESTIMATED`, and to end a model it wrote
  with an `expect:` of what it checked by hand (format 5.6.0). The guide's
  first lesson shows the two lines `forge audit` now ends with, inputs with
  no source and no `expect:`, and what each asks.

- **CI's mutants job runs a large diff in minutes, not hours.** A first job counts the mutants on a pull request's lines in `src/` and runs them in one job per 20, at most 8, side by side; the check Mutants on the diff is green when every shard is. Each mutant first meets the tests of its own file's module rather than its whole folder's, and only a survivor meets every test. Each process is capped at 6 GB, so a mutant that loops while it allocates fails its test instead of shutting the runner down. #722's 78 mutants, which had run 2 hours 35 minutes and lost the runner, take 15 minutes.

### Fixed

- **A row formula that gives text in some rows keeps its numbers as numbers,
  as Excel does.** On `n: [4, null, 1, 2]`, `m: '=IF(n > 3, "big", n)'` was
  stored as the text `"big", "", "1", "2"`: `ISNUMBER(INDEX(d.m, 3))` was
  FALSE, `MATCH(1, d.m, 0)` `#N/A` and `COUNT(d.m)` 2. Each row now keeps the
  kind of value its formula gave, and the empty cell gives 0, so the column is
  `big, 0, 1, 2`, and those are TRUE, 3 and 3, as in Gnumeric and LibreOffice.
  A column whose first row gave `TRUE` turned its numbers into true and false
  (`=IF(n > 3, TRUE, n)` summed to 0, where Excel gives 3), and a column whose
  first row gave a number was refused at its first text (`row 2: result is
  not a number`); both now hold each row as it is. `forge export` writes each
  row as its kind, and writes live a formula that reads a column of words and
  numbers. <!-- test: a_text_first_row_keeps_the_other_rows_numbers_as_numbers -->

<a id='changelog-10.0.0-rc.48'></a>
## [10.0.0-rc.48] - 2026-12-09

One wrong answer against Excel fixed: a `LET` or `LAMBDA` name bound to a typed value counts as that value would typed in its place, so `LET(x, TRUE, SUM(x, 1))` is 2 and not 1, and `LET(n, "700", NPV(0.1, -1000, n))` keeps its flow of 700. A model that binds `TRUE` or a number written as text to a name and sums, counts or discounts it gives a different answer from this release on. `forge audit` now names the inputs with no `source:` and a file with no `expect:`, and `MC.Lognormal` warns only when its sd is under 2.

### Added

- **`forge audit` names the inputs that say no `source:`, and a file that pins no result.**
  After the dependency tree it prints `Inputs with no source: a, b, c (3 of 5)`
  (with `, 2 labelled ESTIMATED` when some are) and, for a file with no
  top-level `expect:`, `No expect: in this file; forge validate cannot say
  the results are the ones you meant`. They are lines, not failures. The
  audit's JSON (`forge_audit`, `/api/v1/audit`) carries `input_count`,
  `inputs_without_source`, `estimated_inputs` and `no_expect`. An input is a
  scalar of the file itself with a value and no formula.

### Changed

- **`MC.Lognormal` warns of a logarithm's mean and sd only when the sd is under 2.**
  `MC.Lognormal(12, 5.9)` no longer warns, and so no longer suggests the
  conversion `MC.Lognormal(5.894e12, 2.135e20)`: a logarithm's sd over 2 is a
  spread of a factor of 7.4 or more, and those arguments are as plausible as
  a value's own mean and sd. `MC.Lognormal(4.6, 0.47)` still warns.

- **The skill says how to calculate one case of an uncertain input**: a
  scenario that sets it, with `forge calculate --plan --scenario`, since
  `forge edit --set` refuses an `MC.` input; and a break-even is
  `forge break-even`, certain or not.
- **The YAML reference says what the figures under a `--vary` switch tell**,
  and what a range where two choices are worth the same looks like.

- **The YAML reference shows a rival who answers next month**: the month's
  game, a tournament of it with `tit_for_tat`, `always_cooperate` and
  `always_defect` and a `continuation:` read from an input, the answer as
  each plan's `match.<yours>.<rival>` rather than the ranking, and
  `forge break-even` on the continuation for the chance at which the answer
  changes.

- **The Studio tour shows the answer card**: the guide says the Model view
  opens on the answer, and its price picture is taken again with the card
  showing `year.profit` after the change.

- **A pull request of pages and roadmaps alone skips CI's jobs that build, test or measure the code.** A first job, What the change holds, reads the pull request's paths: when every one is Markdown at the top or under `docs/`, a roadmap or a changelog fragment that no test of the code names, those jobs conclude skipped, and the build, the repository's checks and the VS Code extension's test still run. A push to `main` runs every job. Markdown under `examples/`, `skills/` or `studio/` now counts as code for the git hooks too, as tests walk those folders.

### Fixed

- **A `LET` or `LAMBDA` name bound to a typed value counts in `SUM`,
  `COUNT`, `NPV` and the other value lists, as the value would typed in
  its place: `LET(x, TRUE, SUM(x, 1))` is 2 and
  `LAMBDA(x, SUM(x, 1))(TRUE)` is 2.** Both were 1, and
  `LET(n, "700", NPV(0.1, -1000, n))` dropped the flow of 700: every name
  was read as a reference to a cell, whose logical values and text are left
  out. A name bound to a reference (`LET(x, INDEX(t.b, 1), SUM(x, 1))`),
  or to an array, is still a reference, and leaves its TRUE out.
- **A `LAMBDA` called where it is written hands on what it is given, and
  `IFS` and `SWITCH` are read by the values they can give:
  `SUM(IFS(FALSE, 0, c, TRUE), 1)` is 2 when `c` is a cell.** It was 1: a
  condition, or a value `SWITCH` matches, that was a reference made the
  call's typed result a reference too.

- **`--plan`'s help names the figure each distribution is planned at.** It
  said "its distribution's likeliest value", but a Normal or Lognormal is
  planned at its mean (`MC.Lognormal(100, 50)` at 100, where its mode is
  71.55) and a Uniform at its midpoint. It now says the mode for Triangular
  and PERT, the mean for Normal and Lognormal, the midpoint for Uniform and
  the likeliest value for Discrete.

<a id='changelog-10.0.0-rc.47'></a>
## [10.0.0-rc.47] - 2026-12-09

Two wrong answers against Excel fixed. A column's or an array's `TRUE` and `FALSE` are left out of `SUM`, `COUNT`, `AVERAGE` and the other aggregates: `SUM` of a column of `true, false, true` is 0 and not 2. And `INDEX` reads its column argument: `INDEX({1,2,3}, 1, 3)` is 3 and not 1. A model that sums or counts a column of logical values, or gives `INDEX` a column number, gives a different answer from this release on; write `SUM(--(n > 3))` to count the rows where a comparison holds. `MC.Lognormal` now warns when its arguments look like a logarithm's mean and sd, as R's `rlnorm` takes them.

### Added

- **`forge validate`, `forge simulate` and the MCP and REST results warn when an `MC.Lognormal` looks like a logarithm's mean and sd.** `MC.Lognormal(mean, std_dev)` takes the value's own mean and sd, where R's `rlnorm` and Excel's `LOGNORM.INV` take the logarithm's, so `MC.Lognormal(4.6, 0.47)`, meant as a median near 100, drew values near 4.6 with no word. The arguments can be right, so it is a warning, not an error: for a mean under 20 and either an sd under 1 or an sd under half the mean, it names the input and the value that has that mean and sd as its logarithm's (`MC.Lognormal(111.1, 55.24)`). `MC.Lognormal(100, 50)` says nothing. The result carries it as `warnings`, and `forge validate` still passes.

### Changed

- **Studio's decision-tree card shows a tie region and what each choice is worth either side of a switch.** A switch that begins a tie read as a plain change at its start; it now reads, for a tie of two ways, `"early" up to 20.00%, "early" or "late" (worth the same) up to 50.00%, "late" above`, and a line under each row gives the two choices' values a step before and after it.

- **A commit of pages and roadmaps alone is checked in a minute and a half, not 4 to 8.** The pre-commit hook runs only what the change can fail: the Markdown lint and the repository's checks for a page, a roadmap or a changelog fragment; formatting, clippy and the repository's checks for code. The tests of the code run in a new pre-push hook, when the branch changes code. CI still runs every check on every pull request. A checkout made before this change copies the hooks once: `cp .cargo-husky/hooks/* .git/hooks/`.

### Fixed

- **`INDEX` reads its column argument.** `INDEX({1,2,3}, 1, 3)` is 3 (it
  was 1): a row constant is indexed by its column number, as in Excel. A row
  or column past the array is `#REF!`: `INDEX({1,2,3}, 2, 1)` (it was 2),
  `INDEX({1;2;3}, 1, 2)` and `INDEX(t.v, 3, 2)` of a table column (each was a
  value of the first column). Forge has no two-dimensional values (ADR-064),
  so any array but a row constant is one column, and a column number past 1
  is `#REF!` with a message that says so. A row or column number that is
  text, such as `"x"`, or negative is `#VALUE!` (text was read as 1).

- **A column's or an array's `TRUE` and `FALSE` are left out of `SUM`,
  `COUNT`, `AVERAGE` and the other aggregates, as in Excel.** `SUM` of a
  column of `true, false, true` is 0 (it was 2), `COUNT` 0 (3), `AVERAGE` is
  `#DIV/0!` (0.667), and `SUM({1,TRUE,2})` is 3 (4). `SUM(n > 3)` is 0, as
  Excel's `SUM(A1:A3 > 3)`: write `SUM(--(n > 3))` to count. The same holds
  in `MAX`, `MEDIAN`, `STDEV`, `VAR`, `MODE`, `LARGE`, `SMALL`,
  `PERCENTILE`, `QUARTILE`, `RANK`, `GEOMEAN`, `IRR`, `NPV`, `CORREL`,
  `SLOPE`, and the ranges summed or averaged by `SUMIF`, `AVERAGEIF`,
  `MAXIFS` and the rest. `COUNTIF(col, 1)` no longer counts `TRUE`, and
  `COUNTIF(col, TRUE)` no longer counts a 1. `TRUE` typed into the list
  (`SUM(1, TRUE)`) still counts, and so, for now, does a number written as
  text in a column (roadmap E-RANGE-NUMERIC-TEXT).

<a id='changelog-10.0.0-rc.46'></a>
## [10.0.0-rc.46] - 2026-12-09

A wrong answer against Excel fixed: `TRUE` and a number in quotes typed as a function's argument count, so `SUM(1, TRUE, "5")` is 7 and not 1, and `NPV(0.1, -1000, TRUE, 500, "700")` is -54.50 and not -495.87. A model that types either into a function gives a different answer from this release on. The two weeks of `docs/STABILITY.md` start again from this candidate. `forge decision-tree --vary` reports a range where two choices tie as one switch with both its ends, where it gave one end and hid the change of policy at the other. Each pull request's changes to the engine are now also tested by mutation.

### Added

- **A fix for a wrong answer carries a test whose figure comes from outside Forge.** AGENTS.md has the rule: 100% coverage says which lines ran, not that an answer is right, and every wrong answer found on 2026-12-07 was in code already fully covered. Each entry under `### Fixed` in a changelog fragment now names its test (`<!-- test: name -->`), and the repository checks fail when it names none or one that does not exist.

- **A guide page for the modeller who brings a workbook from Excel** (`docs/guide/excel.md`). It exports the bagel shop with `forge export`, reads what Excel cannot hold from the list the command prints, imports the workbook with `forge import`, shows what comes back as formulas and what as values (an uncertain input comes back as its plan value), changes the price with `forge edit`, calculates, and exports a workbook again. Every command is run by the guide check.

- **Each pull request's changes to the engine are tested by mutation.** A new CI job changes each line a pull request changes in `src/` (a `<` to `<=`, a `+` to `-`) and fails when no test notices, so a test that only runs the code no longer passes for one that checks its answer (ADR-090).

- **`forge decision-tree --vary` says what each switch is worth.** Each switch carries the decision's value at it and what its two choices are worth a step (0.001) either side: `value`, `before` and `after` in the JSON, and two lines under each printed switch, so how much the choice matters either side of the point needs no second run.

### Changed

- **The register of known risks names the audit lane's first findings.** Page 16 has rows for `TRUE>100`, which Forge gives as 0 where Excel's order of types gives 1, for `XMATCH` and `XLOOKUP` reading `TRUE` as 1, and for the R specs of scenarios, variance and break-even, which load no test. ADR-090 says blind cases before a merge are built.

- **The register of known risks is read against 10.0.0-rc.45.** Page 16 of the architecture docs has rows for the twenty-five Excel functions Forge does not know, for full coverage not showing that an answer is right, and for `forge validate`'s warning on a file of games alone, which reads as if the file were empty.

- **The architecture pages, MAINTAINING.md and CONTRIBUTING.md name the six lanes.** The release lane makes the releases, the audit lane runs the agents' trials and checks answers from outside, and the engine lane keeps the answers and `validation/`. Page 15's Studio path links the guide's section on starting a model of your own.

- **CONTRIBUTING.md says a fix for a wrong answer carries a test of the case reported.** The test is written first, takes its figure from outside Forge, and is named in the changelog entry. The register of known risks closes its row for the rule and keeps one open for the tests already written, whose figures are still being checked.

- **Two roadmap items on finding wrong answers that coverage misses.** A sweep compares every function with LibreOffice on booleans, numeric text, dates with a time of day, each optional argument and rows against columns; and the unit tests whose expected figure has no source outside Forge are listed and checked, the finance and lookup functions first.

- **`forge serve`'s `validate`, `calculate`, `audit`, `export` and `import` answer a failure as 422.** A file that is not there, a model that does not parse or calculate, or an export that names no model was answered 200 with `success: true` and `data.calculated: false` (or `valid`, `audited`, `exported`, `imported`), so a client that read the status took it for a result. It is now `422 {"success": false, "request_id", "error"}` with the message the MCP tool gives, as every other endpoint answers. A model that reads but does not pass its checks is still 200 with `valid: false`. A client that read `data.message` for a failure reads `error` now.
- **The same five endpoints read a body sent without `Content-Type: application/json`**, as `curl -d` sends it, where they answered a plain-text 415; a body that is not JSON is 400 and one that is not the request 422, both as JSON.
- **`forge serve`'s `export` takes the model as `file_path`**, as the other endpoints name it, besides `yaml_path`, and refuses a field it does not know (`output_path` for `excel_path`) with 422, where it answered the workbook inline and wrote nothing at the path the client gave.
- **A request without the token (`401`) or from a foreign `Host` or an origin not listed (`403`) is answered `{"success": false, "request_id", "error"}`**, as every other failure, where it was `{"error"}` alone.

- **`forge decision-tree --vary` says what happens to the node's other branches.** The line above the switches reads `Varying verdict.win (now 60.0%; verdict.lose is the rest):`, or `the other branches share the rest` for a node of more than two; `forge_decision_tree`'s description says the same, and its `vary` result names them in `others`. An agent had taken the answer for one whose chances no longer summed to 1.

- **A symmetric game of two players written with a list for each strategy (`cooperate: [3, 0]`) is refused with the form that works**: `as cooperate: {cooperate: ..., defect: ...}`, a mapping of the other player's strategies to the payoff, since a list does not say which payoff is against which. The message spoke only of the count form.

- **`forge serve --help` and FEATURES.md say that a browser page of another origin gets 403.** The help of `--cors-origin` and the Security paragraph used to present the flag as allowing CORS only; a page of another site or port, or a file opened in the browser, is refused on every route unless `--cors-origin` lists its origin.

- **The guide shows Studio's "how likely" and `forge edit --threshold`.** The Studio tour has a section on the form under a result's range and on Analyze, and lesson 5 says a threshold can be added with `forge edit --threshold` instead of by editing the YAML.

- **The pages for an agent name `forge schema --summary games`.** MCP.md's `forge_schema` table has the `section` parameter, and the AI guide, the skill's YAML reference and the README send an agent writing a game to that section's keys, a tournament's among them, which the 2 KB summary does not show.

- **The guide's Studio tour shows New model.** A section says how to start a model of your own: a group, its first input and value, then Add for the inputs and formulas that follow.

- **The skill's YAML reference and `forge examples decision-tree` say which figure answers "what is the test worth at most".** It is the tree's value with the test free less the best without it, given first and not net of the test's cost; what a test that is never wrong is worth is a ceiling, said after it if at all. Two weak-model runs of three answered with the ceiling or the net gain.

- **A change in what Forge answers now gets blind cases before it merges.** A fresh agent, given the roadmap item, its ADR and the `--help` text but not the code, writes cases whose figures come from outside Forge, and the author may not change them (`docs/SESSIONS.md`, ADR-090).

- **Forge is worked on in six lanes, not four.** The engine lane keeps the engine's answers, their speed and `validation/`; a new release lane takes the releases, CI, the supply chain and the rules sessions work by. A new audit lane checks Forge's answers from outside, against Excel's documentation, other engines and hand derivations, and runs the trials of fresh agents; it files what it finds for the lane that owns the code, and fixes nothing (`AGENTS.md`).

### Fixed

- **`TRUE` and a number in quotes typed into a function's list of values
  count, as in Excel.** `SUM(1, TRUE, "5")` is 7 (it was 1), `SUM(1, TRUE)`
  2, `COUNT(1, TRUE, "5")` 3, and `NPV(0.1, -1000, TRUE, 500, "700")` is
  -54.50, where it was -495.87: the dropped flows moved every later one a
  period earlier. The same holds in `AVERAGE`, `MIN`, `MAX`, `PRODUCT`,
  `MEDIAN`, `STDEV`, `VAR` and the other functions that take a list of
  values. A name or a column is read as before: Excel leaves its logical
  values and text out, which Forge does not yet do for a column or an
  array (roadmap E-RANGE-BOOLEANS-AND-TEXT).

- **`forge validate` checks a file of games alone.** It printed "No tables or scalars found in YAML file" and passed, so a game whose payoff names nothing passed too; now it solves the games, fails one that does not solve, and says what it found (`Found 0 tables, 0 scalars, 1 game`, then `Solved 1 game: forge game FILE shows each`). A file of a Bayesian network alone is checked the same way. A file with nothing in it still warns.

- **A tie region is one switch, with both its ends and the choices tied.** Two choices worth the same over a range of the probability were reported at one end of it, the end the tie-break by name gave, and the change of policy at the other end was hidden. Such a switch now reads `choose "early" up to 20.00%, "early" or "late" (worth the same) up to 50.00%, "late" above`, with `tied_to` and `tied` in the JSON. A decision whose choice gave way to two tied choices up to 100% reported no switch; it now reads `choose "stay" up to 10.00%, "go1" or "go2" (worth the same) above`.

### Removed

- **The file `json` at the repository's root**, a debug print committed by mistake that nothing read.

<a id='changelog-10.0.0-rc.45'></a>
## [10.0.0-rc.45] - 2026-12-08

Two wrong answers against Excel fixed: `^` groups left to right, so `=2^3^2` is 64 and not 512, and XNPV and XIRR take each date as a whole day. A model with a chain of `^` gives a different answer from this release on. The two weeks of `docs/STABILITY.md` start again from this candidate.

### Added

- **`forge schema --summary games` shows one section of a model format, two levels of keys down.** With a section name (`forge_schema` with `summary: true` and `section`), the summary prints that section's keys, required ones first with `*`, each with its full description and the names it allows, and the keys below them. For `games` that is the game played once (with `dynamics:` and its `start:`, `generations:` and `baseline:`) and the tournament (`round:`, `players:` and the built-in strategies, `rounds:`, `continuation:`, `noise:`, `self_play:`), then the four forms of a game with the template that writes each. The plain summary was one shape of game and left these out.

### Changed

- **Twelve roadmap items from a fifth round of checking Forge's answers.** Booleans and numeric text in a range are counted by SUM, COUNT, AVERAGE and the other aggregates, where Excel leaves them out; a row formula that gives text in some rows turns its numbers into text; INDEX ignores its column argument; XLOOKUP and XMATCH find no approximate text match; UNIQUE is case-sensitive and SORT of text returns nothing; ROWS and COLUMNS do not tell a row from a column; FILTER and SORT give a number where Excel gives an error. `forge export` leaves cells empty in an included file with MC.* inputs, so `examples/bagel/bagel_simulate.yaml` recalculates in LibreOffice to a year profit of 68,978.97 instead of 786.32. In `forge variance`, a budget of 0.0001 or less is treated as zero, an alert at the threshold depends on binary noise, and included scalars are never compared. `forge break-even` and `forge insights` stop within 0.0001 of the output, and give step outputs a break-even point that is not one. Every other cell of the 73 exported examples agreed with LibreOffice, 7,166 in all.

- **Three roadmap items from checking Forge's functions against Excel.** Text cannot be compared with `<` or `>`, and `INDEX(range, 0)` is refused. `forge functions` lists FILTER's `if_empty` and SORT's `order`, but Forge refuses both. Twenty-five Excel functions are missing, among them AVERAGEA, RANK.AVG and LOOKUP.

- **A roadmap item on what `forge insights --help` and FEATURES.md's variance section say.** Each describes the command differently from what it does.

- **Pages 12 and 13 say a decision tree's walks keep a stack of their own.** A chain of 100,000 nodes is walked on 2 MiB, and chance nodes nested more than 1,000 deep are refused; the two rows that filed the stack overflow as open are gone.

- **The architecture pages say what 10.0.0-rc.44 changed.** Pages 06 and 15 and ADR-087 name Studio's New model (`studio/newmodel.js`); page 09 says goal-seek and break-even keep to the bounds given, `forge simulate` refuses a model with nothing to simulate, and the bootstrap's percentile interpolates; ADR-020 notes that switch and compound options are refused, and ADR-039 that `MC.Lognormal` takes the value's own mean and standard deviation, not R's.

- **The register of known risks names every open wrong or silent answer.** Page 16 of the architecture docs has rows for the thirty or so items that the checks of Forge's answers on 2026-12-07 filed, among them dates from 1904-system workbooks, `IFERROR` across cells, `forge serve` answering a failure as 200 and the functions that differ from Excel, which now have a table of their own.

- **Each fix for a wrong answer found on 2026-12-07 now names its test.** The test must reproduce the reported case, fail on main, and take its expected figure from outside Forge. Every item also names an end-to-end case: a Gnumeric or LibreOffice spec, or a run of the command. A new roadmap item adds this as a rule in AGENTS.md, because 100% coverage does not catch a wrong answer: all of these findings were in code that was already fully covered.

- **Three function items now name their tests.** These are text comparisons and `INDEX(…, 0)`, FILTER's `if_empty` and SORT's order, and the missing Excel functions. Each names the unit test and the Gnumeric or LibreOffice case that hold Excel's answer.

- **The item on `forge insights --help` and FEATURES.md's variance section now asks for a test of each claim.** Without one, the page and the command can drift apart again.

- **`docs/FUNCTIONS.md` is checked against `forge functions --json`.** A line written there by hand fails the repository checks, where CI used to delete it after the merge.

### Fixed

- **`^` groups left to right, as in Excel: `=2^3^2` is 64.** Forge read it as `2^(3^2)` and gave 512, while Excel, LibreOffice and the workbook `forge export` writes give 64; `=2^-1^2` is now 0.25, as in Excel. A sign still binds tighter than `^` (`-2^2` is 4). A model with a chain of `^`, written or imported, gives a different answer from this release on: write `2^(3^2)` for the old one.
- **XNPV and XIRR take each date as a whole day, as Excel does.** A date with a time of day, such as one built as `start + 365.25 * k`, counted its fraction: `XNPV(0.1, {-1000, 600, 700}, {45292.7, 45658.2, 46023.9})` gave 123.7145 where Excel gives 123.6735, and XIRR on the same flows 0.188501 where Excel gives 0.188443. A flow later on the first day, which XNPV refused as before the first date, now counts as on it.

- **The test of `forge --version` accepts a commit of more than seven digits.** `git rev-parse --short=7` gives eight or more when the first seven are shared with another object, and the test then failed on a correct version line.

- **The guide's tornado section says what `forge tornado` does.** `docs/FEATURES.md` showed a `--visualize` flag that does not exist, `steps:` and an input's `base:`, which do not change the result, output keys Forge does not write, and a swing halved; it now shows `examples/tornado.yaml`, its printed diagram, the keys `--output` writes, and that a swing is the whole range. Scenario analysis takes any number of scenarios, not 2 to 10.

<a id='changelog-10.0.0-rc.44'></a>
## [10.0.0-rc.44] - 2026-12-07

Four wrong or silent answers fixed: `forge real-options` refuses switch and compound options instead of printing a value no input gives (a compound was named the best option at more than twice the most it could be worth), the bootstrap's percentile statistic interpolates as `PERCENTILE()` does, goal-seek and break-even keep to the bounds they are given, and `forge simulate` says when a model has nothing to simulate or report. The two weeks of `docs/STABILITY.md` start again from this candidate.

### Added

- **Page 07 of the architecture docs lists every check of `validation/repo`.** It now has a row for `wasm_tools.rs`, and a test fails when a new check is left out of the table.

- **A check holds the register of known risks to the roadmaps.** `validation/repo` fails when an open risk in `docs/architecture/16-RISKS.md` names a roadmap item that does not exist, or one that is done while the risk is still listed as open.

- **Forge Studio starts a model of your own.** New model, on the welcome card and on Files, asks for a group and its first input, opens the model and leaves Add open on the group for the next one.

### Changed

- **A decision tree with chance nodes nested more than 1,000 deep is refused with a message.** The optimal path indents each chance node's branches under it, so its text grows with the square of the depth (16 MB for 2,000 nested chance nodes, about 20 GB for 100,000, which would end a server out of memory). `forge decision-tree` now says `Chance nodes are nested more than 1000 deep on the optimal path` instead; a tree up to 1,000 deep is written as before.

- **Forge Studio's game editor says a refused change in a sentence.** A strategy, a player, a habit or a payoff that Forge refuses shows Forge's own first line, with the other failures folded under it, and none of the wrapping `forge edit` adds for a command line.

- **The architecture pages name Studio's refusals and its chance form.** Page 06 and ADR-087 name `studio/refusal.js`, which says a refused change in Forge's words, and `studio/chance.js`, which asks how likely a result is to pass a figure; page 15's Studio path says what a refusal shows.

- **Five roadmap items from checking Forge's answers by hand.** The bootstrap's percentile statistic is a nearest rank where every other percentile in Forge interpolates; goal-seek and break-even answer outside the `--min` and `--max` they are given without saying so; `forge simulate` reports success when a model has nothing to simulate; and four printed outputs in `docs/EXAMPLES.md` and the posts are stale, with a check to keep them current. Expected shortfall, percentiles and the probability seek matched their exact values on a skewed output.

- **Two roadmap items on switch and compound real options.** Compared with QuantLib, a compound option printed a value more than twice the most it could be worth and was named the best option, and a switch option's value depends on no input describing the switch: the engine lane is to stop printing them, and the features lane to give them the inputs a valuation needs. Defer, expand and abandon matched.

- **Five roadmap items from a second round of checking Forge's answers.** Decision trees accept probabilities outside 0 to 1 and drop the subtree of a branch that has both `value:` and `next:`; an empty table column gets a garbled message; a value of information the runs cannot tell from zero is printed as 0; `IFERROR` cannot catch an error in another cell as a spreadsheet does; and a check is to run every example in LibreOffice. The value of information, the Excel export of 56 examples, a tornado and scenarios all matched an outside calculation.

- **Six roadmap items from a third round of checking Forge's answers.** A workbook in the 1904 date system imports with every date four years and a day early; a column whose last cells are empty imports short, so the model fails `forge validate`; a scalar with no value is called an unknown name; `forge bayesian` prints a posterior of zeros for evidence that cannot happen; a YAML file Forge writes leaves `yes` and `no` unquoted, which older YAML readers take as booleans; and the games suite judges stability wrongly at a tie, so some weekly seeds would fail with no fault in Forge. Games against Gambit beyond the suite's draws, Bayesian networks solved exactly, and Studio against the native build on every uncertain example all matched.

- **Eleven roadmap items from a review of Forge's checks and first-user paths.** Samplers, exact Bayesian answers, real options against QuantLib and risk metrics against R (engine lane); a warning and a documentation fix for `MC.Lognormal`, which takes the value's own mean and standard deviation where R and Excel take the logarithm's; an exponential distribution; assumptions listed by `forge audit`; a trial of games and decisions with fresh agents; and a page on checking a reported figure without Forge.

- **Forge Studio says what a person needs, not the command that does it.** Analyze's headings are the questions (break-even, what drives it, how likely) and none starts with "Forge"; the command is named in each heading's help. A result that does not vary shows no range, and making an input uncertain keeps its card where its line is.

- **Two roadmap items for writing a game.** `forge schema --summary` is filed to show a game's tournament and dynamics keys (features lane), and the skill and the guide are filed to send a reader to `forge templates` first (manual lane).

- **The pages that name `MC.Lognormal` say which mean and standard deviation it takes.** They are the value's own, not its logarithm's as R's `rlnorm` and Excel's `LOGNORM.INV` have them, so `MC.Lognormal(4.6, 0.47)` copied from R draws values near 4.6. `docs/FUNCTIONS.md` and the forge-modelling skill's YAML reference give the conversion: R's `rlnorm(n, 4.6, 0.47)` is `MC.Lognormal(111.1, 55.24)`. `docs/FUNCTIONS.md` also converts from a median and a coefficient of variation.

- **`forge functions` says `MC.Lognormal` takes the value's own mean and standard deviation, not its logarithm's**, and so does the function list in `docs/FUNCTIONS.md`, which CI writes from it. The conversion from R's or Excel's parameters and from a median moved to `docs/FEATURES.md`, beside the distributions: CI's regeneration of `docs/FUNCTIONS.md` had deleted it, and `main`'s repository checks failed.

- **The forge-modelling skill's last step asks only for what Forge can fill in.** It asked for every number of an answer as a link to its result, but a link names a model's result at plan or in a scenario, not a simulation's chance, a break-even or a decision tree's value. It now asks for `?plan` links to the results of a model with `MC.` inputs, says how to send the answer to `forge_calculate` (its file as `file_path`, or its text as `markdown`, never both), and has the agent type what a link cannot name, with the command that gave it. Step 3 says that a model's file holds its results only after `forge_calculate` with `file_path` and without `dry_run`, and that a model with `MC.` inputs keeps none.

- **The forge-modelling skill's description says to read it before the first `forge_*` tool call**, and what the tools alone leave out (the chance across a range, the rival's reply, a choice made after a test). Over two rounds of five fresh questions, Haiku 5.5 loaded the skill in eight runs of ten, where it had loaded it in five of ten.
- **The skill's first screen says what an answer ends with**: the model file in full, what `forge validate` said, a result checked another way, and each figure as a link or with the command that gave it. Each Haiku 5.5 run that loaded the skill then ended its answer so, where none of twenty had.

- **The forge-modelling skill's YAML reference tells a test's worth from what knowing for certain is worth.** A new section, "A test that can be wrong", says that a test, survey or pilot is a chance node of the decision tree, gives Bayes' rule for the chances after each result (never the test's accuracy itself), and says that its worth is the tree's value with the test free less the best choice without it. What a test that is never wrong would be worth is the most any test could be worth, not the test's own worth. The reference's table has a row for the question, and `forge examples decision-tree`, which agents read more often than the reference, says the same in a few lines.

- **The decision-tree example says how to write a later choice.** `forge examples decision-tree`, which agents read through `forge_examples`, now says that every choice is a decision node, a later offer included (accept and refuse, never a `value:` on the chance branch, which takes the offer even when refusing pays), and that `--vary node.branch` shares what is left among the node's other branches. `forge decision-tree --help` and the forge-modelling skill's YAML reference say the latter too.

- **Three roadmap items from today's Haiku 5.5 trial rounds.** The MCP server's instructions are to point to the forge-modelling skill, which the runs without it missed. The yaml reference is to tell a test's worth (600,000 on the test-market question) from what knowing for certain is worth (1,000,000), which both rounds confused. And a choice for the maintainer: whether a decision tree should work out the chances after a test itself, which every run did by hand.

- **Ten roadmap items from checking sensitivity, tornado, scenarios, dates, financial functions, decision trees and the value of information against outside calculations.** Three are wrong answers against Excel: `^` groups right to left (`=2^3^2` is 512, Excel's 64), XNPV and XIRR keep the fraction of a date, and `TRUE` or numeric text typed as an argument is dropped. The rest are scenario probabilities used unnormalised, a `-0.0%`, a value-of-information error seven times too large under Latin hypercube sampling, unclear messages, stale tornado docs, `docs/FUNCTIONS.md` edited by hand, and `--vary` printing no values. Tornado and sensitivity figures, 92 date cases, the financial functions, 11 decision-tree switch points and the value of information all matched.

- **Three roadmap items from a fourth round of checking Forge's answers.** `forge import` writes a formula whose result is text as a formula and says it kept it, so the model it writes does not calculate; an Excel table's structured reference (`SalesTbl[revenue]`) and a whole-column reference are imported as values; and five of `forge serve`'s endpoints answer a failure as HTTP 200 with `success: true`, where the others answer 422. `forge upgrade` of 41 examples to 5.7.0 gave identical answers, Unicode names worked through calculate, export, import, MCP and REST, and the command line, MCP and REST agreed on every example compared.

- **The games lesson and the skill's reference start a game from a template.** Both now name `forge templates` and `forge edit model.yaml --insert game_of_two=duel` before their first game, with the example closest to each kind (chicken, public-goods, axelrod, hawk-dove). They also say that a population whose payoffs can be negative needs a `baseline:`, quoting the error that gives one.

- **The skill says what to do when a rival's payoff rests on a range.** `forge game` refuses an `MC.` input, and an agent then held the range at its likely value and gave no chance. The skill's rival bullet and its reference now say: the game at plan (`forge game --plan`), the figure where the best reply changes (`forge break-even --plan`), and its chance (`forge simulate`), with a short model that the repository's checks run.

- **ADR-074 names the function that gates Studio's edits.** Its section 6 said `check` in `studio/app.js`; the call to `validate` is in `applyEditor`.

### Fixed

- **A decision tree or a Bayesian network of any depth no longer overflows the stack.** A decision tree of 5,000 nodes, each the next one's only branch (660 KB of YAML), ended `forge serve` and `forge mcp` with `thread 'tokio-rt-worker' has overflowed its stack`, and one of 100,000 nodes ended `forge decision-tree`. The rollback, the optimal path, the outcomes and the cycle check of a tree, and a network's cycle check and order, now keep a stack of their own: the answers are the same, and a chain of 100,000 decision nodes is analyzed on a thread of 2 MiB.

- **`forge serve` no longer stops answering while a slow calculation runs.** `validate`, `calculate`, `audit`, `export` and `import` now run on their own threads, as the tools do, so `/health` and every other request are answered while they work. A body over 2 MB is answered `413` with `{"success": false, "error": ...}`, not axum's plain text.

- **`forge bootstrap` with `statistic: percentile` interpolates, as `PERCENTILE()`, `forge simulate` and R do.** It took the nearest rank: on the data 1 to 10 the 85th percentile was 9, not 8.65, and on the six returns of the command's own `--help` the 90th was 0.12, the largest, not 0.10. Every resample was read the same way, so the intervals move too. A spec of the percentile statistic now compares it with R's `boot` in the Validation workflow.

- **`forge goal-seek` and `forge break-even` keep to the `--min` and `--max` they are given.** The search widened the range up to 1,000 times even when the user set it, so a price said to lie between 100 and 200 was answered 15.00, "within tolerance", with nothing said; `forge_goal_seek` and `forge_break_even` did the same. Now an end that is given stays where it is, and when the output does not cross the target inside the range the error says so, with the output at each end. Without bounds the search widens as before, and with one bound it widens only the other end, from the right side of the one given.
- **A formula given as `--vary` is refused, naming the inputs it reads.** Varying `result.profit` used to end in "does not cross the target value", which did not say why.

- **`forge real-options` refuses a `switch` or `compound` option instead of printing a value no reading of its inputs gives.** A compound option was valued as half an expansion plus a one-year wait at half the cost, and a switch as the larger of an expansion by 1.2 and a contraction to 0.8, whatever the file said: on a 12M project a compound of exercise cost 10M was printed as adding 8,851,290 and named the best option, where the right to build the whole project for 10M at any time is worth 3,659,235 (QuantLib). Neither has the inputs a valuation needs (each stage's cost and date; what the project switches to), so the command, its MCP tool and Forge Studio now stop with a message that says so and names what to write instead: a decision tree, or the options valued apart. Each option's rule of thumb is now always printed, and `optimal_trigger` is always in the JSON.

- **`forge simulate` says when a model has nothing to simulate or nothing to report.** A model with no `MC.` input, or with no `monte_carlo:` outputs, ran 10,000 times and printed "Simulation complete" over no figures, and `forge_simulate` answered `outputs: {}` with no error. Now the first is refused because every run would give the same figures, with an uncertain input written out to copy; the second is refused with the `monte_carlo: outputs:` section to add and the model's results to choose from. A model with a `decision:` section, or a scenario that sets the uncertain inputs, still runs.

- **`forge_calculate` given `content` answers `file_updated: false`.** It used to answer `true`, though no file is written: the calculated model is in `calculated_content`. Two agents read `true` and saved no model file.

- **Four output blocks in `docs/EXAMPLES.md` and the posts are what Forge prints.** The tornado's figures have thousands separators, the ROI's P10 has its five digits (-0.06976), the bagel seasons' table has its "at plan" column, and the second shop's outcomes name their paths.

- **Security: serde_json is updated to 1.0.157.** The version before it, 1.0.154, could overflow the stack while parsing untrusted JSON (RUSTSEC-2026-0650), which `forge serve` and `forge mcp` read from their clients, and let a `RawValue` through without validating it (RUSTSEC-2026-0649).

<a id='changelog-10.0.0-rc.43'></a>
## [10.0.0-rc.43] - 2026-12-07

A wrong answer fixed: `forge import` read a budget sheet of labels and amounts (headed `Item`, `Amount`) as a table, and brought each of its formulas in as its value; it is now a group of scalars with its formulas kept. `forge serve` refuses a request from a web page of another origin unless `--cors-origin` lists it. A formula takes `10%` as 0.1, a misspelt column is answered with the one that is there, `forge edit --threshold` asks a simulation the chance of passing a figure, and Forge Studio opens on the answer. Because a wrong answer was fixed, the two weeks in docs/STABILITY.md start again from this candidate: no stable release before 2026-12-21.

### Added

- **An architecture page on the ideas that hold across every part.** `docs/architecture/14-CROSSCUTTING.md` follows seven ideas through Forge: one engine behind four ways in, holding no state, determinism, how two numbers compare, refusing rather than guessing, a receipt for every number, and Unicode names. For each, it names the parts that keep it, the ADRs, and the check that fails when it breaks.

- **Architecture page 11, Distribution.** How a release reaches each channel (GitHub Releases, `install.sh`, `forge update`, Homebrew, crates.io, Forge Studio, the MCP Registry, the Claude Code marketplace, the skill, `llms.txt`), where each piece runs, which channels give the release and which give `main`, and how each is checked.

- **A page on Forge's limits and what they cost** ([docs/architecture/13-LIMITS.md](docs/architecture/13-LIMITS.md)). Each limit on a model, an analysis, a way in and what Forge ships, the code that holds it and what a user meets past it, what ends a request, and the times of `forge calculate` and `forge simulate` measured on every example and on large models, with the script that measures them. Five gaps it found are filed: a deep decision tree ends a server with a stack overflow, a Bayesian network and `forge import` grow faster than their size, two keys are checked and not used, and `forge serve`'s own endpoints hold up other requests while they calculate.

- **Architecture page 16, known risks and debt.** `docs/architecture/16-RISKS.md` lists what is known and not fixed, each with its effect, the lane and roadmap item that own it (or why it is accepted) and the day it was last read: the limits of `--root`, the servers' missing timeouts, the ceilings of the MCP tool list and the WebAssembly module, the crates allowed in two versions, the runner shortage, the plugin directory's review and the rest. Each release reads it: `docs/MAINTAINING.md` has a step for it.

- **Architecture page 12, Security.** What each way in (the command line, `forge mcp`, `forge serve`, Forge Studio) trusts and can reach, a diagram of the boundaries, and each threat with what stops it and what is left to the user: an agent naming files outside its folder, a hostile model, workbook or link, a page in the browser calling `forge serve`, a tampered download, the supply chain.

- **Architecture page 15, the paths users take.** `docs/architecture/15-USER-PATHS.md` follows five users through the containers in time, each in a sequence diagram with a table of its steps, the code that does each and the guide page that teaches it: an agent that finds Forge and answers with it, a modeller who brings a workbook from Excel, a person who opens a Studio link offline and shares one, a pipeline that checks models on every pull request, and a Rust developer who embeds the engine; with what the agent trials found on the way.

- **A formula reads `10%` as 0.1, as Excel does.** `=price * 10%` and `=profit / revenue * 100%` were refused with `syntax error: Unexpected character: '%'`. `%` now follows any value (`price%`, `(a + b)%`) and gives a hundredth of it, binding as in Excel: tighter than `^` and less than a sign, so `-50%` is -0.5 and `5%^2` is 0.0025. `forge export` writes it as Excel reads it and `forge import` reads it back. 6 Gnumeric cases check it (`edge_percent.yaml`); the suite has 2,213.

- **Forge Studio asks how likely a result is to pass a figure.** Under a result's range on its card, and in Analyze's simulation, "below 1,500" or "above 0" gives the chance `forge simulate` gives with that threshold, the same runs and the same seed; asking changes nothing, and Keep it writes the threshold into the model's simulation.
- **`forge edit --threshold 'year.profit<1500'`** asks a simulation the chance that an output passes a figure: the threshold is written under the output in `monte_carlo.outputs` (or the output is added), in the file's own style. The MCP tool `forge_edit` and forge-wasm's `edit` take it as `{"op": "add_threshold", "path": "year.profit", "value": "< 1500"}`.

### Changed

- **The architecture pages follow the features of 2026-12-05.** Page 08 gives `POST /api/v1/export` its inline model and base64 workbook, and a refused write-up its `422`, as `EMBEDDING.md` and page 01 do; page 01's write-up diagram applies a link's scenario before the plan; pages 01 and 02 give the `.bak` to the command line only. The status lines and index rows of ADR-051, ADR-081 and ADR-085 name their addenda.

- **`install.sh` prints the line that puts `forge` on the PATH.** Where `~/.local/bin` (or `FORGE_INSTALL_DIR`) is not on the PATH, it says to run the binary by its full path, and gives `export PATH="<folder>:$PATH"` to copy. An agent whose every command is a new shell had worked this out for itself, at a try each.

- **The ADR index has a view by subject and a table of what replaced what.** `docs/architecture/README.md` groups the 84 ADRs under nine subjects (the model format, the calculator, the analyses, Excel, the ways in, the browser and Studio, testing and validation, distribution and agents, documentation and history) and lists each ADR superseded or extended by a later one, with what came after it, above the list by number.
- **ADR-075's row in the index and page 02 name `add_threshold`**, `forge edit`'s operation that asks a chance of a simulation's output.

- **Page 00 draws every outside system Forge meets.** The system context adds the repository as the source of `install.sh`, the schema, `llms.txt`, the Claude Code plugins and the Homebrew tap, the MCP Registry, Context7, VS Code with Forge's extension, and the engines the suites check against; the repository map adds `skills/`, `plugins/`, `Formula/` and `scripts/`. `MAINTAINING.md` names the manifest of the `forge mcp` plugin among the files a release writes the version in.

- **The architecture pages follow the changes of 2026-12-06.** Page 05 says which sheets `forge import` reads as scalars by how their own formulas read them, and that a range of scalars given whole to `SUM`, `PRODUCT`, `AVERAGE`, `MIN`, `MAX`, `COUNT` or `MEDIAN` comes back as those scalars listed; `MAINTAINING.md` and page 07 name `skills/.claude-plugin/plugin.json` among the files a release writes the version in.

- **The architecture pages name Studio's modules and its answer card.** Page 06's diagram of Studio and ADR-087's table show `state.js` and the views in `answer.js`, `cards.js`, `edit.js`, `grid.js` and `analyze.js` beside `app.js`, and which of them call Forge. ADR-077 has an addendum on the answer card the Model view opens on, and the two fields `model` answers for it, `outputs` and `objective`.

- **A misspelt column or table is answered with the column that is there.** `=SUM(months.profits)` answered only `Unknown column: months.profits`, and `=SUM(month.profit)` only `Unknown name: month.profit.`; both now add `Did you mean 'months.profit'?`, as a misspelt variable already did.

- **The Claude Code plugins are named `mollendorff-forge` (the skill) and `mollendorff-forge-mcp` (the server).** Install them with `/plugin install mollendorff-forge@forge` and `/plugin install mollendorff-forge-mcp@forge`, after `/plugin marketplace add mollendorff-ai/forge`. `forge@forge` no longer exists. The skill alone is the plugin offered to Anthropic's plugin directory, which takes a server that runs on the user's computer only from a verified organization.

- **The Claude Code plugin is the `skills/` folder, not the whole repository.** Installing it copies the skill and its manifest, not 895 files, and Anthropic's plugin directory can check it in time. The plugin has an icon, and declares the hosts its skill's install steps reach. The install lines are the same.

- **Forge Studio shows the answer before the inputs.** A card above the groups holds the results the model is about: the scalar its `decision:` chooses by and the outputs its simulation asks about, or else its last group of results (the bagel's `year`). Each is the number on its card, calculated again as an input moves, with the simulation's P5 to P95 for an uncertain model, and a tap brings its card into view. On a phone, the bagel's plan opened from its question shows `year.profit` in the first screen, where it was about three screens down. Forge Studio's `model` answer names a model's `outputs` and `objective` for it.

- **Forge Studio says a refused change in a sentence.** A formula Forge refuses, or a delete of a name other formulas use, used to open Forge's whole command-line message (`Validation error: delete assumptions.price_per_dozen: Forge refuses the model with this change: Formula evaluation error: 1 formula failed: ...`), its list run into one paragraph. Studio now shows the failed formula's message first (a typo's `Did you mean 'revenue'?` with it), the names not calculated as a list folded under it, and for a delete which formulas use the name (`months.revenue uses price_per_dozen`), each a link to its card. The words are still Forge's.

- **Forge Studio shows no games form on a model with no game.** The "games, none yet" heading and its Add a game form no longer sit above the first input; the model's last line, "add a game", opens the form, and a model with a game keeps its heading and cards.
- **Forge Studio's Add shows the name it will take.** Typing "Current salary" shows "Will be added as current_salary", and Check and add uses it; letters of any script stay ("Coût unitaire" adds `coût_unitaire`).

- **Forge Studio's page code is split into modules.** The state, the Model view's cards, the formula editor and the Add and Delete forms, the grid and the Analyze view each have a file of their own (`studio/README.md` lists them). Nothing on screen changes.

- **`forge import --help` names the budget sheet it reads as scalars.** Besides a sheet headed `Name`, `Value`, a sheet of labels and amounts whose own formulas, or other sheets, read its amounts as scalars (`=SUM(B2:B5)`, `=B8*B6`) imports as a scalar group whatever its header.

- **The YAML reference's decision tree has a later choice.** Its settlement now has a second offer after the chance, as a `decision` node that is refused when winning is likely enough, and the reference says that every choice the question offers is a decision node. An agent that copied the old tree wrote a later offer as a fixed value and gave the wrong chance at which to refuse.

- **The models to copy (`forge_examples name=reference`, the skill's `references/yaml.md`) open with every part a question can have**: a range or chances to simulate, a rival to play as a game, a choice made in turn as a decision tree, a break-even with uncertain inputs. Weaker agents took one row of the page's table and left the question's other part out.

### Fixed

- **`forge serve` refuses a request from a web page of another origin than its own, unless `--cors-origin` lists it, on every route.** A browser names a page's origin in the `Origin` header; before, a page open in the user's browser could reach the tool endpoints (`POST /api/v1/<tool>`) on this machine with a `text/plain` body, which needs no CORS preflight, and so run `forge_edit` on a model the user can write. Programs other than browsers send no `Origin` and are not affected, nor is a page served from the same host and port as the API (a proxy in front of it). Giving `forge serve` a token, or `--root`, limited this before the fix.

- **`forge import` keeps the formulas of a budget as people write it.** A sheet of labels and amounts headed `Item`, `Amount`, whose formulas read its own amounts (`=SUM(B2:B5)`, `=B8*B6`), was read as a table of two columns, and each formula came in as its value. It is now a group of scalars whatever its header says (`budget.salary`, `budget.left_over`), its formulas translated to their names, and a range of them in `SUM`, `PRODUCT`, `AVERAGE`, `MIN`, `MAX`, `COUNT` or `MEDIAN` is read as the scalars listed.

- **The VS Code extension colours `%` after a name or a parenthesis.** `=price%` and `=(price + 20)%` now show their `%` as an operator, as `50%` already showed as a number.

<a id='changelog-10.0.0-rc.42'></a>
## [10.0.0-rc.42] - 2026-12-05

A wrong answer fixed: `POST /api/v1/calculate` under a scenario answered the unchanged model as `calculated_content`, and said a file was updated that it had not written. `forge schema --summary`, which the README now tells an agent to read first, is in a release for the first time, with `forge_examples name=reference` and the models of `examples/questions/`. A file of several YAML documents is read by `forge simulate` and the other analysis commands and raised by `forge upgrade`; a file that two includes reach is no longer refused as circular; a bug in Forge ends one request of `forge mcp` or `forge serve`, not the server. Because a wrong answer was fixed, the two weeks in docs/STABILITY.md start again from this candidate: no stable release before 2026-12-19.

### Added

- **`forge schema --summary` (and `forge_schema` with `summary: true`) gives a short view of a model format.** About 2 KB, against 43 KB for the schema: each top-level section, its keys (`*` marks a required one), one line on it, and how a formula is written in a group of scalars and in a table. It is made from the schema, so a section added to a format appears in it.

- **The architecture pages draw Forge in C4, levels 1 to 3, with one legend.** Page 00 explains how to read the diagrams and has the system context and the containers, now with Forge Studio's page, worker, offline cache and storage. Page 01 draws the engine's components, page 06 those of the command line, the MCP server and the browser, and page 08 those of the REST server (ADR-087).
- **Activity diagrams show the steps of what Forge does.** Pages 01, 02 and 09 now show what `calculate` does, how a write-up's links are read, how includes are resolved, a simulation step by step, and how a command treats an uncertain model, at plan or refused.

- **`forge_examples` serves the skill's reference, and the models of the questions.** `forge_examples` with `name: "reference"` (over MCP, REST and the browser module) answers `skills/forge-modelling/references/yaml.md`: a short model for each kind of question, the command that answers it and the example nearest to it, for an agent that has the server and not the skill. The server's instructions say to read it, with `forge_schema` `summary: true`, before a first model. The seven models of `examples/questions/` (`job-offer`, `mortgage-or-tfsa`, `food-truck`, `price-cut`, `settlement` and the two `-decision` ones) are examples too, on the command line as well (`forge examples job-offer`; `reference` is MCP, REST and the browser module only, the file being the skill's) (ADR-088).

- **`POST /api/v1/export` takes the model inline and answers the workbook.** It takes `content` (with `includes`) instead of `yaml_path`, and with no `excel_path` answers the workbook as base64 in `excel_base64`, as the MCP tool `forge_export` does, so a client with no folder shared with `forge serve` can export. A request that names both files is answered as before.

- **A guide page for `forge insights`.** `docs/guide/insights.md` runs it on the bagel shop: the price within 0.21% of break-even, the mean year 16,712.26 below the plan, and the price war both shops would leave together, each finding followed by the command that prints its figure.

### Changed

- **The forge-modelling skill says what a model must not leave out.** Its step 2 now opens with four things to find in the question: an input given as a range, a rival's reply, a choice made in turn, and a break-even that must be safe. Each comes with the command that answers it, and the agent is told to read `references/yaml.md` before writing. A weaker model (Haiku 5.5) had held ranges at their likely value and left out the rival.
- **`references/yaml.md` gives the names `forge examples` serves**, beside the files on GitHub. An agent had passed a GitHub file name to `forge_examples`, which refused it.

- **ADR-082 and the ADR index say the insights guide page is built.** The status line and the index row used to say it was not yet written.

- **`docs/MAINTAINING.md` names `.claude-plugin/marketplace.json` among the places a release writes the version.** `validation/repo` already held the plugin's version to `Cargo.toml`; the page now says so, and a test fails when it does not.

- **The architecture pages and EMBEDDING.md say what a client gets when Forge meets a bug.** `forge serve` answers that request with `500` and `success: false`, `forge mcp` answers that call with a JSON-RPC `internal_error`, and both go on serving (ADR-089).

- **A model reads at most 1,000 included files**, counting a file once for each include that reaches it. A file included under several names at several depths is read for each, so a few files could ask for millions of reads; past 1,000 the model is refused, naming the include where it stopped.

- **An analysis section in two documents of one file is refused**, naming both documents, as a second Bayesian network already was. Before, which one a command read was not said.

- **The commonest errors of a first model show the line that is right.** A model with no `_forge_version` is told to add `_forge_version: "5.1.0"` as its first line; a table whose columns differ in length is given the short column as it should be written (`b: [1, 2, 0]`, the 0 to be replaced by the value it should have); and `forge calculate` of a model with `MC.*` inputs names the file in the `forge simulate` and `forge calculate --plan` commands it suggests. A bare formula in a group of scalars and a section that needs a later format already said the line; both are now held by a test that writes it in and calculates.

- **Forge Studio's help for "what is surprising" opens the guide's page on `forge insights`**, not ADR-082.
- **forge-wasm's README lists the `insights` tool** with the others.

- **The MCP tools and REST write a model with no `.bak`.** `forge_calculate`, `forge_edit` and `/api/v1/calculate` on a file write it in place, as before, but no longer leave `model.yaml.bak` beside it, which agents committed with the model. `forge calculate` and `forge edit` on the command line keep the `.bak`.

- **`forge mcp`'s instructions say what a model must not leave out.** An input given as a range or as chances is a distribution for `forge_simulate`, never its likely value; a rival who answers is a game; a choice, then chance, then a choice is a decision tree, with `vary` for the chance at which the choice changes.

- **A bug in Forge ends one request of `forge mcp` or `forge serve`, not the server.** The release build ended the whole process on a panic, so `forge mcp` was gone for the rest of the agent's session and `forge serve` dropped every request in flight. Now `forge mcp` answers that `tools/call` with an error that says it is a bug, what went wrong and where to report it, and `forge serve` answers 500 with the same message; each goes on serving. A command still exits on a bug. The download is about 1 MB larger (ADR-089).

- **A refused write-up is an error over REST, as over MCP.** `POST /api/v1/calculate` and `/api/v1/validate` answer a write-up they refuse (a `scenario` beside it, a link outside `--root`, ...) with `422` and `{success: false, error}`, the words `forge_calculate` and `forge_validate` give, instead of `200` with `data: {write_up: true, error}`.

- **The skill's model reference shows how `MC.Discrete` is written.** `references/yaml.md` gives `MC.Discrete({0, 50, 300}, {0.6, 0.3, 0.1})`, each list in braces as an Excel array is: an agent given only the function's name wrote square brackets, which Forge refuses.

- **The guide, the README and the MCP page give the Claude Code plugin's two lines.** `/plugin marketplace add mollendorff-ai/forge`, then `/plugin install forge@forge`, installs the skill and the server together. The pages also say to install the `forge` binary first, since the plugin never downloads it.
- **`forge import --help` says what `--split-files` and `--multi-doc` write:** one file (or document) per table, and one for all the scalars. It used to say one per sheet, but two sheets of scalars become one file.

- **The README shows the idea first.** It opens on a bagel shop's month in eleven lines of YAML (`examples/bagel/bagel_mini.yaml`), what `forge calculate` and `forge break-even` print for it, and the same month with the dozens a day uncertain (`bagel_mini_simulate.yaml`), where `forge simulate` shows a month that loses 3,998 at plan makes money one time in three. Then the install, the prompt and the MCP server for an AI, and links. The tour of the whole shop, the list of commands by question, the function table, editors and the known limitations moved to the pages that hold them: `examples/bagel/README.md`, `docs/FEATURES.md`, the guide's first lesson (other ways to install) and `docs/guide/ai.md` (why YAML and not a workbook).
- **The pages for an agent name `forge schema --summary`.** The README, `docs/guide/ai.md`, `docs/MCP.md` (`forge_schema`'s `summary` parameter) and the skill's `references/yaml.md` say to read the 2 KB summary before a first model, rather than the 43 KB schema.

### Fixed

- **The architecture pages agree with the code in more than 50 further places.** A third reading, six readers over pages 00 to 10, the ADR index, `MAINTAINING.md`, `CONTRIBUTING.md` and `EMBEDDING.md`, found what two readings had left. Among them: a circular reference stops the calculation before any cell, where an unknown name or a bad formula fails only the cells that read it; the calculation plan is shared only across a simulation's iterations; the Bayesian network is a cell of the calculation, as a game is, so page 09 has three kinds of engine; an included file's tables are exported to sheets of their own and written back by every import mode; and `CONTRIBUTING.md` gives the 184 cases LibreOffice judges.

- **The architecture pages' C4 diagrams say what the code does.** A second reading against the code found arrows missing or misdrawn: the command cores call the calculator directly, only Studio's page calls the Forge client, `model` is Studio's one browser-only tool, `watch` and `upgrade` use the engine, `forge serve`'s router checks its configuration and binds the address, and the offline cache fetches from GitHub Pages rather than being served by it. The activity diagrams now show the error paths they had left out.

- **Page 02 of the architecture says how includes are resolved now.** Its diagram takes a file off the chain being read after its includes, and its text says a file that two includes reach is read for each and is no cycle.

- **A file that two includes reach is no longer refused as circular when it includes a file of its own.** A model that includes `costs.yaml` and `market.yaml`, where `costs.yaml` also includes `market.yaml` and `market.yaml` includes `leaf.yaml`, stopped with "Circular dependency detected: market.yaml is already included", though nothing included itself. It now calculates; a file that includes itself through its includes is still refused.

- **The VS Code extension is packaged with minimatch 11.0.10.** 11.0.9, which `editors/vscode/package.json` overrides `@vscode/vsce`'s minimatch to, has a low-severity advisory (GHSA-3924-r96c-gp9w, Dependabot alert 30), fixed in 11.0.10. Nothing in the extension changes.

- **`forge simulate` and the other analysis commands read a file of several YAML documents.** `simulate`, `tornado`, `bootstrap`, `decision-tree`, `real-options`, `scenarios` and `insights` stopped on such a file with "deserializing from YAML containing more than one document is not supported". Each now reads its section from whichever document has it, so a decision in one document is made on a model laid out in several.

- **`forge upgrade` raises a file of several YAML documents.** It refused every one, saying that YAML with more than one document is not supported. Each document is now upgraded to the target format on its own, and the file is written back with its separators and each document's `_name`; a document already in the target format is left as it is. Comments are kept as they are in a single-document file: when a document is converted as text, and not when it needs the 1.0.0 restructuring. Every document is checked before anything is written, so a document that cannot be upgraded leaves the file and the files it includes as they were.

- **A `---` line inside a block of text no longer splits a model into documents.** A description written with `|` that held an indented `---` line was cut there, and the halves failed to parse as documents no one wrote. Only `---` at the start of a line separates documents, in every command that reads a file of several, in `forge upgrade`, and when `forge calculate` writes its results back. A separator written with leading spaces (`  ---`) was accepted before and is text now, as YAML defines it.

- **A file's `expect:` in a model below format 5.6.0 says it needs 5.6.0.** A top-level `expect:` with a formula such as `kinship.swerve_share: =1/3`, in a file whose `_forge_version` is earlier, was told to write the formula as `{formula: ...}`, which did not make it calculate; it now says to set `_forge_version: "5.6.0"`. A group named `expect` that the model reads, or that holds only numbers, is a group as before (ADR-074).
- **`forge upgrade --to 5.6.0` upgrades a file whose `expect:` is written as format 5.6.0's.** It refused it as a group named `expect`.

- **`POST /api/v1/calculate` under a scenario says nothing was written.** It answered the unchanged model as `calculated_content` for inline content, and said "Calculation completed and file updated" for a `file_path` it had not written. Under a scenario it now answers no `calculated_content` and the message `Calculated under scenario <name>; nothing was written`, as `forge_calculate` does (ADR-074). With a `file_path` whose values were already current it says so, rather than that the file was updated.

- **forge-wasm's README lists `plan` for the `game` tool,** which it reads, as the other tools' rows do.

- **A write-up's link under a scenario that sets every uncertain input needs no `?plan`.** The link's scenario is now applied first, as `forge calculate --scenario` does, and only what it leaves uncertain needs `?plan`; the link was refused before.

### Removed

- **`forge_validate` no longer lists a `verbose` argument**, which did nothing. A client that sends it is not refused.

<a id='changelog-10.0.0-rc.41'></a>
## [10.0.0-rc.41] - 2026-12-05

A wrong answer fixed: a file of several YAML documents dropped its `expect:` and `decision:` without a word, so `forge validate` passed a model that did not give what it said. Two includes under one `as` are now refused instead of the second silently replacing the first. Also a Claude Code plugin with the skill and `forge mcp` (ADR-086), and the architecture pages and ADR index read against the code. Because a wrong answer was fixed, the two weeks in docs/STABILITY.md start again from this candidate: no stable release before 2026-12-19.

### Added

- **ADR-087 decides how the architecture pages draw Forge in C4.** The diagrams are Mermaid flowcharts in C4's shapes, with one legend. Level 2 has the three processes of the `forge` binary, Forge Studio's page and its worker, and the engine library. Level 3 has a diagram for each of the command line, the MCP server, the REST server and the browser, and one for the engine, which every other diagram draws as a single box. The diagrams themselves come next.

- **A Claude Code plugin brings the Forge skill and the `forge mcp` server in one install.** `/plugin marketplace add mollendorff-ai/forge`, then `/plugin install forge@forge`. It never downloads the binary: `forge` is installed first (the skill's first step does it), and without it the server shows as not connected (ADR-086).

### Changed

- **The ADR index gives each ADR its own title and status.** Every ADR's status line, addenda and supersessions were read against the index and against the architecture pages that cite it. ADR-083 no longer says steps 4 to 6 are not built, ADR-079 is accepted rather than proposed, ADR-056 is published, ADR-076 and ADR-082 name their later decisions, and ADR-081 has an addendum for its 24th tool. The index now uses each ADR's full title, and says that the "ADR-011" on closing the source, cited by ADR-012 and ADR-063, was another repository's. `validation/repo` now fails when a title differs, or when an ADR says something is not yet built and the index does not.

- **The architecture pages say what Forge does on every surface.** Each page was read against the code of the command line, MCP, REST, forge-wasm and Studio; what no longer held is corrected: among it, `forge mcp` keeps paths in the folder it starts in unless `--any-path`, the REST token guards `/api/` only, `forge calculate` writes nothing under `--scenario` or `--plan`, and forge-wasm has two tools MCP has not. Two wrong answers it found are filed for the engine: two includes with the same `as`, and a multi-document file's `expect:` and `decision:`.

- **The README and the AI guide say Forge is in the official MCP Registry.** Both link the registry's entry, `io.github.mollendorff-ai/forge`.
- **`forge game questions/price_cut.yaml --scenario fickle_customers` is shown without `--plan`.** A scenario that sets every uncertain input needs none; the example's header, the questions' README and lesson 5 say so.

- **The manual lane's roadmap has three new items:** a README that shows the core idea first, and a round of Forge's agent trial on a weaker model with the fixes it shows.

### Fixed

- **A file of several YAML documents keeps its `expect:` and its `decision:`.** Both were dropped without a word when the documents were merged, so `forge validate` passed a two-document model that did not give what its `expect:` said. Each document's `expect:` is now kept, a name expected in two documents is refused, and a second `decision:` is refused as a second network is.
- **Two includes with the same `as` are refused, naming both files.** The same file named again under its name is still one include. The second file used to replace the first, and the model calculated from it with no word of the first.
- **CI runs on a pull request that changes only what its checks read**, such as `scripts/`, `Makefile`, `clippy.toml`, `rustfmt.toml`, `install.sh` or `server.json`.

<a id='changelog-10.0.0-rc.40'></a>
## [10.0.0-rc.40] - 2026-12-04

Write-ups whose numbers Forge fills in and checks (`forge calculate memo.md`, `forge validate memo.md`, ADR-085), `forge decision-tree --vary` for the chance at which a choice changes (ADR-084), `DAYS360`, and uncertain inputs found and refused at any include depth. calamine 0.39 fixes RUSTSEC-2026-0628, a crash on a crafted workbook. The first release with the `mcp-registry` job, which lists this version in the official MCP Registry. No wrong answer was fixed (the Fixed entries were errors, never a number), so the two weeks in docs/STABILITY.md still run from rc.37: no earlier than 2026-12-12.

### Added

- **Forge Studio's decision tree card says where each choice changes.** Tap a chance of the tree and Forge moves it from 0 to 1 and lists, for each decision, the choice below and above the point where it changes: the settlement example refuses above 65.38%. forge-wasm's `decision_tree` takes `vary` as the command line and the MCP server do (ADR-084).

- **`forge decision-tree --vary node.branch` finds the chance at which each choice changes.** For the settlement example it says the claimant should refuse above 65.38% (85 / 130), where the same tree written as scalars for `forge goal-seek` gave 68%. `forge_decision_tree` takes `vary` as well (ADR-084).

- **The page on what it is worth to find out opens its models in Forge Studio, and shows several uncertain inputs** (M-DECISION-PAGE-FOLLOW-UPS). `docs/guide/what-it-is-worth-to-find-out.md` links the mortgage and the food truck in Studio, each model carried after the `#`. A new section reads `examples/questions/food_truck_decision.yaml`, where knowing the street's demand first is worth about 678 and knowing the weather is worth 0, since even the best weather never changes the choice. `validation/repo` now checks that every Studio link of the docs that carries a model carries the example it is named after, byte for byte.

- **Each release publishes its entry in the official MCP Registry.** `release.yml` has a `mcp-registry` job that publishes `server.json` as `io.github.mollendorff-ai/forge` for the released version, signed in with the workflow's own OIDC token, so an agent that searches the registry finds the version that is out and not an old one.

- **`DAYS360`, the days between two dates on a 360-day year.** `=DAYS360(start, end)` counts by the US method, `=DAYS360(start, end, TRUE)` by the European one, as Excel does: a workbook that uses it now imports, and a model that uses it exports with the formula. The US method moves a start on the last day of February to the 30th and never the end, so 28 February 2011 to 31 March is 30 days and 28 February to itself is -2, as Excel and LibreOffice count (checked in Excel for iPhone); Gnumeric's default method differs there, so those cases are judged by LibreOffice. 21 new cases check it, and the generated cases draw it. Forge has 204 functions.

- **A write-up's numbers come from Forge, and are checked against it (ADR-085).** In a Markdown file, write each number as a link to the result it is: `[786.32](bagel.yaml#year.profit)`, `[-71,197](bagel.yaml?scenario=rainy_year#year.profit)`, or `[?](bagel.yaml#year.margin)` for one not yet written. `forge calculate memo.md` writes Forge's number into each link, in the link's own format (its decimals, `,` between thousands, `%`), and prints each one that changed with its line; the models are calculated in memory and never written. `forge validate memo.md` fails, naming each number that is not what its model gives, to the digits shown, so a memo can be checked in CI like a model. A result is named as `expect:` names it (a game's result too), `?scenario=` names a scenario and `?plan` an uncertain model's plan figures. A link in a code span or a code block is text. An agent does the same over MCP: `forge_calculate` with `markdown` (its answer, each number written `[?](model.yaml#name)`) answers the text filled in by Forge, and `forge_validate` says whether each number is Forge's; the server's instructions say so. With `forge mcp --root`, each model a link names must be inside the root. `forge calculate memo.md --studio-link` adds a link that opens each model, and the files it includes, in Forge Studio, carried after the `#` (ADR-080) so that a reader needs nothing installed; from then on `forge calculate` rewrites a link whose model has changed and `forge validate` fails on it. The MCP tools answer each model's link without adding it. REST's `/api/v1/calculate` and `/api/v1/validate` are to come.

- **REST takes a write-up.** `POST /api/v1/calculate` and `POST /api/v1/validate` accept `markdown` (or a `.md` `file_path`) as `forge_calculate` and `forge_validate` do: calculate fills in each `[?](model.yaml#name)`, validate says whether each number is Forge's.

- **The guide has a page on write-ups whose numbers Forge fills in** (`docs/guide/write-ups.md`): a memo on the bagel shop with each number a link to its result, filled in by `forge calculate memo.md`, failed by `forge validate memo.md` once the price changes, and filled in again. `docs/guide/ai.md` says the AI writes its answer's numbers that way, and the skill tells an agent to write each number of its answer as a link and let Forge fill it in.

- **The skill has a short model of each kind to copy.** `skills/forge-modelling/references/yaml.md` gives, for each kind of question (month by month, a break-even, a few futures, how likely, choices made in turn, which option, a rival's reply), a short model, the lowest format it needs, the command that answers it and the lines it prints, and the example closest to the question. An agent writing its first model copies one rather than finding the format by trial and error. Each model is run by a test.

### Changed

- **`forge watch` runs on notify 9 and notify-debouncer-mini 0.8.** The debouncer now says when the operating system missed events (a rescan); `forge watch` treats that as a change to the model and runs again, where before it could not tell.

- **The Excel export runs on rust_xlsxwriter 0.104,** in the command line's build and in forge-wasm's. Both entries of `Cargo.toml` are bumped, so no second version of the crate comes in.

- **`forge mcp` tells the agent when to use Forge, not only what its tools are.** Its instructions now begin: use Forge whenever an answer rests on figures or assumptions (which option pays more, a break-even, the odds a plan works, a choice made in turn, a rival's reply), write the question as a model rather than working it out in your head or a one-off script, and never calculate a result yourself and type it in. With the old instructions, five agents of five with the server connected answered such questions without it.

- **The skill, `docs/MCP.md` and lesson 5 say `forge validate` checks an uncertain model at its plan** (M-VALIDATE-AT-PLAN-DOCS). The skill said `forge validate` refuses a model with `MC.` distributions, as it did before 10.0.0-rc.39. `docs/MCP.md` names `forge_validate`'s `at_plan`, and lesson 5 runs `forge validate` on the uncertain bagel shop.
- **The price cut is one file** (M-PRICE-CUT-ONE-FILE). `examples/questions/price_cut.yaml` now holds the share of customers who leave as a range, with 28 in 100 at plan, and is played with `forge game --plan` and simulated. `price_cut_unsure.yaml`, kept only because `forge game` could not play an uncertain street at its plan, is gone.

- **The architecture pages say that `forge game` takes `--plan` and `forge decision-tree` takes `--vary`.** ADR-076 adds `game` to the commands that run an uncertain model at plan, and pages 06 and 09 and the ADR index name `--vary` and `vary` on the command line, the MCP tool, REST, forge-wasm and Studio's tree card (ADR-084).

- **The guide's lesson 5 and FEATURES.md name `forge game` among the commands that take `--plan`.** Both lists left it out since `forge game --plan` was added.

- **The guide's page on Forge with an AI installs the skill in one line.** `npx skills add mollendorff-ai/forge --skill forge-modelling -a <agent>` copies it into the folder the agent reads. The Gemini CLI row now says that `gemini mcp add` writes a project's settings only in a folder Gemini CLI trusts, and that `-s user` adds Forge for every folder. The page says which of its install lines were run, and its paragraph on `llms.txt` gives what roadmap item A14 found.

- **The settlement page, the skill and the MCP guide say how to find the chance at which a choice changes.** `forge decision-tree settlement.yaml --vary verdict.win` gives 65.38%, where a tree written again as scalars for `forge goal-seek` gave 68%; `docs/MCP.md` lists `vary` for `forge_decision_tree`. The guide's page on an AI says the server's instructions begin with when to use Forge.

- **Page 09 of the architecture pages says an included file's uncertain inputs count.** The refusal of an uncertain model and `--plan` read the same `MC.*` inputs, an included file's named `@namespace.name`.

- **Page 09 of the architecture pages says a scenario that sets every uncertain input needs no `--plan`.** It names the commands that apply the scenario first and the ADR-076 addendum that decided it, and the ADR index's row of ADR-076 names that addendum.

- **The architecture pages show a write-up as an input of `forge calculate` and `forge validate`.** Page 01 has the flow from the command line, the MCP tools and REST to the receipts module, and page 06 says it for each door (ADR-085).

- **A scenario that sets every uncertain input needs no `--plan`.** `forge game`, `calculate`, `compare` and `scenarios` used to refuse a model with `MC.*` inputs even under a scenario that set each of them to a number; they now run it, and give what `--plan` gives. A scenario that leaves an input uncertain is still refused, and the message names the scenario.

- **Page 09 of the architecture pages says what is uncertain in a model.** One walk, `uncertain_inputs`, finds the `MC.*` inputs at any include depth, names a file that two includes reach once, and refuses a distribution inside a formula; the refusal and `--plan` both read it.

### Fixed

- **A crafted `.xls`, `.xlsb` or `.ods` file no longer crashes `forge import` or makes it allocate without bound.** Forge reads workbooks with calamine 0.39, which fixes RUSTSEC-2026-0628 in calamine 0.38. It affects only importing a workbook, and changes no number.

- **An uncertain input of an included file is refused by its `@namespace.name`.** `forge calculate` and the what-if commands used to miss an `MC.*` input of a file under `_includes:` and fail later with an unknown function; they now say which input it is and that `--plan` (or a scenario that sets it) runs the model.

- **An uncertain input two includes down is found.** `forge calculate` and the what-if commands refuse it by its full name (`@costs.@market.flour`), and `--plan` and `forge simulate` draw and plan it, where they used to fail on an unknown function. An uncertain file that two includes reach is one input, drawn once, so the two copies agree in every simulated future, and `forge edit` makes an input of such a file uncertain.
- **A distribution inside a formula is refused, saying how to write it.** `=MAX(MC.Normal(2, 1), 0)` or `=MC.Normal(2, 1) + 1` failed as an unknown function in every command; each now names the input and says to give the distribution an input of its own, which `forge simulate` and `--plan` run.

### Removed

- **A scenario's override can no longer be a formula in Forge's library.** `ScalarOverride::Formula` and `ScenarioDefinition::with_formula` are gone. No model format accepted a formula there, so models and the command line are unchanged. An override is a number or a date.

<a id='changelog-10.0.0-rc.39'></a>
## [10.0.0-rc.39] - 2026-12-01

Model format 5.7.0 adds `decision:`, a choice between named options: `forge simulate` (its MCP tool, REST, forge-wasm and Forge Studio) gives each option's mean and share, the best choice, the EVPI and what knowing each uncertain input first is worth, and `--draws` writes the draws behind them, checked against R's `voi`. `forge validate` checks a model with `MC.` distributions at its plan instead of refusing it, and `forge game` takes `--plan`. No wrong answer was fixed, so the two weeks in docs/STABILITY.md still run from rc.37: no earlier than 2026-12-12.

### Added

- **Forge's sampling is checked against R on its own draws.** `validation/r/tests/analytics/sampling.yaml` has eleven models that Forge simulates with `--draws`, and R reads the draws: each input's distribution (Kolmogorov-Smirnov, or chi-squared for `MC.Discrete`, with R's `pnorm`, `punif`, `pbeta` and `plnorm`), one draw in each stratum under a Latin hypercube, the Gaussian copula's rank correlation for `monte_carlo: correlations:`, and the output's mean, standard deviation, percentiles and drivers as R works them out from the same draws. `MC.Discrete`, Latin hypercube sampling and correlations were not compared with R before. All eleven agree with R.

- **`forge simulate --draws <file.csv>` writes a decision's draws** (ADR-083, step 3): one row per draw, each uncertain input, then the decision's objective under each option, every number in full, so anyone can work the figures out again from them. The JSON of `-o` now has the decision under `decision`: each option's mean and share, the best choice, the runner-up's difference, the EVPI and each input's value, each with its standard error and method. `forge simulate` makes the decision of a model that has one, at one calculation per option per draw; its printed report shows it from a later step. The validation against R reads these draws: the EVPI equals `voi::evpi`, each input's value equals Forge's method written again in R, and each is within three standard errors of `voi::evppi(method = "gam")`.

- **Model format 5.7.0, with `decision:`: a choice between named options** (ADR-083, step 1). A model names its objective (`maximize: year.profit`, or `minimize:`) and two to twenty options, each with the inputs it sets in `scalars:`, as a scenario sets them. An option sets only inputs with a plain value, never an uncertain one. `forge validate`, `forge schema v5.7` and the editors' schema read it, and a decision needs a `monte_carlo:` section. The best choice, its share of the draws and what knowing every uncertain input first would be worth are worked out on the simulation's draws; `forge simulate` and its MCP tool show them from a later step of ADR-083.

- **`forge simulate` prints a model's decision.** A model with a `decision:` section gets a section in the report: each option's mean and the share of runs it is best in, the best choice (and whether the simulation can tell it from the runner-up), what knowing every uncertain input first is worth (EVPI), and what knowing each input alone is worth, largest first, as "about" figures. Below 5,000 runs it says the values lean low. The YAML of `-o` has the same figures under `decision:`, as the JSON did.
- **The `forge_simulate` MCP tool, its REST endpoint and forge-wasm's `simulate` give the decision.** Send `decision: false` to leave it out and skip the calculation of each option at every run; Forge Studio's ranges do.

- **Forge Studio's simulate card shows a model's decision.** After "Run the simulation", a model with a `decision:` section gets each option's mean and the share of runs it is best in, the best choice, what knowing every uncertain input first is worth (EVPI), and what knowing each input alone is worth, largest first, as "about" figures, with the note that fewer than 5,000 runs lean the values low. The figures are `forge simulate`'s for the same runs and seed (`studio/tests/decision.mjs`). The ranges under the model's cards still skip the decision.

- **What knowing each uncertain input before choosing would be worth** (ADR-083, step 2). Beside a decision's best choice and its EVPI, each uncertain input is valued on the simulation's draws by cross-fitted groups: grouped by value when it takes at most 20 values, so a rare state keeps its value, and in 20 blocks of its ranks otherwise. A value under three standard errors is reported as 0. An input the objective does not read is worth 0 without an estimate unless a correlation joins it to one it reads, and an uncertain column is listed as not checked. `forge simulate` and its MCP tool show the figures from a later step of ADR-083.

- **The guide says how to have an agent in a pipeline answer from Forge** (M-AGENT-PIPELINE). "An agent called from a program" in `docs/guide/ai.md`: install Forge where the pipeline runs, and say so in one line of the system prompt, with the model's path in the reply. Five fresh agents set up this way answered the five questions of `examples/questions` from Forge, each with its figures right, where agents answering in their head got the settlement wrong each time.

- **A guide page on what it is worth to find out** (M-VALUE-OF-INFORMATION-PAGE). `docs/guide/what-it-is-worth-to-find-out.md` declares a choice with `decision:` (model format 5.7.0) in the new `examples/questions/mortgage_or_tfsa_decision.yaml` and reads what `forge simulate` prints: each option's mean, the best, the EVPI and what knowing each uncertain input first is worth, with `--draws` to check it. The agent skill names `decision:` too.
- **`docs/FEATURES.md` has a section on `decision:`** (M-FORMAT-5-7-0), under Monte Carlo: the objective and options, how each option is calculated on the simulation's draws, what the report and its JSON give, and what the format before 5.7.0 does.

- **`forge game` takes `--plan`.** A game whose payoffs read an uncertain input (an `MC.*` formula) is played with each such input at its plan figure, as `forge calculate --plan` sets it; a scenario's own number for an input still wins. Without `--plan` the command now says what to run instead of "Unknown function: MC.PERT". `forge_game` and the REST game endpoint take `plan: true`, forge-wasm's `game` tool takes `plan`, Studio's game cards show an uncertain model's games at plan, and `forge insights` works out an uncertain model's games at plan and gives its `forge game` command with `--plan`.

### Changed

- **`forge decision-tree` prints what every choice at a decision is worth.** Under each decision in the policy it lists the choices with their expected values, the best first and the chosen one marked, so the settlement example now shows "accept $40,000.00 ← chosen" and "refuse $33,800.00" and not only the choice. Before, the other choice's value was only in the file `-o` writes.

- **The architecture pages cover `forge insights` and the 200-character error quote.** Page 09 has a section on the checks that run on the analysis cores, page 06 lists the tool, page 03 says how much of a formula an error quotes, and the ADR index says ADR-082 is built.

- **The architecture pages cover `decision:` and what changed in the code since 2026-11-25.** Page 09 has a section on a decision made on the simulation's draws (ADR-083), page 02 names format 5.7.0, page 01's rows name the decision and `forge insights`, page 04 says a cell is one of five kinds, page 07 lists `metadata.rs` and the jobs `ci.yml` has, and pages 06, 08 and 10 count the MCP tools and REST endpoints as the code does and list every place a new model format is written.

- **`docs/MAINTAINING.md` names `forge.intoto.jsonl` among a release's files.** The release job writes its one build attestation, with the five archives as subjects, to that file on the release page; the page now says so. The ADR index gives ADR-083's steps 1 to 3 as built.

- **The Gnumeric validation suite's own code is tested to 100%, and CI fails below it.** Nothing measured how much of `validation/gnumeric` its own tests covered, and its command line and engines had none. Its unused code is gone (a single-sheet CSV conversion, the non-streaming `run_all`, the serialization of results), its command line moved from `main.rs` into the library (`cli.rs`), and the runner is split by what it does (`staging.rs`, `csv.rs`, `verdict.rs`), with tests that run it in-process with scripts standing in for Forge, ssconvert and soffice. The Repository checks job now measures it and fails below 100% of lines, functions and regions (E-GNUMERIC-COVERAGE). The suite compares Forge with Gnumeric and LibreOffice exactly as before, and gives the same 2,181 passes and 1 skip in both modes; it has new `--ssconvert` and `--soffice` options naming the two programs.

- **rc.38's provenance file checked on the release.** `forge.intoto.jsonl` is one Sigstore bundle whose SLSA statement names the five archives with the digests of `checksums.txt` (E-SC-PROVENANCE-FILE done).

- **The R validation suite's own code is tested to 100%, and CI fails below it.** `validation/r` had about a fifth of its code covered by its own tests, and nothing measured it. Its unused code is gone (the two-sample KS statistics, a command runner with its output types, `compare_results` and others), its command line and Monte Carlo runner moved from `main.rs` into the library, where tests run them in-process with a script standing in for Forge and for Rscript, and the Repository checks job now measures it and fails below 100% of lines, functions and regions (E-R-COVERAGE). The suite compares Forge with R exactly as before; it has a new `--rscript` option naming the R program.

- **The generated cases cover twelve functions more (ADR-062).** `validation/sweep/generate.py` now draws `XNPV`, `XIRR`, `FORECAST.LINEAR` (judged by LibreOffice, as Gnumeric 1.12 has none), `PERCENTILE`, `QUARTILE`, `MODE.SNGL`, `STDEV`, `STDEVP`, `VAR`, `VARP`, `DEGREES` and `RADIANS`, 147 functions in all, so the pull request and weekly runs judge them against Gnumeric and LibreOffice. A sweep of over 200,000 cases on 2026-11-29 found no wrong answer in Forge. Three classes where both engines are the ones that differ are written down in `known.py` with their evidence: `PRICEDISC` on 30/360 from a settlement in February (the engines' own `DAYS360` counts as Forge does), `RATE` with a payment near 0, and `DB` where the depreciation is below 1E-12 of the cost (Forge's answers are the exact ones, worked out in 60-digit decimal arithmetic). Excel's answers to them are roadmap item E-EXCEL-CHECKS-PENDING.

- **A top-level group named `decision` stays a group before format 5.7.0.** `examples/realestate/realestate_flex.yaml` (format 5.4.0) has one and calculates as before. `forge upgrade --to 5.7.0` refuses a file with a group of that name and says to rename it first, as it refuses a group named `expect` for 5.6.0. `forge edit rename` renames a name in a decision's objective and options as it does in a scenario's.

- **The guide's rules for an agent say how to commit a model with `MC.` distributions.** Rule 6 of "Rules for an agent in your model repository" (`docs/guide/ai.md`) now says that `forge_validate` refuses such a model as `forge_calculate` does, and that it is committed once `forge_simulate` runs it. Before, rule 5's "commit only when `forge_validate` gives `passed: true`" could not be met by such a model, and two of five agents that followed the rules stopped to ask what to do.

- **The manual and the VS Code extension name model format 5.7.0.** `docs/FEATURES.md` lists nine formats, 5.7.0 with `decision:` among them, and says `forge upgrade --to 5.7.0` refuses a top-level group named `decision`; the extension's README says it checks 5.1.0 to 5.7.0, and its test requires the bundled `forge-v5.7.0.schema.json`.

- **The handoff skill ends by recommending the model and effort to run the handoff with.** After the prompt, one line says which model and effort the next session should start on and why, chosen for its first step (a lookup is light, judging results against reference figures is not).

- **The architecture pages say where the decision on the draws is shown.** Page 09 and the interfaces page (06) now say that the command line, its JSON and YAML, the MCP tool, REST, forge-wasm and Studio give a `decision:`'s figures, and the ADR-083 index row says all six steps are built.

- **Excel agrees with Forge on the four cells where Gnumeric and LibreOffice differ (ADR-062).** `PRICEDISC` on 30/360 from a settlement in February (two cases), `DB` where the period's depreciation is below 1E-12 of the cost, and `TEXT(1.005, "0%")` (101%) give Excel's answers in Forge. They are four cases of the Gnumeric suite, and the sweep's rules for them cite Excel (E-EXCEL-CHECKS-PENDING). No answer changes.

- **`forge validate` (and `forge_validate`, `POST /api/v1/validate`, Forge Studio) checks a model with `MC.` distributions at its plan.** It used to refuse every such model. Each uncertain input is at its plan figure, as `forge calculate --plan` sets it: every formula must resolve, a stored result must match the plan, and `expect:` must hold at plan. The output says "VALIDATED AT PLAN" and lists the figures, and the result's new `at_plan` field has them. A formula with no stored result is not a failure for such a model, since `forge calculate` cannot store one. `forge calculate` still refuses an uncertain model, and its message now names only `calculate`.

### Fixed

- **A pull request that changes only a roadmap runs CI.** `.asimov/**` was not in the paths that start `ci.yml`, so a change to `.asimov/roadmap/*.yaml` alone ran only CodeQL, and the lanes check of `validation/repo` (every roadmap parses, a finished item has its `built:` line) did not run before it merged.
- **The VS Code extension's test tries VS Code's YAML grammar again when GitHub refuses it for now.** `editors/vscode/test/grammar.js` downloads the grammar from raw.githubusercontent.com on each CI run, and a 429 (too many requests from the runner's address) failed the job on a pull request that did not touch the extension. A 429, a 5xx or a network error is now tried again, up to five times, after the wait the answer asks for or 5, 10, 20 and 40 seconds; any other answer fails at once, as before.

- **`forge insights` finds the inputs an included file's calculated column reads.** A formula reading `@prices.list.with_tax`, a column of the file included as `prices`, now leads to that file's inputs (`@prices.tax.rate`), as `@prices.name` of a scalar already did, so the break-even and turning-point checks sweep them. They were left out.

- **"Did you mean" prefers a name in the group written.** With `stall.open` and `season.open` in a model, the override `stall.opne` was answered "Did you mean season.open?", a name of another group. Among the closest last parts, the hint now takes the one in the group written, then the closest full name (E-CLOSEST-NAME-HINT).

- **An input's standard error under `decision` counts the choices made on each half of a group.** The standard error of each input's value in `forge simulate`'s JSON (and `forge_simulate`'s, REST's and forge-wasm's) was taken over the draws only. For an input worth nothing whose options' means differ a little, it was up to 14 times smaller than the spread of the estimate over seeds. It now adds how the estimate moves over eight ways of halving each group (ADR-083, addendum of 2026-11-30). Each estimate is unchanged, and an input worth nothing is still reported as 0. An input whose estimate was just above three of the old standard errors may now be reported as 0.

- **The Gnumeric suite reads a spec's table of a period column alone as a table.** `{start, count, unit}` as a table's only column was read as a scalar group, and left out of the case's model. No spec does this today (E-GNUMERIC-PERIOD-TABLE).

<a id='changelog-10.0.0-rc.38'></a>
## [10.0.0-rc.38] - 2026-11-29

`forge insights` says what is surprising in a model, each finding with the command that shows it, and Forge Studio's Analyze view shows them. `forge validate` checks a model that holds only a decision tree; `install.sh` finds the latest release where GitHub's release page is refused, and its error no longer names an old release; the release carries its build provenance as `forge.intoto.jsonl`. No wrong answer was fixed, so the two weeks in docs/STABILITY.md still run from rc.37: no earlier than 2026-12-12.

### Added

- **The release carries its build provenance as a file, `forge.intoto.jsonl`.** It is the signed SLSA provenance that `gh attestation verify` already checks, one Sigstore bundle on one line, whose subjects are the five archives, so a tool that reads only the release's files (OpenSSF Scorecard among them) finds it.

- **`forge insights` says what is surprising in a model, each finding with the command that shows it** (ADR-082). It checks whether an output reaches 0 when an input moves by 10% or less of its plan figure; whether the plan sits near the output's worst point across an input's sweep; whether a simulated mean is far from the figure at plan (and which uncertain inputs are why); whether a correlated driver's sign comes through its correlation rather than its own effect; and whether a game has several equilibria, one every player would leave together, or one a scenario changes. On `examples/bagel` it names the price at 15.97 against 16, the simulated mean of -15,925.94 against 786.32, and the price war both shops would leave (19,188.94 each against 21,489.38). A model or a folder of models; `--all` prints every finding, `-o` writes them as JSON or YAML, with what was checked, what was not and the thresholds. It is also the `forge_insights` MCP tool and its REST endpoint, and `insights` in the browser build. Nothing is written to the model. In Forge Studio, the Analyze view has a card that runs it on the open model, as it stands, and shows each finding with its command, and `forge_insights` is in the Tools view.

### Changed

- **ADR-068's status line says kinship-protocol's three game models are rewritten.** It listed the rewrite as left; they are `games:` sections that validate with today's Forge.

- **An error that quotes a long formula cuts it short.** A formula of more than 200 characters is shown by its first 200 and the number left out (`... (100 more characters)`); a formula nested 100,000 parentheses deep used to print 196 KB in its error. Shorter formulas are quoted whole, as before.

- **Fuzzing decided: none for now.** Forge's input is written by agents and skilled people, the engine is stateless, and a crash is let crash, with nothing in the engine catching it. Scorecard's Fuzzing check stays at 0 (E-SC-FUZZING).
- **Two items filed from that decision.** A panic should end one request and not `forge mcp` or the REST server (F-SERVERS-SURVIVE-PANIC, features lane), and an error that quotes a very long formula should cut it short (E-ERROR-LONG-FORMULA).

- **Sessions open and merge their own pull requests when CI is green.** `docs/SESSIONS.md` used to say only when the maintainer asks. A fresh agent reads a code change first, and the engine lane decides when to release. Scorecard's Code-Review check stays at 0, and the roadmap says why (S-SCORECARD-SETTINGS).
- **Pinned-Dependencies stays at 9 for now.** The one unhashed install is the games suite's comparison libraries, which run only in CI; it is not changed before 10.0.0 (E-SC-PINNED).

- **`forge validate` checks a model that holds only a decision tree.** It reads the tree as `forge decision-tree` does, says it is well formed (every node has branches, each chance node's probabilities add up to 1, every `next:` names a node, no path loops) and names the command that gives its answer; a broken tree fails, there and in the MCP and REST `forge_validate`. It used to warn "No tables or scalars found" and pass.

- **The roadmap tests agents as Forge's first users, not one person.** M-AGENT-FIRST-USER replaces T2-FIRST-USER: fresh agents are given an ordinary question with no word of Forge, with the MCP server, with the skill, or with nothing but web search, and each run records whether the agent modelled the question, found Forge, and got the answer right.

- **The printed simulations of a correlated model show the note on its drivers.** `docs/EXAMPLES.md`'s correlated model and `docs/FEATURES.md`'s launch print `(correlated -0.6 with financials.revenue)` and the like beside each driver in a `correlations:` entry, as `forge simulate` now prints it.
- **The READMEs of the VS Code extension, the Mermaid check and Forge Studio say `npm ci`.** Each folder commits a `package-lock.json` and CI installs from it; `npm install` is for adding or upgrading a package only.

- **The forge-modelling skill also reaches for Forge when a program asks for the answer** (M-AGENT-PIPELINE). Its description now says to use Forge rather than mental arithmetic or a one-off script even when the reply must be one line or a JSON object. Asked the five questions as a pipeline asks them, two agents in five opened the skill and answered from Forge, where none in five did before.

- **The forge-modelling skill fires on the questions people ask, and an agent can install Forge under its own permission check.** Its description names questions such as which job offer pays more, settle or go to court and how many sales a day break even, and says why to use Forge rather than a one-off script. The skill, the README's prompt for an AI and the prompts of `docs/PROMPTS.md` save `install.sh`, then run it, since an agent's permission check refuses a download piped into `sh`. In a trial of fresh agents given those five questions with no word of Forge, none used Forge with the old skill, and all five answered from Forge with the new one.

### Fixed

- **The repository checks stay covered 100% when `changelog.d/` is empty.** The check of each changelog fragment ran only while there were fragments, so the release of rc.37, which empties the folder, left it uncovered and failed CI's floor. It now takes the folder's files as input and is also tested on made-up ones.

- **`install.sh` finds the latest release where GitHub's release page is refused.** It reads where `releases/latest` redirects to without opening that page, then, if that fails, where the latest release's `checksums.txt` redirects to, then GitHub's API. Its error, when all three fail, names no release: it used to suggest `FORGE_VERSION=v10.0.0-rc.25`, and an agent on a limited network installed that release, twelve old.

- **The VS Code extension is packaged with minimatch 11.0.9.** `@vscode/vsce` brought minimatch 10.2.6, which a glob pattern can make slow (GHSA-g3hv-75wg-m249, moderate); no `vsce` release asks for a fixed one yet, so `editors/vscode/package.json` overrides it. Nothing in the extension changes. Scorecard read 7.1 on 2026-11-28, with Binary-Artifacts at 10.

<a id='changelog-10.0.0-rc.37'></a>
## [10.0.0-rc.37] - 2026-11-28

The what-if commands (`scenarios`, `compare`, `goal-seek`, `break-even`, `sensitivity`, `tornado`, `audit`) take `--plan`, so one file holds a plan and its uncertainty, and Forge Studio's Analyze view runs them at plan. A goal seek or break-even that finds no crossing says where it looked; `forge upgrade` raises 5.3.0 to 5.5.0 files, games included; `forge edit --uncertain` asks about every result. Wrong answer fixed: Forge Studio's Bayesian card was drawn at the plan in every scenario; it now follows the scenario chosen. The two weeks in docs/STABILITY.md start again from rc.37: no earlier than 2026-12-12.


### Added

- **The what-if commands take `--plan`, so one file can hold a plan and its uncertainty.** `forge scenarios`, `compare`, `goal-seek`, `break-even`, `sensitivity`, `tornado` and `audit` used to refuse a model with `MC.*` inputs. With `--plan` (`plan: true` over MCP, REST and in forge-wasm) they run it with each uncertain input at its plan figure, as `forge calculate --plan` does; a scenario can still set an uncertain input to its own number. On `examples/bagel/bagel_simulate.yaml` at plan, the break-even price is `bagel.yaml`'s 15.97 (ADR-076, addendum of 2026-11-26).

- **The README says how Forge is built** (M-HOW-BUILT): one maintainer directs AI coding agents that work in lanes, under rules they cannot switch off (100% coverage, pedantic lints on two Rust versions, inline tests, every way round them counted and held at zero), and nothing is taken on an agent's word.

- **`forge simulate` says when a driver's rank correlation is borrowed.** An input that is in a `monte_carlo.correlations` entry now shows the other input and the coefficient on its line in the drivers (`+0.359  @costs.wood.price_per_cord  (correlated 0.5 with assumptions.winter_lift)`), and the JSON (and so the `forge_simulate` tool over MCP and REST) has `correlated_with` on that driver. A wood price that looked like a driver of profit only rode on the cold winters it is correlated with; the line now says so. A model with no correlations prints as before.

- **`examples/questions/`: five models that each answer a question people search for, where one number is the wrong answer** (M-QUESTION-PAGES-TRIAL, step 2). A job offer's stock options (388,750 by the recruiter's story, nothing in 85 futures out of 100), the mortgage or a TFSA (the TFSA ahead in 59 futures out of 100), a food truck's break-even (55.19 meals a day, and 68.52 for nine profitable seasons in ten), matching a rival's price cut (a game, in two files until `forge game` reads an uncertain input at plan: match when more than a quarter of the customers would leave), and a settlement offer or the court (a decision tree: take the 40,000). Each figure is asserted in the tests against a calculation written outside Forge. Two findings are filed for the features lane: `forge game` has no `--plan`, and `forge decision-tree` does not print the value of the branch not taken.

### Changed

- **`CONTRIBUTING.md` says how to send a change.** It names the 4 to 8 minute pre-commit hook, says Rust 1.100.0 is only for the coverage run, says which lane's name a changelog file takes, and has the steps from a branch to a pull request. `docs/MAINTAINING.md` names the Scorecard workflow, the release date in `CITATION.cff` and the date `security.txt` expires; the repository checks hold them.

- **The release steps in `docs/MAINTAINING.md` match what rc.36 did.** They now name the SBOM and the Sigstore signature of each archive, the thirteen files a release page holds, the two other files whose version a release changes (`CITATION.cff` and `server.json`), and the `cosign verify-blob` check; the repository checks hold each.

- **The maintainer has reviewed the release steps in `docs/MAINTAINING.md`** (2026-11-26). The architecture roadmap records it. No behaviour changes.

- **The architecture pages and `docs/EMBEDDING.md` say `forge serve` serves every tool.** They described five operations; they now describe an endpoint for each MCP tool, the `400` and `422` answers of a tool endpoint, and the OpenAPI document (ADR-081).

- **The analysis-engines page says the what-if commands take `--plan`.** `scenarios`, `compare`, `goal-seek`, `break-even`, `sensitivity`, `tornado` and `audit` run an uncertain model at its plan figures by one rule, and the decision index names ADR-076's addendum.

- **The duplicate crate versions Forge allows are checked against the newest releases, and the reasons written next to them are corrected.** `getrandom` 0.3 is held on `wasm32` by `jsonschema` itself, not by `ahash` (0.8.14 no longer brings it), and `strum_macros` also holds `syn` 2. Nothing could be removed: the count stays at 4 (`syn`, `getrandom`, `r-efi`, `hashbrown`). No behaviour changes.

- **Four findings from a run of every example, and of a model written from scratch, are on the lanes' roadmaps.** For the manual lane (M-DEAL-BID-BRANCH, M-GAMES-EXPECT): the acquisition README's 91.73 for the 40% bid is right but printed by no command on the page, and only one of the ten games in `examples/games/` states its results under `expect:`. For the engine lane (E-MC-MESSAGE): `forge scenarios`, `compare`, `break-even`, `goal-seek`, `sensitivity` and `audit` say "Unknown function: MC.Triangular" on a file with uncertain inputs, where `forge calculate` says what to run instead. For the features lane (F-WHAT-IF-PLAN): those commands have no `--plan`, so an uncertain model needs a second file for its what-ifs. No behaviour changes.

- **The roadmap records rc.36 as the first release with an SBOM and signatures.** A16-SBOM and E-SC-SIGNED-RELEASES name the release run, its files, and the `cosign verify-blob` check that accepted them. No behaviour changes.

- **docs/SESSIONS.md says how to measure coverage, check an advisory or a signature, and find a duplicate crate from a fresh cloud container.** `cargo-llvm-cov` and the wasm32 target have to be installed first; osv.dev, scorecard.dev's API and Sigstore's TUF CDN are blocked, with what works instead; and `cargo tree -d --target all` shows the duplicates clippy counts. It also says how to measure the coverage of `validation/repo`, and how to wait for the pre-commit hook without the wait finding itself. No behaviour changes.

- **The one advisory Scorecard reports is named, with why it stays** (roadmap E-SC-VULNS). It is RUSTSEC-2026-0543, `chrono` unmaintained (informational, not a security flaw). `rmcp`, the MCP SDK, requires `chrono`, so it stays in the build until `rmcp` moves off it. No behaviour changes.

- **Forge Studio's Bayesian card follows the scenario chosen on the Model view.** It used to be drawn at the plan in every scenario. It now says which scenario it shows, and a new example set, A lender's loan (`examples/expected_loss.yaml`), has a network whose chances a recession or a boom moves.

- **Without `--plan`, a what-if command's refusal of an uncertain model says to add it.** It used to point to `forge calculate --plan`.
- **The MCP tool list's shared field descriptions are shorter**, to leave room for the new `plan` fields under its size ceiling.

- **The docs say `forge edit` changes a column of text.** docs/MCP.md, docs/FEATURES.md and the agent skill give the column of text beside the numbers and dates, with `--set 'products.name=[Basic, Plus Pro]'`, and say a column of true and false, or with an empty cell, is still refused.
- **The docs show every MCP tool over REST.** docs/FEATURES.md lists `POST /api/v1/<tool>` and `GET /api/v1/openapi.json` with a worked call (goal seek on `examples/starter.yaml`), and docs/MCP.md says the tools are also reachable over HTTP.
- **The README carries the MCP Registry name** (`mcp-name: io.github.mollendorff-ai/forge`) as visible text, so the registry can verify the crate once the next release is on crates.io; a test holds it equal to `server.json`'s name.
- **The acquisition example says how its 91.73 is worked out.** The command prints only the best path, so the page shows the arithmetic for the 40% bid and the 69% threshold, which `src/cli/commands/prediction/decision_tree.rs` asserts.
- **Every game in `examples/games/` states its results under `expect:`**, so `forge validate` checks them: the equilibria, the population shares, the tournament scores and the ranks, for the file as written and for each scenario. Each was worked out outside Forge. New scenarios state what only a comment said: `inspection.yaml`'s `lenient` and `harsh` (the audit rate at a penalty of 2 and 8) and `continuation.yaml`'s `short_matches` (a chance of 0.4, under the threshold).

- **A short "How this is built" section for the README is on the manual lane's roadmap (M-HOW-THIS-IS-BUILT).** The evaluation of rc.36 found that the README discloses the AI authorship but does not show what the maintainer decides: the rules in `AGENTS.md`, the lanes, the ADRs, and that every pull request is his to open and merge. The item asks the lane for a few paragraphs that say only what the repository shows, with the maintainer's own words on what he decides.

- **The pipeline page's runs are the rc.35 workflow's.** Its "It has run" table links four pull requests of `forge-pipeline-example` on 2026-11-26: the workflow moved to rc.35 and a price change with its results calculated pass, and a price change and a new formula with no results fail, both at "Every stored result is what its formula gives", since `forge validate` now fails a formula with no stored result itself. The earlier table was rc.34's, with a step of its own for that case.

- **`CONTRIBUTING.md`: when two lanes fit a changelog fragment, either will do.** It used to say the maintainer moves the file; the lane in a fragment's name is a label only, and the file is gone once a release collects it.

- **`docs/SESSIONS.md` names two traps a session met.** In a fresh clone the pre-commit hook may not be installed until the main crate's tests are built, so a commit checks nothing; and two pull requests that move roadmap items to `done:` conflict, which is resolved by keeping every item from both sides.

- **The VS Code extension's check and the Mermaid check install their npm packages from a committed lockfile.** `editors/vscode` and `validation/mermaid` had no `package-lock.json` (both were ignored), so CI's `npm install` took the newest version of every dependency of their dependencies on the day it ran. Both now commit one and CI runs `npm ci`, which is what Scorecard's Pinned-Dependencies check asks of a build. No behaviour of Forge changes.

- **CI measures the coverage of the repository checks (`validation/repo`) and fails below a floor.** The checks of the docs, examples and rules are code too; they now run under `cargo llvm-cov` in the Repository checks job, which names each file with a miss and fails when lines, functions or regions fall below their floor (98.9%, 98.6% and 98.6%, a tenth below today's). The floors only rise, to 100%. No behaviour of Forge changes.

- **The repository checks (`validation/repo`) are covered 100%, and CI holds that floor.** What was untested was the failing half of each check, the code that only runs when the repository breaks a rule: its message, and what it counts. Each check now takes its input as an argument and is tested on the repository, which passes, and on a made-up input that breaks the rule, which fails with the message. The three floors of the Repository checks job are now 100% lines, functions and regions. No behaviour of Forge changes.

- **The coverage floors of the repository checks (`validation/repo`) rise to 99.0% lines, 98.7% functions and 98.7% regions**, from CI's own first measurement (99.06%, 98.71%, 98.77%). They only rise, to 100%. No behaviour of Forge changes.

- **Five items in the features roadmap's backlog, from a model written from scratch** (a fictional floating sauna, with v10.0.0-rc.36). Two are fixes it ran into: `forge simulate` names a driver's correlation next to its rank correlation (F-DRIVERS-CORRELATED), and a goal seek that finds no crossing says where it looked (F-GOAL-SEEK-NO-CROSSING). Three are proposals, each to start with an ADR: `forge insights`, which says what is surprising in a model (F-INSIGHTS); write-ups whose numbers Forge fills in and `forge validate` checks (F-RECEIPTS); and the value of knowing each uncertain input before choosing (F-VALUE-OF-INFORMATION). No behaviour changes.

- **The games' roadmap item is closed.** Every part of its acceptance is built and checked (roadmap T2-GAME-THEORY, ADR-068): the `games:` section, `forge game`, the tournaments, ten examples in `examples/games`, and the checks against Gambit, axelrod and R. Nothing in Forge changes.

- **A goal seek or break-even that finds no crossing says where it looked and what it found there.** It used to say only that the target "may not be achievable". It now names the widest range of the input it tried and the output at each end, and when the output changes sign between the ends without reaching the target, as a division by a result that passes zero does (`payback = build / profit` jumps through infinity at the break-even price), it says so and suggests seeking a target on that result instead.

- **Lesson 5 runs a what-if command on its uncertain model with `--plan`.** `forge break-even bagel.yaml --output-var year.profit --vary shop.price_per_dozen --plan` gives 15.08, the break-even price lesson 2's file gives with plain numbers. The page said the what-if commands take `--plan` but showed none, so the documentation services that index Forge had nothing to answer from.

- **The question-pages trial has its five questions, written down with why each was chosen** (M-QUESTION-PAGES-TRIAL, step 1): salary or stock options, the mortgage or a TFSA, a food truck's break-even, matching a rival's price cut, and a settlement offer or the court (the old car was chosen first and set aside once searched). T2-FIRST-USER now says adoption became a goal for this trial. No behaviour changes.

- **A trial of five question pages on mollendorff.ai is in the manual roadmap's backlog** (M-QUESTION-PAGES-TRIAL): five pages, each answering a question people search for and opening its model in Forge Studio, measured for four weeks before deciding whether to write more. No behaviour changes.

- **The guide and the example files say the what-if commands take `--plan`.** Lesson 5 and `docs/FEATURES.md` name `scenarios`, `compare`, `goal-seek`, `break-even`, `sensitivity`, `tornado` and `audit` beside `forge calculate --plan`, with the bagel's break-even price at plan, 15.97; the comments of `bagel_simulate.yaml`, `microgrid_risk.yaml` and `realestate_risk.yaml` and the bagel README no longer say only `forge simulate` can run an uncertain model.

- **docs/SESSIONS.md has four more lessons from measuring a crate's coverage and checking a pull request's branch:** a coverage run of one crate merges the old data of another unless it starts clean; clippy on the newest Rust has to be installed as a component and has lints the oldest lacks; a second checkout needs the first's `target/` linked in; and the hook cannot be skipped. A finding for the manual lane, `npm ci` in two READMEs, is in its backlog (M-NPM-CI-READMES). No behaviour changes.

- **`examples/microgrid` and `examples/realestate` are one file each, the plan and its uncertainty.** `microgrid_risk.yaml` and `realestate_risk.yaml` are folded into `microgrid.yaml` and `realestate.yaml`: each of the five uncertain inputs has its plan figure as `value:` and its range as `formula:`, so the plan is the same and the two can no longer drift. Run the what-if commands with `--plan`; `forge simulate` draws the ranges, with the same percentiles as before. In Forge Studio each set has one model for both questions.

- **Forge Studio's "what drives it" list says when a driver is correlated with another input.** An input named in a `monte_carlo.correlations` entry now has a line under it, such as `correlated -0.7 with harvest.price_per_tonne`, as `forge simulate` prints it, because its rank correlation with the output can come through the input it moves with. A model with no correlations is drawn as before.

- **The question pages are live on mollendorff.ai from 2026-11-28**, which starts the four weeks of the trial's measure (M-QUESTION-PAGES-TRIAL, step 5, to 2026-12-26). The roadmap item says so. No behaviour of Forge changes.

- **The five question pages are written, in English and French, in the repository of mollendorff.ai** (M-QUESTION-PAGES-TRIAL, step 3): each opens its model from `examples/questions/` in Forge Studio with a link that carries the model after the `#`. No behaviour of Forge changes.

### Fixed

- **The what-if commands say why they cannot run a model with `MC.*` inputs** (roadmap E-MC-MESSAGE). `forge compare`, `goal-seek`, `break-even`, `sensitivity`, `scenarios` and `tornado` said `Unknown function: MC.Triangular` (a function Forge knows) and listed every formula downstream as not calculated; `sensitivity` printed `ERR` in every row. Each now gives `calculate`'s message: which inputs use `MC.*` distributions, that the command cannot evaluate them, and to run `forge simulate` or `forge calculate --plan` instead. `forge audit` still shows the trail, with that message as its warning. The MCP tools and REST endpoints of these commands say the same.

- **`forge edit --uncertain` asks the simulation it adds about every result, the year's profit included.** When a model had no `monte_carlo:` section, the one written for it listed only the results no other formula reads, so a profit that a margin reads was left out: on the bagel shop, six outputs without revenue and profit. It now lists every scalar with a formula, in the file's order.

- **`forge upgrade` raises a 5.3.0, 5.4.0 or 5.5.0 file, games and dates included, by changing its version line only.** A 5.5.0 file with `games:`, or a 5.4.0 file with a date as a scalar, was refused with "'c' is a plain number, which is the short form of model format 5.1.0", after a warning that its comments could not be kept. Every format from 5.1.0 on is already in the short form, so its comments and layout are now kept as they are.

- **Forge Studio's Analyze view runs an uncertain model's goal seek, break-even, tornado and scenarios at plan.** It sends `plan: true` to each, as its Model view does to `calculate`, where it used to show Forge's refusal. On `bagel_simulate.yaml` the break-even price and a goal seek are `bagel.yaml`'s; a model with no uncertain input gives the same answers as before (ADR-076, addendum of 2026-11-26).

- **Forge Studio's formula suggestions offer a function with a dot.** Typing `=MC.` in a formula now offers `MC.Normal(`, `MC.PERT(` and the others; they were never offered, since a word with a dot was taken for a name.

### Removed

- **Sixteen Python packages at the repository's root.** A pip download for `CITATION.cff` was committed by mistake; nothing used them, and Scorecard counted them as binaries.

<a id='changelog-10.0.0-rc.36'></a>
## [10.0.0-rc.36] - 2026-11-26

`forge edit` changes a column of text, and `forge serve` serves every MCP tool over REST with an OpenAPI document (ADR-081). Each release now carries a CycloneDX SBOM and a keyless Sigstore signature for every archive, the repository is rated by OpenSSF Scorecard and analysed by CodeQL, and `CITATION.cff`, `security.txt` and an MCP Registry entry (`server.json`) describe Forge to tools. No wrong answer was fixed, so the two weeks in docs/STABILITY.md still run from rc.35 (2026-12-09).

### Added

- **Each release carries an SBOM and a signature for every archive.** `forge.cdx.json` (CycloneDX, made from `Cargo.lock` by `cargo-cyclonedx` 0.5.10) lists what is inside the binaries. Each archive and the SBOM have a keyless Sigstore bundle beside them (`<file>.sigstore`); check one with `cosign verify-blob --bundle <file>.sigstore --certificate-identity-regexp 'https://github.com/mollendorff-ai/forge/' --certificate-oidc-issuer https://token.actions.githubusercontent.com <file>`.

- **An OpenSSF Scorecard of the repository, and its badge** (roadmap A17-SCORECARD). `.github/workflows/scorecard.yml` rates how the repository is run (pinned actions, a security policy, signed releases and the rest) weekly and on every push to `main`, publishes the score, and uploads the findings to the Security tab; the README shows the badge. Both actions it uses are pinned to a commit, and a test in `validation/repo` now fails when any action in any workflow is not.

- **`forge edit` changes a table's column of text** (ADR-075, roadmap F-EDIT-TEXT-COLUMN). `forge edit model.yaml --set 'products.name=[Basic, Plus Pro]'`, and `forge_edit`'s `set_value` with `"value": ["Basic", "Plus Pro"]`, give each row's text. A row whose text is the same keeps its bytes. A changed row keeps its quotes: `'single'`, with a `'` doubled, or `"double"`, escaped. A plain row stays plain when YAML reads it back as the same text (`Zürich-Nord`, `假设.单价`); otherwise it is double-quoted (`"12"`, `"true"`, `"a: b"`). Comments and the list's style stay. Until now a column of text was refused (`it is a column of text; edit changes a column of numbers or of dates`). A number given for a row of text is refused, and so are texts that would make Forge read the column as dates.

- **Every MCP tool is served over REST, with an OpenAPI document** (ADR-081, roadmap T3-API). `forge serve` answered five operations: `validate`, `calculate`, `audit`, `export` and `import`. It now serves the other 18 tools at `POST /api/v1/<name>`, named as their commands are (`goal-seek`, `simulate`, `decision-tree`, `edit`, ...). The body is the tool's arguments, as an MCP client sends them, and the answer is the tool's JSON in `data`. A tool that fails answers 422 with its message, and a body that is not JSON answers 400. Each endpoint runs the MCP tool itself, so the two give the same answers, and the token and `--root` hold for every one. `GET /api/v1/openapi.json` answers an OpenAPI 3.1 document of every endpoint, made from the schemas the MCP server lists, so it describes exactly what the server reads. The five existing endpoints are unchanged.

- **`llms.txt`, `context7.json` and `.devin/wiki.json` tell the services agents use to look up a library what Forge is and which pages to read.** GitMCP was answering from an old index (five MCP tools, paths of the author's own machine); it now has an index of the current guide, the skill and the reference.

- **`CITATION.cff` and `.well-known/security.txt`.** GitHub now offers "Cite this repository" for Forge, and the security contact is in the form tools read. A test holds each against `Cargo.toml` and `SECURITY.md`.

- **CodeQL analyses the Rust source and the workflows' YAML.** It runs on pull requests, on `main` and every Wednesday, and its findings go to the repository's Security tab (`.github/workflows/codeql.yml`).

- **`server.json`, Forge's entry for the official MCP Registry.** It names the crate and the command (`forge mcp`), and a test holds its version and addresses against `Cargo.toml` and the binary, so a release that leaves it behind fails.

### Changed

- **The architecture pages say what ADR-078 to ADR-080 built.** The testing page lists every check of the repository's documents, the interfaces page says how a Studio link carries a model and what the page's Content Security Policy limits, the analysis page says how a simulation of huge values is summarized, and the overview points to the documentation index.

- **The docs no longer say how many unit tests Forge has** (roadmap E-DOC-COUNTS). "over 3,350 tests" went stale with every merge, turned `main` red when another lane's merge crossed a step of 50, and says nothing about quality. `README.md` and `VALIDATION.md` now name what the tests check; the numbers that stay are the ones a reader can verify: the coverage badge, the exact count of Gnumeric cases, and the comparisons with R, Gambit and Excel. `validation/repo` no longer counts tests, and fails if a count comes back.

- **Forge is worked on in four lanes, and a change's changelog entry is a file of its own** (roadmap E-LANES). Several agent sessions work on Forge at once; each now works in one lane (engine, manual, features, architecture) with its own roadmap in `.asimov/roadmap/`, as `AGENTS.md` and `.asimov/project.yaml` say (asimov 3.6.0 reads the lanes). A change's changelog entry is a new file in `changelog.d/`, which `make changelog` collects into `CHANGELOG.md` with scriv when a release is made, so two pull requests no longer edit the same lines. `docs/SESSIONS.md` has how a session works here, imported by `CLAUDE.md`. `validation/repo`'s `lanes` check holds it: every lane has its roadmap, no item id is in two places, each fragment has only the four headings, and nothing is written under `[Unreleased]` by hand. The protocol files in `.asimov/` are asimov 3.6.0's, and the files asimov 1.x left there are gone.

- **The features roadmap closes T2-SCENARIO-CHECKS and T2-BAYESIAN-LINK, which waited on kinship-protocol's release.** Its v0.8.0 states its figures under `expect:` and checks them with `forge validate`, and all 22 of its models that CI validates pass with rc.35. What was left of the Bayesian item, Forge Studio's card passing the chosen scenario, is its own item, F-STUDIO-BAYESIAN-SCENARIO. No behaviour changes.

- **The MCP tool list is 8.6% shorter** (roadmap T3-MCP-TOKENS): 27,661 bytes where it was 30,262 (measured as the JSON of `tools/list`, which every client reads at the start of a session). The `includes` field's doc, repeated in 17 tools, is one line; `forge_edit`'s description no longer lists the ops its schema already describes; `forge_game`'s is shorter. The 23 tools, their names and their parameters are unchanged.

- **The pipeline example repository's rc.35 update is on the manual lane's roadmap** (M-PIPELINE-EXAMPLE-RC35): forge-pipeline-example still runs rc.34's workflow, so the guide's "It has run" table no longer names the step where its third pull request fails. No behaviour changes.

- **The pipeline example and the modelling skill assume Forge 10.0.0-rc.35.** `examples/pipeline/forge.yml` installs rc.35 and no longer checks `uncalculated` with `jq`, since `forge validate` now fails a formula with no stored result; the skill drops its notes for older releases.

- **The README is the front door.** It opens with a door for each reader (new to Forge, working with an AI, building a pipeline, embedding Forge, changing Forge), each to the page the documentation's index starts that reader on, then tells the bagel shop's first year in five checked commands: its profit, its break-even price, the tornado, the price for an 80% chance of a profit and the price war across the street. The table of checks says which job runs each one on a pull request instead of a dated result; the results and their dates are in VALIDATION.md. `validation/repo` now checks every link and anchor of the README, its five doors and that table.

### Fixed

- **A pull request that changes only pages runs the repository checks** (roadmap E-CI-DOCS-PATHS). CI's path filter had no `docs/**`, `**/*.md` or `skills/**`, so a pull request of pages ran only the Mermaid check; the checks of the docs now run on it, and a test in `validation/repo` holds the filter.

- **What three fresh readers tripped on, following the docs with rc.35.** Lesson 3 says what to do when `git commit` stops for want of a name and email; lesson 1 shows and explains the line `forge audit` prints when the file's stored result is out of date. The skill's `forge edit --formula` example changes a formula the model has, where it named one it does not (and `--add` adds one). docs/MCP.md shows the `initialize` handshake for a client wired by hand, and its Claude Code command matches the guide's. The pipeline page and `examples/pipeline/README.md` no longer say the workflow reads `uncalculated` (rc.35's `forge validate` fails such a formula itself); the runs recorded on 2026-11-24 say they were rc.34's workflow. The AI page counts its four ways.

## [10.0.0-rc.35] - 2026-11-25

Wrong answers fixed: `ROW(reference)`, an array `IF` with an error in one branch, the `*IFS` functions over ranges of different sizes, `DDB` with a period or a life under 1, `PMT`, `PV`, `IPMT` and `PPMT` over any number of periods, and `CUMIPMT`, `CUMPRINC` and `VDB`, which could hang; a number of more than 15 digits is read as Excel reads it, and a simulation of huge values prints numbers. `forge validate` now fails a formula with no stored result, so a model `forge calculate` never ran on no longer passes the gate. `forge edit` changes a game's payoffs, settings, strategies, players and habits and a table's columns, and Forge Studio edits games on their cards and opens a model carried in a link (ADR-080). The documentation has a guide of six lessons on one model, pages for Studio, AI agents, pipelines, embedding, contributing and releasing, an index and an agent skill, each held by a test; coverage is 100% and no lint is allowed in any crate. Wrong answers were fixed, so the two weeks in docs/STABILITY.md start again from rc.35 (2026-12-09).

### Added

- **An index of the documentation, `docs/README.md`** (ADR-078, roadmap A10). Five rows say where each kind of reader starts (new to Forge, working with an AI, building a pipeline, embedding Forge, changing or releasing it), and every page of `docs/` follows, by what it holds. The main README's documentation table leads to it, and `validation/repo/src/docs_index.rs` fails if a page of `docs/` is not linked from it (or a post from the posts' index), if a link goes nowhere, or if the README does not lead to it.
- **A tour of Forge Studio, with pictures taken from the page** (roadmap A8-STUDIO-GUIDE). [`docs/guide/studio.md`](docs/guide/studio.md) opens the bagel shop, changes the price and follows the change into the YAML and the year's results, then shows the six views, the help on each heading, saving, links and working offline, and ends by checking the two numbers it shows with `forge calculate`. `studio/screenshots.mjs` makes its six pictures (a third argument names their folder, `docs/guide/img`), and `validation/repo/src/studio_guide.rs` fails if a picture has no alternative text or file, is not one the script makes, or the script makes one the page does not show, or if a test the page names is not in `studio/tests/`.
- **A Forge Agent Skill, for an agent that models with Forge in a shell or through the MCP server** (roadmap A12-FORGE-SKILL). [`skills/forge-modelling/SKILL.md`](skills/forge-modelling/SKILL.md) follows the [Agent Skills specification](https://agentskills.io/specification): the install line, a model with a group of scalars (`{formula: "=..."}`) and a table (a bare `"=..."`), calculate and then validate, `forge validate` as the verdict (its exit status; `passed` from `forge_validate`), `forge edit` for a change, one result audited and worked out by hand, the YAML at the end, the messages a model gets most, and the same steps as MCP tools. [The guide's AI page](docs/guide/ai.md#the-forge-skill) says where to put it in Claude Code, in Claude and in other clients. A check in `validation/repo` (`skill.rs`) holds it to the specification's rules, runs every command it shows and compares what is printed, and makes each call of its MCP table against `forge mcp`; `install_script.rs` checks its install line.
- **A set-up page for contributors, a page on making a release, a page on embedding Forge, and the library's own front page** (roadmap A9-ROLES). [`CONTRIBUTING.md`](CONTRIBUTING.md) now says what to install (Rust and its MSRV, the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`, Node 22, `markdownlint-cli2`, Gnumeric, LibreOffice 24.8, R, Python for the games) and which `make` target uses each; [`docs/MAINTAINING.md`](docs/MAINTAINING.md) says what happens when a version reaches `main` (the tag, the five builds, the checksums and attestations, crates.io, Homebrew, Studio) and what a release changes; [`docs/EMBEDDING.md`](docs/EMBEDDING.md) shows the four ways in (the library, `forge serve`, `forge-wasm`, `forge mcp`); and `src/lib.rs`, the docs.rs page, no longer opens "YAML formula calculator with Excel-style arrays": it says what Forge is and runs a model from a string as a doctest. `validation/repo/src/roles.rs` holds each page to the files that state its claims, and sends EMBEDDING.md's REST request to a running `forge serve`. It found a link in CONTRIBUTING.md to a file that had become a folder (`src/cli/commands/examples.rs`). `src/lib.rs` is now among the places `doc_counts` checks for the function count.
- **A Studio link that carries a model after the #** (ADR-080, roadmap A7-STUDIO-LINK). `https://forge.mollendorff.ai/#name=bagel.yaml&gzip=…&name=costs.yaml&yaml=…` opens the files in Studio: `yaml=` is a file's text percent-encoded, as an AI or a person writes it, and `gzip=` its text gzipped in base64url, a third as long, as Files' new Copy writes it for the open model. The part of an address after `#` is never sent to a server, so a linked model reaches only the tab that opens it. Studio removes the link from the address bar once read, asks before it replaces files of your own or an edited example, and names what is wrong with a link it cannot read, keeping what was open. The page now has a Content Security Policy: only its own scripts run and it can reach only its own address, so a model's text, drawn as text, could not send anything elsewhere even if it got past an escape. An address with `?example=` over files of your own, or an example you edited, now asks before it replaces them, as a link does; it used to replace them without a word. `studio/tests/link.mjs` opens the mortgage, the bagel shop and the starter model from links and finds every result equal to `forge calculate`'s, and fails if any request to the server carries part of a model.
- **Five Gnumeric cases for `DDB` with a period or a life under 1** (`validation/gnumeric/tests/edge/edge_date_finance_sweep.yaml`). Forge reads a period after 0 and before 1 as the first period, and a life under 1 as taking all down to the salvage; Gnumeric 1.12.56 gives the same on each case (200, 33,485.964492, 900, 0 and 20.2425109464), so CI now holds it, where only a unit test did. Excel for iOS gives the same on all five (2026-11-24, to 0.000001; `DDB(1000, 100, 10, 0.5)` is 200), so the cases are Excel's as well as Gnumeric's. LibreOffice 24.2 answers Err:502 for a period under 1, and is the engine that differs.
- **What moves a game, on its card, and an included file folded** (ADR-076 decision 5, roadmap S-GAMES-EDIT). `game` answers each game's `inputs`: every scalar without a formula, or with a distribution, that its payoffs, dynamics or tournament read, followed through formulas, a tournament's round, the Bayesian network and into included files (`src/core/array_calculator/inputs.rs`). The bagel's price war is moved by 13: 5 of `price_war.yaml` and 8 of `bagel.yaml` and `costs.yaml`, such as `@plan.assumptions.price_per_dozen`. Studio draws them as input cards under "what moves it" on the game card, the same cards as in their groups, and an included file's groups are folded under one line (`from bagel.yaml: 4 groups, 1 table`), so the price war and its inputs fit on two screens. `is_distribution` moved from `edit` to `monte_carlo`, where the calculator reads it too.
- **A game of players alike has its payoffs changed on its card in Studio** (ADR-076 step 5, roadmap S-GAMES-EDIT). The count form writes one payoff for each strategy (`pg.payoffs.keep`) over every column of its table; under the table each strategy has a button, shown while "change this game" is open, that changes it with `set_formula` or `set_value` (the engine already took these paths). The row changes in every column, and Forge's refusal is shown as it words it (`studio/tests/gameedit.mjs`, on the public goods game).
- **`set_habit`: the habit a tournament's player plays is changed with `edit`** (ADR-075, ADR-076 step 5, roadmap S-GAMES-EDIT). `forge edit --set-habit rivalry.players.copycat=random`, `forge_edit`'s `set_habit` with `plays`, and forge-wasm's `edit` write the habit where the file has it (`copycat: tit_for_tat`, or the `plays:` of `{plays: random, cooperate: 0.5}`), in the file's quotes, and read the model back with exactly that habit changed. A chance the player has stays, so Forge refuses a habit that does not take it (`random` takes `cooperate`, `generous_tit_for_tat` `forgive`) and says so; so does a roster two tournaments share. Every habit of every player of every example's tournaments was changed and back: 112 byte for byte, 95 refused for those reasons.
- **A workflow that checks a repository of models on every pull request, and the guide's page about it** (roadmap A6-GUIDE-PIPELINE). [`docs/guide/pipeline.md`](docs/guide/pipeline.md) shows `forge validate` as the gate, the exit codes (0, 1 and 2), `forge report --format json` and its `uncalculated` list, and what a pull request's diff shows. [`examples/pipeline/forge.yml`](examples/pipeline/forge.yml) fails a pull request whose stored results are out of date or that adds a formula without its result, and shows the results on the run's page; it has run, green and red, in a repository of its own, and the page links the runs.
- **`AGENTS.md` holds the rules for every coding agent; `CLAUDE.md` imports it** (roadmap A11-AGENTS-MD). The rules that were in `CLAUDE.md` (100% coverage, nothing switched off, tests inline) are now where Codex, Cursor, Gemini CLI and the others look for them, and `CLAUDE.md` is the one line `@AGENTS.md`. A check in `validation/repo` fails if the import goes or a rule is in both files.
- **A tournament's length, noise and players' chances, and a game's dynamics, are changed with `edit` and on their cards in Studio** (ADR-075, ADR-076 step 5, roadmap S-GAMES-EDIT). `set_value` and `set_formula` take `rivalry.tournament.noise`, `.rounds` or `.continuation`, `axelrod.tournament.players.rand.cooperate`, `price_war.dynamics.generations`, `.baseline` and `.start.hold`, as they take a payoff. A `noise` or a `baseline` the file leaves at its default is added, after the last key of its block (or in its braces). `forge game` answers each game's `settings`: the name of each of these numbers as `edit` takes it, with its formula or its number. In Studio, "change this game" shows each of them under the game, with a tap to change it.
- **A game's payoff is changed with `edit`, and on its card in Studio** (ADR-075, ADR-076 step 5, roadmap S-GAMES-EDIT). `set_formula` and `set_value` take a payoff cell: `stag_hunt.payoffs.hare.stag` (and, when a cell is a list of payoffs, its player last: `inspection.payoffs.cheat.audit.human`; in a game of players alike, its strategy: `public_goods.payoffs.keep`). The payoff is written where it is in the file's own style, and Forge keeps the change only when it reads the model back valid with exactly the cells written there changed (a symmetric game's second player reads the first's). `forge game` answers, in each cell, `written`: where each payoff is written as `edit` names it, and its formula when it is one. In Studio, "change this game" shows each payoff's formula under its value; a tap opens it, to be changed to another formula or a number, with Forge's message when it refuses.
- **A unit or notes column headed in another language is kept when a workbook is imported.** A drivers sheet headed `Unité`, `Einheit`, `Unidad`, `Unidade`, `Unità`, `单位` or `単位` now gives each scalar its `unit:`, and one headed `Remarque`, `Anmerkung`, `Observaciones`, `Comentários`, `Commento`, `备注` or `備考` (and their plurals) its `notes:`; before, `forge import` dropped the column with a warning. Any other header is still named in a warning, which now says which languages are read.

### Changed

- **Forge's help says how a formula is written, the sign of a loan payment, and where to start** (roadmap A14's trial). Two fresh agents, given a loan to model, each had to guess two things: `forge calculate --help` now has WRITING A FORMULA (a scalar's formula is a mapping, `{formula: "=..."}`, and `calculate` adds its result as `value:`; a table column's is a bare string, worked out row by row), and `forge functions` and `docs/FUNCTIONS.md` say that `PMT`, `IPMT` and `PPMT` are negative for a loan received, as in Excel. The first example of `forge --help` is `forge examples starter`. Tests hold each: the two models of the help are calculated and give what it says, and the three functions give the sign their description states. `make docs-cli` opens each block of the CLI reference with `text`, so the generated page passes the Markdown lint.
- **`forge edit` changes a table's column of numbers or dates** (ADR-075). `forge edit model.yaml --set 'months.sales=[100, 120, 90]'`, and `forge_edit`'s `set_value` with `"value": [100, 120, 90]`, give one value for each row: each row whose value changes is written, the others keep their bytes (`20.00` stays `20.00` when it is given as `20`), and the list keeps its style, flow or block, and its comments. A list of another length is refused, since a column's rows are not changed, and so is a column of text, of true and false, or with an empty cell, each saying so. Until now `edit` refused every table's column of values (`it is a table's column of values, which edit does not change yet`), so a what-if on one product's price meant changing the file by hand. A `value` in `--changes` or `forge_edit` that is not a number, a text or a list is now refused with what a value is, where it was `data did not match any variant of untagged enum Value`. Both were found by a fresh agent following the Forge skill.
- **`make check` lints the Markdown files a change touches, not every page** (roadmap A9-ROLES). Its last step, `make validate-docs`, failed on 82 pages that were written before the lint existed (CHANGELOG.md alone has 296 errors), so no clone got `make check` green. It now lints the files that differ from `origin/main` and the new ones (not CHANGELOG.md, which every change touches), so a page you write must lint clean and a clone with no changes passes. `make validate-docs-all` lints every page, as `validate-docs` did.
- **`forge import` reads `COLUMN` back as Forge's, where Excel counts as Forge does.** `COLUMN()` in a table's row and `COLUMN` of a table column's header cell, which `forge export` writes, come back as `COLUMN()`, `COLUMN(z)` (the row's own table) and `COLUMN(t.z)`, and calculate the same: `=COLUMN('u'!$B$1)` in a row is `=COLUMN(u.q)`, in a scalar too. Excel's number is Forge's only on a sheet whose table starts in column A and whose every column has a header and a name of its own (a column with neither is left out of the model, and every column after it would count one less), so on any other sheet, and for `COLUMN` of another cell, of a range, in a scalar's or a total row's cell, or of an included file's table, the formula is still imported as its value, with a warning. The Gnumeric cases of `COLUMN` pass after an export and import.
- **`forge import` reads a sheet of inputs headed in French, Chinese or any language as scalars** (roadmap T1-IMPORT-OTHER-LANGUAGES). A sheet of labels and values was a sheet of scalars only with `Value` over its values, so a French sheet headed `Hypothèse`, `Valeur`, `Unité` came in as a table, and every formula reading it came in as a value, with a warning. Now a sheet of labels is a sheet of scalars, whatever its header says, when the other sheets read its values one cell at a time: at least once, never as part of a range, and never row by row beside their own rows unless the row is fixed (`$B$2`). `Prix unitaire` on `Hypothèses` is `hypothèses.prix_unitaire`, `单价` on `假设` is `假设.单价`, and `=B2*Hypothèses!$B$2` in a table is `=volume * hypothèses.prix_unitaire`. A sheet read as a range (a lookup), or row by row as a table reads another, is a table as before.
- **`forge validate` fails a formula with no stored result, and names it.** A file passes only when every formula has its result stored, each is what its formula gives, and every `expect:` is met. Until now a formula never calculated passed, with a line counting it, so a model that `forge calculate` had never run on passed the gate. Now it exits with 1: `Error: Validation error: 4 formula(s) have no stored result (year.revenue, year.profit, year.margin, year.worst_month): run forge calculate`. The verdict is the engine's, so every surface reads the same one. The command line exits by it. `forge_validate` (MCP), forge-wasm and `POST /api/v1/validate` (whose `valid` it is) answer `passed`, and `uncalculated` with the names in file order, as `forge report` gives them. `uncalculated` replaces `unstored`, which was only a count. `tables_valid` is gone: it was `true` on every answer and never checked anything (a table whose columns differ in length was, and is, refused with an error). `scalars_valid` still means that every stored result matches its formula. The examples are committed calculated, except lesson 2's two files, which are as the lesson types them. A test calculates a copy of every example and checks that each then passes, so `forge calculate` can always meet the gate. [The guide's workflow](examples/pipeline/forge.yml) keeps its `forge report --format json` step while it installs 10.0.0-rc.34, whose `validate` still passes such a formula. The step can go once it installs the first release with this change.
- **Forge Studio's export says what stays in the YAML file, as `forge export` does.** The analysis sections (`monte_carlo`, `tornado`, `decision_tree`, `real_options`, `bootstrap`, `bayesian_network`), `better:` and comments are named as not exported in Studio's export panel too, under "forge export says:" (it said "Written as values", which was wrong for these and for scenarios). The in-memory export (`export_bytes_core`) now gives the same warnings as the file and buffer exports.
- **A misspelt name in a formula is answered with the name that is close to it.** `=price_per_dozen * dozen_per_day` in a model that has `dozens_per_day` now fails with `Unknown variable: dozen_per_day. Did you mean 'dozens_per_day'?`; before, only a misspelt `group.name` got a suggestion, and a name written alone got none. A name that is close to none is answered as before. Lesson 2 of the guide shows it.
- **`scripts/coverage.sh` refuses a toolchain older than Rust 1.100**, so that a local run measures what CI's Coverage job measures. The oldest supported Rust (1.97, the container's default) counts fewer regions inside macros and read 100% where CI did not. The script says how to pick one (`RUSTUP_TOOLCHAIN=1.100.0 make coverage`); CONTRIBUTING.md and the testing architecture say the same.
- **The guide's AI page says how to add Forge's MCP server to Cursor, VS Code and Codex** (roadmap A5-GUIDE-AI). [`docs/guide/ai.md`](docs/guide/ai.md) now has a row for each, from the client's current documentation (the file, the key, and `"type": "stdio"` where it is required), Claude Desktop's Linux file, and the pages it was read from with their dates. It also says what agents.md says of nested `AGENTS.md` files: the nearest wins.
- **Forge Studio changes a value, a formula, an added or a deleted element with Forge's `edit`** (ADR-075 step 7, roadmap S-EDIT). Studio's own line-by-line YAML editing (`studio/text.js`) is gone: an input typed on a card, a formula, "Add" and "Delete" send `set_value`, `set_formula`, `add` and `delete` to forge-wasm's `edit`, which writes the same bytes (the cases of the old `studio/tests/text.mjs` are held by the tests of `src/edit/text.rs`), keeps a change only when Forge reads the model back with exactly it, and shows its message when it does not. A name added on a card may now be in any alphabet. `studio/text.js` keeps the editor\'s colours. The README's screenshots are made again from the bagel's uncertain model (`studio/screenshots.mjs`).

### Added
- **Coverage is 100% of lines, functions and regions** (roadmap T1-COVERAGE-GATE). The last 67 regions were covered with tests that assert (the import's list of what it changed, an inline model whose folder cannot be made or whose file cannot be written, `Invalid YAML` in inline text, the formula error helper by its message), and most of them were one fault: generic code is counted once for each type it is used with, so a function taking a closure, an iterator or a type to write (`run_from`, `watch_with`, `width_of`, `run_with_evaluator`, a tournament's `work_out`, `serve_until`, `write_result`, `evaluate_in_context`) had its error paths missed in every copy but the one that tested them. Each now has one copy where it can: the closure is `&mut dyn FnMut`, the shutdown a boxed future, the arguments a `Vec<OsString>`, the watcher a `Box<dyn Any>`, and the part of `write_result` and `evaluate_in_context` that does not need the type is a function of its own. `--output` now serialises the result as JSON and as YAML and writes the one the file's name asks for. No output changed. The floors in `ci.yml` are 100 for lines, functions and regions. CI's Coverage job, which read 99.99% where a local run read 100%, now prints the regions no test ran (`scripts/coverage_misses.py`), and what it found is fixed: the server's log lines had a second branch for the `log` crate in every `info!`, which axum's default `tower-log` feature turned on and which only some toolchains count as code (CI's stable does, the oldest supported Rust does not): Forge's `axum` now leaves that feature out, and the server's tests of the log set their own subscriber, on and off, the terminal's width is read before it is needed so that a test of `COLUMNS` does not leave a closure unrun, and a test of the function list collects the broken ones in one pass.
- **The guide's page on Forge with an AI** (`docs/guide/ai.md`, roadmap A5-GUIDE-AI). A chat that can run commands (the README's prompt and PROMPTS.md), the MCP server in Claude Desktop, Claude Code and Gemini CLI (with `--root`, and why), and nine rules to put in a repository's `AGENTS.md` or `CLAUDE.md` for an agent that works on models: start from the starter, the two forms of a formula, change with `forge_edit`, validate after a change, results written by calculate and never typed, simulate an uncertain model, check a result another way, files only in the server's folder, hand back the whole file. Each rule has a row naming the tools it rests on and a case in `validation/repo`'s `agent_rules`, which starts `forge mcp --root` on a copy of the examples, makes the calls one at a time as an agent does, and asserts the answers.
- **The guide's lessons 4 to 6, on the bagel shop's analyses** (`docs/guide/`, roadmap A4-GUIDE-ANALYSES). [4. What if](docs/guide/04-what-if.md): scenarios and `forge compare`, break-even, goal seek, a table of price against demand, and the tornado, with the price's swing worked out by hand. [5. How likely](docs/guide/05-how-likely.md): lesson 2's model with its demand and staff hours uncertain (`examples/guide/05-bagel-uncertain.yaml`), and how to read `forge simulate`: the chance of a good year, percentiles, the worst years, drivers, the months, and why the mean year is 5,106.49 below the plan, which the page works out by hand. [6. What will they do](docs/guide/06-what-will-they-do.md): the price war, its payoffs from the plan, the dominated price, the equilibrium, a tournament of pricing habits and the city's shops copying the winners. A `yaml` block headed `# examples/….yaml, part of it` is checked as lines of that file.
- **The guide's first three lessons** (`docs/guide/`, roadmap A3-GUIDE-CORE, ADR-078), on one model, the bagel shop. [1. The first ten minutes](docs/guide/01-first-ten-minutes.md): open it in Studio or install Forge with its examples, calculate it, change the price with `forge edit`, follow the profit down with `forge audit`. [2. A first model](docs/guide/02-a-first-model.md): write the shop from an empty file, a group of inputs, a table of twelve months with `PREV`, the year's totals, a second file through `_includes`, and scenarios, with three mistakes and what Forge says to each; the finished model is `examples/guide/02-bagel.yaml`. [3. Keeping a model](docs/guide/03-keeping-a-model.md): `forge calculate` writes the results and keeps a `.bak`, `forge edit` sets, adds and renames, `forge validate` fails when a stored result is out of date, git keeps the history, and `forge upgrade` raises the format. Each lesson ends with a result to work out by hand and a question whose answer is checked. For them the guide's test writes the files a page has the reader write (`# bagel.yaml`), compares the lines a page shows of a file after a command (`# bagel.yaml, after forge calculate`), and accepts a command that fails where the page shows its `Error:` line. Every command of the three lessons prints what the page shows with this build and with the released 10.0.0-rc.34.
- **The guide's pages are checked before there are any** (`validation/repo`'s `guide`, roadmap A2-GUIDE-TESTS, ADR-078). Each `$ forge` command of a page in `docs/guide/` runs in a copy of `examples/` and must print the lines the page shows; a `yaml` block headed by `# examples/….yaml` must be that file; every link and anchor must resolve; and every number in a `<details>` answer must be one a command printed. `docs/cli/README.md` is also checked against what `forge --help` prints: it was equal, and nothing kept it so.
- **Forge adds a game from a template: `insert`, the `templates` tool and "add a game" in Studio** (ADR-075 step 6, ADR-076 step 6, roadmap S-TEMPLATES). Four templates, each a game written as the examples write one, with its numbers to change and a comment on its parts: `game_of_two` (a game of two players, played once), `game_of_many` (many players alike, the count form), `tournament` (the prisoner's dilemma and a tournament of three habits that plays it) and `dynamics` (a population whose strategies spread). `forge edit model.yaml --insert tournament=war`, the `insert` change of `forge_edit` and forge-wasm's `edit` add one after the last game in the indentation the games use, or as a `games:` at the end of a model that has none; a model of an earlier format than 5.5.0 is raised to it (the earlier formats are kept by the later). Without a name the game gets the template's default or the first of `_2`, `_3`, ... that the model does not use; a name the model uses is refused with Forge's message. Forge keeps the change only when it reads the model back valid with the template's games added and nothing else changed. Every template is inserted into every model of the examples. The templates are served by `forge templates` (a name shows its block, `--json` lists them as data), the MCP tool `forge_templates` (the 23rd) and forge-wasm's `templates`. Forge Studio's Model view has "add a game": the templates by Forge's line, a name, Add game; `studio/tests/templates.mjs` checks each against the games `game` answers for the files `edit` wrote. Making inputs uncertain is not a template: it is "Make uncertain" on each input.
- **Forge Studio: change a game on its card** (ADR-076 step 5, roadmap S-GAMES-EDIT). Every game card has "change this game": rename the game, a player or a strategy (a strategy only one player has is named with its player), add a strategy for every player, delete one, add a player (a tournament's with the habit it plays, from the nine the schema allows) or delete one. Each is a change of forge-wasm's `edit`, so the file keeps its layout and comments and every name that reads the one renamed follows; a change Forge refuses, such as a strategy of the game a tournament plays, is shown in the card as Forge words it, with the file as it was. `studio/tests/gameedit.mjs` makes each change on the inspection game and the price war and checks the cards against what `game` answers for the files `edit` wrote.
- **Every function Forge lists has a case that checks it against another engine** (`validation/repo`'s `function_cases`, ADR-045 as it was built). The test reads `forge functions --json` and fails for a function that no Gnumeric case and no formula of the R suite calls, unless it is listed with its reason; the one listed is `MC.Discrete`, which no engine draws here, and an entry whose case is added later fails too, so the list only shrinks. It found `TEXTJOIN`, which had only unit tests: three cases (`test_textjoin_*` in `validation/gnumeric/tests/functions/text.yaml`, the length of the joined text, 5, 4 and 6 by hand) now pass in Forge, in Gnumeric 1.12.56 and after an export and import. 196 of the 203 functions had a case; the six `MC.*` distributions besides `MC.Discrete` are drawn by `forge simulate` and compared with R. The Gnumeric suite has 2,165 cases.
- **The number of MCP tools written in the README, `docs/MCP.md` and `docs/WORKFLOWS.md` is checked against `forge mcp`'s own tool list** (`validation/repo`'s `doc_counts`). `docs/MCP.md` said 21 tools; there are 22.
- **The ADR index gives each ADR the status the ADR states** (`validation/repo`'s `architecture_docs`). Every ADR states its status (`**Status:**`, `**Status**:` or a `## Status` heading), and the index's status must start with the same one (Proposed, Accepted, Implemented, Restored, Partly superseded, Superseded or Not implemented); the index may say something is not yet built only when the ADR does. On main, ten disagreed: the index said ADR-076's step 4 was not yet built (the ADR: built on 2026-11-22), ADR-014 and ADR-015 were partly superseded while they said Accepted (both now say Partly superseded, as their notes describe), and ADR-018 to ADR-024 were Accepted where they say Implemented or Restored.
- **`forge edit` adds and deletes a game's strategy and player** (ADR-075 step 5, roadmap S-GAMES-EDIT). A strategy added to `deal_game.yaml` meant a new item in `strategies:`, a new row of `payoffs:` with a cell for every strategy, and a new cell in every other row, each written by hand in the file's layout. `forge edit deal_game.yaml --add-strategy sealed_bids.strategies.bid_50` writes all of it, its cells 0, as the cells beside it are written (a line of its own under a block, `bid_50: [0, 0]` inside braces, `bid_50: 0` in the count form and in `dynamics.start`); `inspection.strategies.human.ignore` adds one player's. `--add-player inspection.players.board` adds a player last, with the last player's strategies: each cell becomes its level, the cell as it was for each of its strategies with a payoff of 0 for it, so the game is unchanged whatever it plays; a tournament's player takes its habit, `--add-player rivalry.players.copycat=tit_for_tat`. `--delete-strategy` takes a strategy out with its cells, and `--delete-player` a player, leaving the payoffs of its first strategy, so an added strategy or player deleted again gives the file back byte for byte. Forge keeps a change only when it reads the model back valid with the game as asked and nothing else changed. What the model does not allow is refused with Forge's message: a strategy of a game a tournament plays, a third player of a symmetric game of two written out (Forge shows the count form), the players `noisy-tournament.yaml` writes once for two tournaments, a strategy or player that takes away an equilibrium a formula reads. Every game of the examples gets a strategy and a player added and deleted again; Forge keeps 16 of the 31 changes and refuses the other 15 for those reasons, and the text of all but the shared roster comes back byte for byte. `forge_edit` and forge-wasm's `edit` take `add_strategy`, `delete_strategy`, `add_player` (with `plays` for a tournament's) and `delete_player`.
- **Every example in `forge <command> --help` is run or checked** (`validation/repo`'s `help_examples`). Each example names a command and flags Forge has, and the models that the help of `bayesian`, `bootstrap`, `decision-tree` and `real-options` shows run with every example under them. The bayesian example had been refused as shown; this check found the next: `forge real-options --help`'s `--option defer` named an option that the model it shows has not (options are found by name), so it now reads `--option "Sell assets"`.
- **Every Mermaid diagram of the docs is rendered on each pull request** (roadmap T1-MERMAID-CHECK). GitHub shows a diagram that does not parse as an error box and says nothing else. `validation/mermaid/check.mjs` renders every ` ```mermaid ` block of every Markdown file in Chromium with mermaid 12.3.0 and fails naming the file, the line and the block; the `Diagrams` workflow runs it whenever a Markdown file changes, docs-only pull requests included, and keeps a PNG of each diagram as the run's artifact. The 47 diagrams on main render.

### Changed
- **No lint allow is left in any crate (T1-NO-SKIPPING).** The last two are gone. `core/array_calculator/whole_column.rs` answered ADR-058's question (is this argument of this function a whole column in a row formula?) with a `match` grouped as the ADR's table is, under `match_same_arms`, as two groups gave the same rule; it is now that table as data, each group of functions with a named rule (`Alone`, `Every`, `At(&[0, 2])`, the sum range and criteria ranges, the criteria ranges). For each of the 203 functions and an unknown name, with 0 to 9 arguments and every position, it answers as the `match` did (compared before the `match` was deleted); a new test lists the positions read whole for every function with 1 to 7 arguments, and another that each name in the table is a registered function, once. In `monte_carlo/engine.rs`, the Gaussian copula's loop over the draws indexed each column by row under `needless_range_loop` (which only clippy 1.97 raised); it now moves one cursor down each correlated column. A seeded run of four inputs, three of them correlated, gives the same draws to the bit as before: a new test holds their bits. The budget of lint allows in `validation/repo` falls from 2 to 0. No output changes.
- **The MCP server's two lint allows are gone (T1-NO-SKIPPING).** The four tools that describe Forge (`forge_schema`, `forge_functions`, `forge_templates`, `forge_examples`) never used the server, and rmcp 3.10 serves a tool with no `self`, so they are plain functions; the comment that said rmcp required `&self` was out of date. `#[tool_handler]` wrote `list_tools` as an `async fn` that awaits nothing, which clippy 1.100 refuses (`unused_async_trait_impl`, unknown to 1.97, so the allow also needed `unknown_lints`); the server now writes it itself as a future that is ready at once, with what rmcp's would answer. A new test lists the tools in an initialized session and in a protocol 2026-07-28 request, where the answer adds `ttlMs` 0, `cacheScope` public and `resultType` complete; the four answers checked are byte for byte those rmcp's generated `list_tools` gave. The budget of lint allows in `validation/repo` falls from 4 to 2. No output changes.
- **Five more lint allows are gone, all in tests (T1-NO-SKIPPING).** `probability_seek_core`'s `too_many_arguments` had nothing to silence (6 arguments; the lint starts at 8). The Bayesian and sampler tests name what they hold (`evidence_of_a_and_b`, `first_draws`, `second_draws`), and the two bagel simulation tests, which typed the model again as a sum of products under `needless_range_loop` and `suboptimal_flops`, share one `month_profit` that names each line as the model does (`flour`, `sesame`, `other_ingredients`, `labour`, `fixed`, `card_fees`) and sums the months with an iterator; they check the same numbers to the same 1e-6. The budget of lint allows in `validation/repo` falls from 9 to 4. No output changes.
- **Tests of the editor's text, check and rename code (T1-COVERAGE-GATE).** `edit/mod.rs`, `edit/text.rs`, `edit/check.rs` and `edit/rename/` are covered, with exact messages for: a value an alias shares (Forge would read two changes, so it is refused), text that is not YAML or has no such group (`set_formula`, `add`, `delete`, `sites`, the rename of a file), and the paths `copy` and `remove` leave alone. Two branches that could not happen are gone: an entry without a value (the parser gives every entry one, empty where none is written) and a model whose JSON has no `games` or `network`; a player, strategy or entrant named in a game of another kind, or in none, is asserted to rename nothing. The sweeps over every example now fail with the whole list of what failed. No output changes.
- **Tests of `forge edit` and of making an input uncertain or certain (T1-COVERAGE-GATE).** Every refusal of `make_uncertain` and `make_certain` is asserted by its exact text: a distribution made uncertain again, an input with an empty `value:`, a group written on one line, a distribution the plan cannot give a figure for, an anchor that would make its alias uncertain too, YAML that cannot be read, a group that is not there, and a last input with no line break after it. `forge edit` reads the model's text and parses it in one step (`parser::parse_model_and_text`, which `parse_model` now calls), so a file that changes between two reads can no longer fail the second; a path with no folder is looked up in one place. No output changes.
- **The unit checker's two `#[allow(clippy::unused_self)]` are gone.** `can_add` and `extract_references` never used `self`, so they are plain associated functions; their tests call them directly. The budget of lint allows in `validation/repo` falls from 27 to 25. `core/unit_validator.rs` was already at 100% lines, functions and regions on main. No output changes.
- **The roadmap's adoption track names what agents and their tools look for** (A11 to A18): AGENTS.md, a Forge Agent Skill, the MCP Registry's `server.json`, `llms.txt` (kept only if a trial shows it helps), what Context7, DeepWiki and GitMCP say about Forge, an SBOM with each release, OpenSSF Scorecard, and `CITATION.cff`, `security.txt`, the crate's keywords and GitHub topics.
- **ADR-078 proposed: a way in for each reader** (roadmap A1-DOCS-MAP). Five readers (a new user, an AI agent or its user, a pipeline builder, a developer who embeds Forge, a contributor or maintainer), the page each starts on, a guide of lessons in `docs/guide/` built on the bagel shop, and a test in `validation/repo` for every page from its first commit. FEATURES.md stays the reference and Studio's help links do not move.
- **Documentation errors fixed (roadmap A0-DOC-ERRORS).** `docs/MCP.md` links the Rust MCP SDK at its real repository, gives Claude Desktop's configuration file for macOS and Windows, and counts 22 tools. The comment in `examples/starter.yaml` (and `docs/EXAMPLES.md`) no longer says a table column cannot reduce a column: `=revenue / SUM(revenue)` works (ADR-058). The README's lint command is the one CI runs, its documentation table lists the glossary, the command-line reference and CONTRIBUTING, and it says to write `forge-examples/` where `install.sh --examples` put the examples. The roadmap has a new `adoption` track.
- **Workflows and dependencies are pinned (T1-SUPPLY-CHAIN).** Every workflow starts with `permissions: contents: read`; the jobs that write (Update Generated Docs, Auto Release, the release, Studio-on-Pages and Homebrew jobs of `release.yml`, `pages.yml`'s deploy) keep their own wider block. Every `uses:` is pinned by full commit SHA with its tag in a comment (a branch or a moving tag like `@stable`, `@master`, `@cargo-llvm-cov` could change what CI runs); `dtolnay/rust-toolchain` keeps `toolchain: stable` and `taiki-e/install-action` gets `tool: cargo-llvm-cov` as inputs, since the branch and tag used to choose them. `studio/package-lock.json` is committed (it was in `.gitignore`) and CI and Pages run `npm ci` in `studio/`. `.cargo/audit.toml` no longer ignores RUSTSEC-2024-0436: Cargo.lock holds `pastey`, not `paste`.
- **Tests of the tool, server, parser and writer errors (T1-COVERAGE-GATE).** Every error message of the MCP tools (audit, export, import, sensitivity, variance, goal seek, break-even, tornado, decision tree, real options, bootstrap, seek), the REST API's paths outside `--root`, the writer's refusals, includes and the names two documents of a file share is now asserted by its exact text. Three things that could not fail no longer pretend to: `functions_core` returns the catalog, not a `Result`; a date is never in a scenario's `ranges`; and `forge serve` and `forge mcp` expect their runtime to start, where they said "Failed to create runtime". `forge serve` rejects a CORS origin that is not a header value once, when the configuration is checked. No command's output changes.
- **`forge calculate` and `forge validate` print from their cores' results** (roadmap T1-CLI-FROM-CORES). They repeated the steps of `calculate_core` and `validate_core`, so a fix made in a core reached MCP, REST and Forge Studio but not the command line. `forge calculate` now calls `calculate_core` (or `calculate_plan_core` with `--plan`) and prints its result; the result holds the tables and scalars in the model's order (JSON keeps them in name order), how many stored values the run wrote (`values_updated` in JSON, left out when 0) and the file as read for `--verbose`. `forge validate` calls the steps of `validate_core` one by one (`ModelToValidate`: read, check the lengths, check), so it still says what it found before a step fails. What they print is unchanged, byte for byte, for every example in every mode; one difference: when `calculate` fails, the lines it printed before calculating (`--verbose`'s counts, the plan figures, unit warnings) are no longer printed before the error.
- **`forge tornado`, `forge scenarios`, `forge goal-seek`, `forge break-even`, `forge sensitivity`, `forge variance`, `forge export` and `forge import` print from their cores' results** (roadmap T1-CLI-FROM-CORES, now done: every command does). The results gain what the commands printed and lacked: a tornado's `section` as the file writes it (the names before Forge resolves them); the `formats` of a scenario analysis's scalars; an export's `not_checked` (why the workbook was not checked; it is still the first of `warnings`); an import's `tables` (each with its columns and rows), `formulas_kept` and, with `--split-files`, `files_written`. A tornado input's `base` is left out of JSON when it is not set. What they print is unchanged, byte for byte, on every example and in every mode, the reports `forge variance -o` writes and the files `forge import` writes included.
- **`forge bootstrap`, `forge bayesian`, `forge real-options` and `forge decision-tree` print from their cores' results** (roadmap T1-CLI-FROM-CORES). Each called its core's steps again, so a fix in the core could miss the command line. Their results gain what the commands printed from the configuration, so MCP, REST, Forge Studio and `--output` files have it too: a bootstrap's `statistic`, `sample_size`, `confidence_levels` and `seed`; every node of a Bayesian network with its `states` and `parents` (`nodes`); a real options analysis's `method` and `option_order` (the file's order); a decision tree's `root_name` and `node_count`. What they print is unchanged, byte for byte, on every example; when one fails, the configuration it printed before failing is no longer printed before the error.

- **REST's export and import call `export_core` and `import_core`** (roadmap T3-API's note). They ran `forge export`'s and `forge import`'s printing functions on a console and threw away what they printed. Their answers are unchanged. `ApiResponse::err`, which no handler used (a failed operation answers `success: true` with its flag false), is removed, with the `error` field it alone set.

### Fixed
- **What seven fresh agents found running the prompts of docs/PROMPTS.md again** (roadmap T1-AGENT-FRICTION, 2026-11-24, on 10.0.0-rc.34). No command failed, every result they checked agreed with Forge, and none of the friction of 2026-11-15 came back. What they found is fixed. `forge break-even` and `forge goal-seek` printed the input they found to two decimals, `price_per_dozen = 15.97 → year.profit = -0.000063`, though at 15.97 the bagel shop's profit is 79.88: an agent had to work out the input that gives zero by hand. They now print every digit beside the two decimals, `15.97 (15.966607933396)`, which put in the model gives the result printed (JSON and `--output` already had it). `forge scenarios` (and the MCP tool `forge_scenarios`) sorted the scenarios by name; they now come in the file's order, as everywhere else. `forge game` printed a mixed equilibrium's shares by a report's rule, `audit 0.20, trust 0.80` beside `comply 0.6667, cheat 0.3333`; every share now has four decimals. The household example's comment says to run it in the examples folder, and the price war's comment, the bagel README and lesson 6 say that the discounter is collectively stable too, as `forge game` says. The 2026-11-24 runs are under each prompt.
- **A number typed with more than 15 significant digits is read as Excel reads it, and `forge import` keeps every digit of a value** (roadmap T1-EXCEL-LITERAL-DIGITS). **A result can change.** Excel reads a number written in a formula, and `VALUE` of text, to its first 15 significant digits and drops the rest: `=1234567890123456 - 1234567890123450` is 0 in Excel for iPhone (2026-11-24), where Forge gave 6 (rounding would give 10), and `=1E15 + 1 - 1000000000000000.5` is 1, where Forge gave 0. Forge now does the same for a number in a formula, `VALUE`, text read as a number and a criterion's number (`core::precision::read_typed`); a value in the model keeps every digit, as a value stored in a workbook does in Excel. `forge import` rounded each value it read to 15 digits, so a workbook in which Excel gives 6 for `=A1 - 1234567890123450` (A1 holding `1234567890123456`) gave 10 after the import; it now writes every digit (`1234567890123456.0`, and `418.3299999999999` where the workbook holds that), and only a formula's last result to 15. Nine cases with Excel's answers are in `edge_typed_digits.yaml`: 3 judged by Gnumeric, 6 checked against Forge only, since Gnumeric 1.12 and LibreOffice 24.2 keep every digit. A wrong answer fixed, so the two weeks in docs/STABILITY.md start again from the release that carries it.
- **`forge export` writes `COLUMN` as an Excel formula**, where it refused it and wrote the value. Forge now numbers a table's columns as the export lays them out, so Excel's number is Forge's: `COLUMN()` in a row formula is written as it is, and `COLUMN(z)` or `COLUMN(t.z)` as `COLUMN` of the column's header cell (`COLUMN('t'!$C$1)`). `COLUMN()` in a scalar formula, and `COLUMN` of a scalar, an expression or an included file's table, have no number in Forge and are still written as values. `forge import` reads it back (below).
- **A simulation of huge values prints numbers, not `inf`** (roadmap T1-HUGE-STATS, ADR-079). `forge simulate` on `MC.Triangular(-1E+307, 0, 1E+307)` printed `Std Dev: inf`, and an output ten times it a mean of `inf` too: the standard deviation squared each deviation, past the largest number above about 1e154, and the mean summed values near 1e308. So did the expected shortfall, each input's mean (`null` in the JSON) and the histogram's width. When the plain arithmetic overflows although every value is a number, Forge now works the figure out again on the values divided by a power of two, which is exact, and scales it back: the standard deviation of `=x * 2` is 2e307 / √6, as the triangle's, within 2%. A model that summarizes today keeps every digit. The library's `Statistics::variance` is an `Option`, `None` when the variance is past the largest number (that of values near 1e307 is near 1e613). The spreadsheet functions are unchanged: `=STDEV(-1E+307, 1E+307)` is `#NUM!`, as in Excel.
- **`COLUMN` is a table column's number**, as `forge export` lays the table out: the table's columns in model order, the first (in column A) being 1. Forge gave 1 whatever the column: in a table of `x`, `y: =COLUMN() * 10` and `z: =COLUMN(x) + COLUMN(t.y) * x`, `y` was 10 where it is 20, and `z` with `x` = 1, 2, 3 was 2, 3, 4 where it is 3, 5, 7. `COLUMN()` is the row formula's own column, `COLUMN(t.y)` or a bare `COLUMN(x)` the column named. A scalar formula has no column of its own, so its `COLUMN()` is now `#VALUE!` (it was 1), and so is `COLUMN` of anything that is not a table column. `forge export` still refuses `COLUMN`.
- **`forge export` refuses an array constant with a separator and no item**, as Forge's own parser does. `={1; }` was written as `={1;}`, which Excel does not accept (a syntax error); the same for `{1,}`, `{,1}` and `{}`.
- **A model file that cannot be read says which file**, and a variance report that cannot be written is an I/O error, not an "Excel export error". `forge calculate missing.yaml` said `IO error: No such file or directory (os error 2)` and left the person to find the file in a command with several; it now says `IO error: missing.yaml: No such file or directory (os error 2)`, for the model and for a file it includes. A YAML variance report written where there is no folder said `Excel export error: Failed to write file: ...` though no Excel file is made; it is now `IO error: <the report's path>: ...`.
- **`ROW(reference)` is the row the reference is read at**, numbered as `ROW()` numbers a table's rows (the first is 1). Forge gave 1 whatever the reference: `=ROW(x) * x` in a table whose `x` is 3, -2, 5 was 3, -2, 5, where it is 3, -4, 15. Read whole, in a scalar formula or inside `SUM`, a column's rows are 1 to its length, as Excel's `ROW(A2:A4)` is `{2; 3; 4}`: `SUM(ROW(t.x))` is 6. A reference that is not a table column (a scalar, a number, a text) has no row, and is `#VALUE!`, as Excel's `ROW` refuses what is not a reference. `forge export` still refuses `ROW` of a reference.
- **An array `IF` is an error only where an element chooses the branch in error**, as in Excel and LibreOffice, which give each element its own result. Forge evaluated each branch over the whole array, and an error anywhere in it was the IF's error: `SUM(IF(t.a > 0, 10 / t.a, 0))` with `t.a` = 0, 1, 2 failed with division by zero, where it is 15, and `SUM(IF(t.a > 5, 1 / 0, 1))` failed though no element chooses `1 / 0` (it is 3). A branch that is an error as a whole is now evaluated again for each element that chooses it, at that element's row; an element that chooses an error is still the error, as Forge has no error inside an array.
- **SUMIFS, COUNTIFS, AVERAGEIFS, MAXIFS and MINIFS refuse ranges of different sizes** with `#VALUE!`, naming the criteria range and its size, as Excel (whose help asks for the same size and shape), LibreOffice (`IterateParametersIfs`, Err:502) and Gnumeric (`gnm_criteria_ifs_func`) do. Forge counted the rows past a shorter criteria range as matching: `SUMIFS(t.v, t.k, ">0", s.j, ">0")` with `t.v` = 10, 20, 30 and `s.j` = 1 gave 60, where only the first row meets both. The five functions now share one matcher. SUMIF and AVERAGEIF with a shorter sum range are unchanged: Excel and LibreOffice read the empty cells past it, which add nothing and are not averaged, so they give Forge's answer.
- **`DDB` reads a period after 0 and before 1 as the first period**, as Gnumeric does (`gnumeric_ddb`); LibreOffice's `ScDDB` gives an error. Forge took the fraction as it was, and gave 63,053.12 for `=DDB(944326.664492, 910840.7, 21, 0.8, 3)`, a case of the scheduled Validation run, where Gnumeric gives 33,485.96: the first period's 944,326.66 × 3 / 21, at most down to the salvage. With a life under 1, that first period takes all down to the salvage, as in Gnumeric. A period of 0 or less, or after the life, is still `#NUM!`.
- **PMT, PV, IPMT and PPMT answer over any number of periods, and DDB at any rate** (roadmap T1-NO-SKIPPING, the follow-up to the closed forms of CUMIPMT, CUMPRINC and VDB). A growth (1 + rate)^nper past the largest double made the payment infinity over infinity, so `=PMT(0.05, 20000, 1000)` was #NUM! (1.05^20,000 is about 1E+423), and so were `PV`, `IPMT` and `PPMT` over that many periods. Where the growth is above 1, PMT and PV now divide above and below by it, so the payment over 20,000 periods or 1E+20 is -50, the interest, and `=PV(0.05, 1E+20, -100)` is 2,000, a perpetuity's worth (mpmath, 60 digits: -50.0000000000000028 and 1999.99999999999989). On 20,000 random loans the new form is no less exact than the old (its worst error is the same) and closer in more of them than not; below 1 nothing changes. DDB took a period's loss as the worth before it less the worth after, two numbers that agree in most of their digits when the rate is small: at a rate below about 1E-16 a period `1 - rate` rounded to 1 and `=DDB(1000, 100, 1E+17, 1)` was 0, not 2E-14, and `=DDB(1000, 0, 2E+10, 1)` was 9.999996564E-08, not 1E-07. A period now loses the worth before it times the rate. The Gnumeric suite gives the same results before and after (1,989 passed; the 175 that fail here need LibreOffice 24.8, as CI has). One printed number moves, in its last digits: the mortgage example's `paid_off.last_payment`, what is left after 246 months of its schedule, is 42.2487749021918 (it was 42.2487749021881; exact, 42.2487748993687, both off by the schedule's rounding), so `docs/posts/mortgage.md` says so.
- **CUMIPMT, CUMPRINC and VDB no longer hang, and are exact late in a long loan and at tiny rates** (roadmap T1-NO-SKIPPING). They added a run of periods one at a time in a floating-point counter, which stops moving past 2^53: `=CUMIPMT(0.01, 1E+20, 1000, 1E+17, 1E+17, 0)` or `=VDB(1000, 0, 1E+17, 0, 1E+17)` ran until stopped, and a model holding one hung `forge calculate`, the MCP server and the REST server. Each sum is now a closed form, so any run costs what one period does: a loan's balance and an asset's worth are e^(j ln(1 + rate)), and what they lose between two periods is taken with `expm1`, so no sum is a difference of large numbers. That fixes two wrong answers on the way. The interest of the last payment of a loan over 1,000 periods at 5% (`=CUMIPMT(0.05, 1000, 100000, 1000, 1000, 0)`) is -238.095238095238 (exact, 60 digits); it was 744,908,390.4, and Gnumeric 1.12.56 gives 0 and LibreOffice 24.2 858,993,459.2. A rate below about 1E-16 a period declined by nothing, as `1 - rate` rounded to 1: `=VDB(1000, 100, 1E+17, 0, 5E+16, 2, TRUE)` is 632.120558828558, 1,000 times 1 - e^-1. The closed form of VDB agrees with the period-by-period walk it replaces (LibreOffice's ScVDB) to 1E-10 on 20,000 random assets, and is closer to it run with 60 digits (1.4E-12 against 6.8E-12 at worst); CUMIPMT and CUMPRINC agree with exact values to 5E-16 for interest and 6E-14 for principal (the rounding of ln(1 + rate) times the periods). The principal of a first payment at the start (`CUMPRINC(..., 1, 1, 1)`) can differ from `PMT`'s in the last bit. The Gnumeric suite's 32 cases of these functions pass.
- **ADR-041, ADR-043 and ADR-045 are Superseded, not "Not implemented".** They proposed scripts of the old `forge-e2e` repository that were never built here, and the validation that exists does what each wanted: ADR-057 and ADR-062 (expected values that every engine must agree with, and cases drawn at random with none), ADR-057 (every case must pass, so there is no baseline of failures to compare with) and the test above (a function without a case). Each says why its design would not do, and the index says the same. Page 10 of the architecture no longer says that no test compares the MCP tool count with `docs/MCP.md`: `doc_counts` does.
- **Architecture pages 00, 03, 05, 08 and 10 say what the code does** (as #377 did for 01, 02, 04, 06 and 09). 03: a row formula's column is Text, Boolean or Number (a date result is its text; there is no Date column from a formula); the calculation can also hold a Bayesian network cell; the calculation order does not read `whole_column.rs` (the evaluator, the parser, `PREV` groups and the Excel translation do); the Excel export does not read the function registry; only `forge simulate` and `--seek` share a `CalcPlan` (goal seek, sensitivity and tornado start afresh each step); `format:` is checked only when no cell failed. 05: the MCP tool's inline workbook comes from `export_buffer_core` (base64), `export_bytes_core` is forge-wasm's, and games are listed as not exported. 08: `ServeArgs` is in `src/cli/args/options.rs`, each answer's fields, and the statuses outside the envelope (403, 401, 415, 400, 422, 404, 405), checked on a running server. 10: the function count is also in `src/main.rs` and `docs/FUNCTIONS.md`, whose category headings `doc_counts` checks in the pull request; the `*_core` exports, `help_examples`, `make docs-cli`, `make test-repo`, and `carried.rs` for a new analysis section. 00: `validation/mermaid` and every workflow. docs/MCP.md said 21 tools; there are 22.
- **A game whose players do not have the same number of strategies no longer stops Forge.** A game that is not symmetric, whose first player has two strategies and another has one, panicked when its results were worked out (`forge game`, `forge calculate`, the MCP tools and Forge Studio): the population of a symmetric game, which reads the first player's payoffs for everyone, was worked out before the game was found not to be symmetric. It is now worked out only for a symmetric game. Found by deleting a strategy with `forge edit`.
- **The command line's help says what the commands do today** (and docs/cli/README.md, made from it). `forge bayesian`'s example ran with nodes that do not exist (`default_prob`, `economy`) and a model without `_forge_version`, which is refused since rc.34; it now runs as shown and mentions formulas, queries and `--scenario`. `forge upgrade` said the latest format was 5.1.0 (it is 5.6.0; 5.1.0 is the default of `--to`); `forge import` said it writes 5.1.0 (5.3.0 or 5.4.0 when there are empty cells, dates or formats); `forge serve` promised every operation (it has five). `forge examples --help` lists expected-loss and the ten games, `forge bootstrap --help` the interval methods and every statistic, `forge simulate --help` correlations and expected shortfall. README.md lists `forge edit` and `forge validate`'s `expect:`, and says `forge calculate --plan` calculates an uncertain model at plan.
- **`forge calculate --verbose` lists the scenarios in name order.** "Found N scenarios" printed them in the order of a `HashMap`, which changed from run to run; `ParsedModel::scenario_names` now sorts them, so the list is the same every time.
- **VALIDATION.md has its section 5 and its known limits again** (roadmap T1-LEFTOVERS-2026-11-22). The commit that added the dynamics of a symmetric game (2026-11-21) cut the end of the file: section 5, the six rounds of checks in real Excel that section 2 refers to, and the Known limits. Both are restored, section 5 before section 6, and the summary and docs/STABILITY.md count six rounds, the sixth (`XNPV` and `XIRR` with a date before the first, 2026-11-19) included.

### Removed
- **`FormulaTranslator`, from the library.** `forge export` translates formulas with `workbook_refs`, token by token, resolving names as the calculator does; the old regex translator matched ASCII names only (Forge's names are Unicode: `hypothèses.coût_unitaire`, `假设.单价`) and was exported but called by nothing in Forge, its WebAssembly module or its validation crates. What the export did use of it, the names Excel knows as functions, is `src/excel/excel_functions.rs`, with its tests: the list is sorted, and every listed Excel function is in it. No output changes.
- **The `cfg(coverage)` check-cfg in Cargo.toml and forge-wasm/Cargo.toml** (roadmap T1-LEFTOVERS-2026-11-22). No code has been compiled only for or only without the coverage run since ADR-006 was retired, so nothing used it.

## [10.0.0-rc.34] - 2026-11-22

### Added
- **`forge edit --rename` renames a game, a player and a strategy, and every result name that reads them** (ADR-075 step 5, roadmap S-GAMES-EDIT). Renaming the bagel's strategy `hold` meant changing it in `strategies:`, at both levels of `payoffs:`, in `dynamics.start`, and in every formula that reads a result such as `price_war.dominated.lune.hold`, and a missed one was found only when the model failed. `forge edit price_war.yaml --rename price_war.strategies.hold=keep` does all of it; `--rename price_war=war` renames the game (its key, a tournament's `round:`, its results), `--rename price_war.players.lune=shop` a player, `--rename rivalry.players.steady=calm` a tournament's player (`rivalry.score.steady`, `rivalry.match.steady.matcher`), and `--rename inspection.strategies.human.audit=check` one player's strategy in a game that is not symmetric, at that player's level of the payoffs only. Result names are respelled part by part by what each part is, never by searching the text, and comments stay as they were. Forge keeps the change only when it reads the model back as it was but for the name. Every game, player, strategy and tournament player of the examples is renamed and back byte for byte; the players `noisy-tournament.yaml` writes once for two tournaments (`players: *roster`) are refused, since one key would rename a player of both. `forge_edit` and forge-wasm's `edit` take the same paths.
- **Forge Studio: "Make uncertain" on a number input, and "fixed" on a distribution** (ADR-076 step 4, roadmap S-UNCERTAIN). A distribution card had Forge's kinds and a field for each parameter, but no way back to a plain input, and a plain input had no way to become a range except typing the formula in the YAML view. "Make uncertain" on an input's card turns it into a triangle from 80% to 120% of its value, the value its mode and its plan, and adds a simulation to a model that has none; the new card is a distribution card to edit. "fixed", the first chip on a distribution card, makes it an input again with its value kept. Both are written by Forge itself (forge-wasm's `edit`, the `make_uncertain` and `make_certain` of `forge edit`), so the file keeps its layout and comments, and a change Forge cannot make (an input of 0, which has no 80% to 120%; an input of a file that another included file includes too) is shown as Forge words it, with the file as it was. `studio/tests/uncertain.mjs` makes the bagel's demand fixed and its price uncertain and fixed again, checks the file's text, and checks the simulation's numbers after each against `forge simulate`.
- **`forge edit --uncertain` and `--certain`: an input made a distribution, and back** (ADR-075 step 4, roadmap S-EDIT). Making an input uncertain meant writing `value:` and `formula: "=MC.…"` by hand under its name, and a `monte_carlo:` section if the model had none. `forge edit model.yaml --uncertain year.price` does it in the style the file uses (`price: 16   # dollars` becomes a block with the comment kept on the value; a block gets a `formula:` line; a flow mapping gets `formula:` inside): a triangle from 80% to 120% of the value, the value its mode and its plan, or `--uncertain 'year.price==MC.PERT(12, 16, 22)'` for another; a value of 0 needs one. A model with no `monte_carlo:` gets one at the end of the main file (5,000 runs, seed 7, Latin hypercube, the model's results as outputs); an included file's input is changed in that file. `--certain year.price` takes the formula out and keeps the value (`--certain year.price=90` sets another; with none, the distribution's plan figure), and writes a name left with `value:` alone short again, so every input of every example (479, in the main files and the files they include) goes through both and comes back byte for byte. Forge keeps the change only when it reads the model back valid at plan with that formula and nothing else changed. An input of a file that another included file includes too (the bagel's `costs.yaml` under `price_war.yaml`) is refused with Forge's message, because the engine does not plan through nested includes yet; the same models do not simulate either. `forge_edit` and forge-wasm's `edit` take `{"op": "make_uncertain", "path": …, "formula": …}` and `{"op": "make_certain", "path": …, "value": …}`.
- **`forge edit --rename`: a name renamed, and every name that reads it** (ADR-075 step 3, roadmap S-EDIT). Renaming `year.price` meant finding by hand each formula that reads it, in each file, short (`price`) or in full, and each scenario, expectation, simulation output and tornado input that names it; one missed broke the model, or, worse, a short name started reading another scalar. `forge edit model.yaml --rename year.price=unit_price` renames a scalar, `--rename year=annual` a group, and a table or a column the same way; `@costs.rent=lease` renames it in the included file and where the model reads it. What each name reads is found by the calculator's own reader, where it is written: a column's bare name reads its table first, a scalar's short name its group first. Each is written again as it was, full or short, and in full when the short name would read something else once renamed. Forge then reads the model back, and keeps the change only when every name reads what it read, renamed, and nothing else changed; a formula folded over several lines, a key a YAML alias gives two names, and a name of `LET`'s that would read the renamed scalar are refused, with the reason. `forge_edit` and forge-wasm's `edit` take `{"op": "rename", "path": "year.price", "new_name": "unit_price"}`. Every scalar, group, table and column of the 62 example models, and each scalar of a file one includes, is renamed and back to its files byte for byte. A game, a player and a strategy are renamed too (the entry above).
- **`forge edit`: Forge writes a model's text, comments kept** (ADR-075, roadmap S-EDIT). Changing a model meant editing its YAML by hand, or Forge Studio's line search in the page, which the command line and an agent did not have. `forge edit model.yaml --set year.price=17` sets an input, `--formula 'year.margin==…'` a formula, `--add year.tax=0.15` (or `PATH==FORMULA`) adds an input, a formula or a table's column at the end of its group in the indentation of the keys there (`--after NAME` at the top level), and `--delete` takes one out with its lines; `@costs.rent` changes the file included as `costs`. Every byte outside the change stays as it was. A change is made only when Forge reads the model back valid with that change and nothing else; when one cannot be made, no file is written and the message names it and says why. Each file written is kept as it was in a `.bak`, and `--dry-run` shows the new text. The MCP tool `forge_edit` (the server has 22 tools) and forge-wasm's `edit` take the same changes as JSON. Names are found in any alphabet (`hypothèses.coût_unitaire`, `假设.单价`). It is held to Forge Studio's own bytes (each case of `studio/tests/text.mjs`) and to the 62 example models: each of their 376 inputs and 723 formulas changes alone, and an input, a formula and a column added to each of their groups and tables is deleted again to the file as it was.
- **Forge reads YAML through `yaml-edit` 0.3.6** (Apache-2.0), a lossless syntax tree, to write a model's text (ADR-075, decision 5). It makes forge_wasm_bg.wasm **154,761 bytes larger gzipped** (2,011,484 to 2,166,245; ADR-070's ceiling is 3,000,000). Its `rowan` brings `hashbrown` 0.14 beside 0.17, a second version the maintainer allowed in `clippy.toml` (no release of `rowan` takes a newer one).
- **An uncertain model on Forge Studio's cards** (ADR-076). `examples/bagel/bagel_simulate.yaml` opened on a red Problem pill, a banner sending you to Analyze, "Not calculated" on every result and its uncertain inputs listed as results. Every card now shows the plan, with each uncertain input at its plan figure, so a slider answers in milliseconds as on any model. Each result `monte_carlo.outputs` asks about has its range under it: P5 to P95, the mean, a mark at the plan and one line per threshold (the bagel's year: a plan of 786.32 over a mean of −15,925.94, above 0 in 34.8% of runs), and a column its rows in a table. The range is `forge simulate` with the model's own runs, seed and sampling, worked out again 400 ms after a change: the previous one stays, dimmed and marked running, and an answer a newer change has overtaken is dropped. The pill says "uncertain: 4 inputs are ranges". An input that is a distribution is a card of its own: its plan, the mean of the runs, Forge's kinds (Normal, Triangular, Uniform, PERT, Lognormal, Discrete, from its function list) and one field per parameter, named as the list names them (`=MC.PERT(min, mode, max)`); a change writes the formula, kept when Forge reads it back. No shape is drawn. `studio/tests/uncertain.mjs` checks every number on screen against `forge calculate --plan` and `forge simulate` run natively, for the seven uncertain models of the example sets.
- **`forge calculate --plan`** (ADR-076). `forge calculate` refuses a model with `MC.*` inputs. With `--plan` it calculates it once with each uncertain input at its plan figure, the rule `forge simulate` uses for each output's value at plan (`value:` beside the formula, or else the distribution's likeliest value), after the scenario, prints those figures and writes nothing. The MCP `forge_calculate` tool, the REST API's calculate and forge-wasm's `calculate` take `plan: true`, and their answer's `at_plan` lists the figures. Every output of every uncertain example equals `forge simulate`'s `at_plan` (`src/cli/commands/plan.rs`). Without it, the refusal now names `--plan`.
- **Help in Forge Studio** (ADR-077). The page linked to no documentation. Each heading now has a "?" (scenarios, inputs, results, tables, games, a tournament, the dynamics, each of Analyze's tools, a decision tree, real options, a bootstrap, a Bayesian network) that opens a few sentences, the terms the section uses, examples to open and the manual on GitHub at the tag of the release that is running, so the text matches the engine on screen. While a formula is typed, the line under the suggestions is Forge's syntax and description of the first function offered; while a key is typed in the YAML editor, the schema's description of it. The manual is linked rather than bundled: at 77 KB gzipped it would fit, but its links to source files, ADRs and examples work only on GitHub. `studio/tests/help.mjs` fails when a link names a heading the docs no longer have.
- **Every model in Forge Studio has a Model view** (ADR-077). A file that is a decision tree, real options, a bootstrap or a Bayesian network (the bagel's second shop, the wait, the first month and the slow week, and their kind in the acquisition and the microgrid) opened on an empty page with no message; its tool ran only on the Tools tab, as JSON. It now opens on a card drawn from its tool's answer: the best choice, its expected value, the plan and what can happen on it; the value with each option against deciding now; the estimate and each interval; each node's chances, with a state tapped as evidence. Checked by `studio/tests/analyses.mjs`, number by number against the tool.
- **Forge Studio shows a set's models as questions** (ADR-077). The bagel opened on its plan, and its simulation, its two games, its decision tree, real option, bootstrap and Bayesian network were reached only through Files, by file name. The welcome card of a set of several models now lists them as the questions they answer ("Cut the price if the rival does?"), each marked with its kind, and a tap opens one; a strip at the top of the Model view opens any of them later, and Files says each one's question. The kind is Forge's: `model` answers `analyses`, the analysis sections a file has (`monte_carlo`, `tornado`, `decision_tree`, `real_options`, `bootstrap`, `bayesian_network`), recorded by the parser as it skips them. Checked by `studio/tests/sets.mjs` on every set.
- **A link opens one model of an example set in Forge Studio.** `?example=` opened a set on its own main model, so the bagel's price war was two taps away from any link (Files, then Open), and a post could not link to it. `https://forge.mollendorff.ai/?example=bagel&model=price_war.yaml` now opens the price war on its games, as Open does; a file the set does not have opens the set's own model, as before. `studio/tests/games.mjs` opens the link, checks every cell of the game against `forge game` with no tap on Files, and checks the fallback.

- **A model states what it should give, and `forge validate` checks it, scenario by scenario (ADR-074, roadmap T2-SCENARIO-CHECKS).** `forge validate` compared each stored `value:` with its formula for the file as written only, and took no scenario, so a model's figures for a scenario, or a game's results, which have no `value:`, could be pinned only by a script beside the model: kinship-protocol's `scripts/check_models.py` pins 332 such figures. Model format 5.6.0 adds `expect:`, at the top of the file for the file as written and in each scenario for that scenario: any name `forge calculate` prints, a game's results included, as a number or a formula over numbers only (`kinship.barrier: =2/11`; a formula that reads a name is refused). `forge validate` calculates the file and each scenario that has an `expect:`, and lists every result that differs, with the scenario, the name and both numbers; a result passes within 10⁻⁶ × max(1, |expected|), a name the model does not give fails, and a scenario that does not calculate fails it, named. The command, the MCP tool `forge_validate`, `POST /api/v1/validate` and Forge Studio now share one function (`src/cli/commands/validate.rs`), so the MCP server and the REST API also refuse a table with columns of different lengths, as the command did. `forge_calculate` reports the expectations of the run it calculates, and Studio shows each on its card under the scenario applied, marked when Forge gives something else; Studio's check of an edit leaves them out, so an edit that moves a result away from its expectation is kept (`studio/tests/expect.mjs`). Before 5.6.0 a scenario's `expect:` is refused with the format that has it, a top-level group named `expect` is a group as before, and `forge upgrade --to 5.6.0` refuses a file with such a group. `examples/games/stag-hunt.yaml` states its mixed equilibrium, (3 − c) / 4, at each of its costs and where its population ends, worked out by hand; breaking one (=5/9 for 5/8) makes `validate` fail with `scenario c1`, `Expected: 0.555556 (=5/9)`, `Forge: 0.625`.

- **A Bayesian network reads the model and feeds it (ADR-074, steps 5 and 6; roadmap T2-BAYESIAN-LINK).** A prior or table entry was a number only (`invalid type: string, expected f64`), and `forge bayesian` took no scenario, so a network could not follow the model's inputs, and its answers could not feed a formula: kinship-protocol checks its network at nine settings by rewriting the file for each. Now:
  - **A probability may be a formula over the model's scalars** (`prior: ["=1 - p", "=p"]`). It is worked out after them, under the scenario applied. Each row must then still add up to 1, and each entry be from 0 to 1, or the calculation fails with the node named.
  - **`forge bayesian --scenario <name>`** works the network out under the scenario, and `forge_bayesian` and forge-wasm's `bayesian` take `scenario`.
  - **Named queries give posteriors as scalars of the model.** `bayesian_network.queries.<q>: {node, evidence}` gives `bayesian_network.<q>.<state>`, which formulas, `expect:`, `forge simulate` and `forge tornado` read. The network is a cell of the calculation, ordered as a game is, and a network that reads its own results is refused as a cycle. A query is checked when the file is read: a node or a state that does not exist is named, with the query.
  - **`examples/expected_loss.yaml`** feeds the probability of default given the economy into an expected loss. Beside it, Bayes' rule works the same figures out in formulas, and `expect:` pins both in the file and two scenarios (0.0975 and 58,500 as written, 0.1254 and 75,240 in a recession). `forge examples expected-loss` lists it.
  - Tests show `forge simulate` moving a prior that reads an `MC.*` input, and `forge tornado` one that reads a scalar, each run equal to Bayes' rule by hand.
  - `forge export` writes the network's results as numbers as of the export, as it does a game's. `forge import` brings them back as group `network_results`, with a warning, and rewrites the formulas that read them. A group named `bayesian_network` would be read as the network.

### Fixed
- **`SORT(values, -1)` no longer sorts its order in with the values.** Every argument was read as values to sort, so `SORT(t.data, -1)` of 3, 1, 4, 1, 5 gave 5, 4, 3, 1, 1, -1, and `SORT(t.data, 1)` had an extra 1. Only the first argument is sorted now.
- **`INDEX` of one value is that value, as in Excel** (`INDEX(5, 1)` is 5, `INDEX(5, 2)` is out of bounds). It was the error "INDEX requires an array".
- **`forge game --help` shows its long help and examples.** It showed one line: the command's doc comment in the list of commands replaced the help written with its arguments. `forge edit` is written the same way, and a test holds both.
- **`forge edit --rename` rewrites the names a Bayesian network's formulas read.** A prior or table entry may be a formula (ADR-074), but a rename left it reading the old name, so Forge refused the rename ("reads the new text as more than this rename") on `examples/expected_loss.yaml`, and `every_name_of_every_example_is_renamed_and_back` failed on main once both changes had merged. `a_scalar_a_networks_prior_reads_is_renamed_in_the_prior` fails on 803523e.
- **`forge calculate --scenario` no longer writes the scenario's results into the file (ADR-074, question 5).** Without `--dry-run` it stored them as the file's own `value:`s: with `w: 0.6` and `twice: =w * 2` stored as 1.2, `calculate --scenario short` (`w: 0.4`) stored 0.8, and `forge validate` then reported the value out of date (measured on rc.33). Under a scenario nothing is written now, and it says so; `forge_calculate` and `POST /api/v1/calculate` follow the same rule, and an inline call under a scenario returns no `calculated_content`. Export never read the stored values (it calculates the model itself), so no reader needed them. The test `calculating_under_a_scenario_writes_nothing` fails on 2f83fa8.

### Changed
- **`forge bayesian` reads its file as a model, so the file needs `_forge_version`** (ADR-074). Before, a bare `bayesian_network:` section was read on its own. A failed formula the network does not read does not fail the command.
- **A network's probabilities are each checked to be from 0 to 1**, as well as each row to add up to 1. A literal entry of −0.1 was accepted before. Evidence that cannot happen in the network (probability 0) is refused with the query named; inference gave every state 0.
- **The architecture documentation is rewritten from the code** (`docs/architecture/`). Pages 00 to 05 and 08 described Forge around v1.2 to v5.0 (`xlformula_engine`, `columns:` keys, per-table graphs, petgraph, an API "for every operation") under notes saying they were superseded, and linked to two pages deleted in 2025; nothing described the code as it is. Eleven pages now do, each with Mermaid diagrams GitHub draws in place: the C4 system context and containers (00), the components and the one-core, four-doors pattern (01), the data model and format versions (02), formula evaluation (03), dependency resolution with `PREV` and games (04), Excel (05), the command line, MCP and the browser (06), the tests and gates (07), the REST API (08), the analysis engines (09) and checklists for extending Forge (10). The index lists every ADR with its status; five statuses were wrong (ADR-004 is enforced, ADR-006 and ADR-042 are superseded, ADR-064 is accepted, ADR-076 has three steps built), and dead paths and links in ten ADRs point where the code is now. A new check, `validation/repo/src/architecture_docs.rs`, fails when a link or an anchor in these pages breaks, a source path they name is gone, an ADR is missing from the index, or a module of `src/lib.rs` is missing from the module map. Every diagram was rendered with Mermaid 11, and the example model, the error report and the workbook formulas the pages show come from running `forge`.
- **The coverage floors in CI are 99.7 / 99.3 / 99.7** (lines / functions / regions), up from 99.0 / 98.1 / 98.7, from CI's run on PR #366 (T1-COVERAGE-GATE).
- **ADR-074 decides how a scenario states its results, and how a Bayesian network reads the model (roadmap T2-SCENARIO-CHECKS, T2-BAYESIAN-LINK). Nothing is built yet.** `forge validate` checks stored values for the base case only, so kinship-protocol pins its figures, most of them results of scenarios, with a Python script. Decided, with that script's 382 checks in front of it: an `expect:` in each scenario and at the top of the file (model format 5.6.0) names any scalar the calculation gives, game results included, as a number or a formula over numbers, and `forge validate` checks every one within 10⁻⁶ (relative above 1), naming the scenario, the name and both numbers. The MCP server, the REST API and Forge Studio get the same report. `forge calculate --scenario` will stop writing: measured on rc.33, it wrote the scenario's results into the file's own stored values, which `validate` then failed. A Bayesian network will take formulas over scalars in its priors and tables, `forge bayesian` will take `--scenario`, and named queries will give each posterior as a scalar of the model, which formulas, `expect:`, `simulate` and `tornado` read; `=BAYES()` is left out. What is left out, and why, is in the ADR.
- **More of the command line is tested (T1-COVERAGE-GATE), and a YAML variance report that cannot be written says "Failed to write file"** where it said "Failed to create file" for a missing folder. The tests cover `forge functions --json`, the in-memory export, `--verbose`, `--seed`, `--scenario` and `--output` of `simulate`, `bootstrap`, `decision-tree` and `scenarios`, `validate`'s errors, and each failure of `export`, `probability seek` and `report`. `bootstrap`, `decision-tree` and `scenarios` share one loader and one result writer instead of copies, and `forge scenarios` reads the model once.
- **The evaluator is tested in full (T1-COVERAGE-GATE).** Every function of `core/array_calculator` and the function registry has tests for an error in each argument, its defaults and its edges, each asserting a value or a message: the conditional aggregates with a shorter or non-numeric sum range, `IF` over arrays, `VDB` from a part period in the second half of the life (worked by hand through LibreOffice's steps), `RATE` checked by `FV`, holidays from a column, a tilde that escapes nothing, an included file's cycle and its unreadable row mismatches. Code that could not fail no longer returns an error: `TODAY` and `NOW`, `ROW` and `COLUMN`, and the tokenizer's operators (six `#[allow(clippy::unnecessary_wraps)]` gone), a 29 February anniversary and the day 1899-12-30. The check of a short name against the included values, which are all `@namespace.path` and so never a short name, is gone. Tests that passed whatever the result (`if let` with no `else`, `matches!(v, Value::Number(_))`) now compare the result. The test count in README.md and VALIDATION.md is over 3,050.
- **The analytics engines are tested in full (T1-COVERAGE-GATE).** The sampler, scenario overrides and outputs, the Monte Carlo workbook, correlations, bootstrap (median, BCa tails), tornado, sensitivity, decision trees and Bayesian networks have tests for their failures and edges, each asserting an exact result or message. Errors that cannot happen are now infallible. One fix: the Monte Carlo workbook's sample sheets had as many rows as whichever column a hash map listed first; they have as many as the longest column.

### Fixed
- **Analyze's simulation lists the outputs in the model's order** (ADR-076). `months.profit` came as row 1, row 10, row 11, row 12, row 2, …: `forge simulate`'s JSON keys `outputs` by name, and a JSON object's keys are written sorted as text. The answer now also gives `output_order`, the order of `monte_carlo.outputs` with a column's rows in order, and Analyze lists them so. The test `the_json_lists_the_outputs_in_the_order_configured` in `src/monte_carlo/engine.rs` failed before.
- **Analyze's scenarios card says what Forge means** (ADR-076). For a model whose scenarios have no probabilities (the acquisition's `deal_risk.yaml`) it showed "Validation error: No scenario has a probability…"; it now says first that they are choices to compare, not chances, and gives Forge's message without the error kind (`studio/tests/scenarios.mjs`).
- **The documentation's dead ends** (ADR-077). docs/GLOSSARY.md, linked from the architecture documents but missing, is written, each term with where to read more. EXAMPLES.md named `MC.Correlated`, which is not a function (correlations are `correlations:` under `monte_carlo:`), and pointed to a `test-data/v1.0/` that does not exist. FEATURES.md showed `_forge_version` 8.4.0 to 8.7.0, which Forge does not read (5.1.0 now), said that strategy shares changing by generation were not in the format (they are `dynamics:`), and had no section for goal seek, break-even and sensitivity; it has one now, and `format:` and `dynamics:` have headings of their own, so a link can land on them. docs/architecture/README.md says ADR-055 and ADR-056 are built.
- **Forge Studio's Tools tab shows a whole answer** (ADR-077). An answer was cut at 6,000 characters, so the bagel price war's `forge_game` answer ended in the middle of a player's list. The answer is now shown whole, in a box that scrolls, with Copy and Download (JSON); `studio/tests/games.mjs` checks that what is on screen is the tool's answer.

### Removed
- **`ReverseFormulaTranslator`, from the library.** `forge import` reads formulas with `workbook_refs::reverse`; the old translator was exported but called by nothing in Forge, its WebAssembly module or its validation crates. The rest of `src/excel/` is now at 100% coverage (T1-COVERAGE-GATE): `text_results.rs` reads back only the workbook the writer saved, so its archive and UTF-8 checks are `expect`s with the reason; `WorkbookRefs::gives_a_date`, called by nothing, is removed; tests cover a sign and an operator in an array constant, a quote in an imported constant, `VARIANCE_STATUS` with a number threshold, a name `irr` that is not a call, a LAMBDA not called in a LET, `PREV` without its `)`, `IFS` and a `SWITCH` without a default over dates, and a formula the parser does not read on import. A text read back from a workbook is written with a quote inside doubled (`dates/print.rs`); import refuses such a text before it gets there, so no result changes.

## [10.0.0-rc.33] - 2026-11-22

Games of many players, and strategies that spread (ADR-073). A symmetric game of any number of players is written as one payoff for each strategy over how many of the others play each, not as its whole table: kinship-protocol's public goods game of five players is two lines, not 32 cells. Forge finds the mixed equilibria in which every player plays alike, for games of two strategies, and says whether a population returns to each; the `dynamics:` key follows the shares of a population generation by generation. Forge Studio draws a game of five players by count and the dynamics as a chart, and the bagel example has a price war that spreads through the city and a festival five shops will not pay for. All of it is checked against Gambit, egttools and R. Wrong answers fixed: `forge export` wrote a range `a:b` as an Excel range, `forge real-options` gave Black-Scholes prices off by up to 1.2e-7, correlated draws and BCa intervals used a normal distribution off by up to 9e-11, and a decision tree with a chance node at its root listed no outcomes in its optimal path. Wrong answers fixed, so the two weeks in docs/STABILITY.md start again from rc.33 (no earlier than 2026-12-06).

### Fixed
- **`forge export` no longer writes a range `a:b` as an Excel range (a wrong formula).** Forge reads `revenue:year` as the text of its two ends; the exporter wrote `SUM($A$2:$A$4:$C$2:$C$4)`, which Excel reads as cells. It is now refused like `[ ]`, with the reason "a range a:b has no Excel equivalent", and so is a comma outside any call (`=1, 2` was written as it stood). The tests are `a_range_or_a_comma_outside_a_call_is_not_written` in `src/excel/workbook_refs.rs`.
- **`forge import` refuses an Excel formula with a `(` never closed or a comma outside any call.** `=SUM(1` and `=1, 2` came back unchanged, for Forge to refuse later; they now give "( without )" and "a comma outside a call" (`what_excel_does_not_write_is_refused` in `src/excel/workbook_refs/reverse.rs`).
- **An unknown key in a game is named (a wrong message).** `forge game`, `validate` and every command that reads a model said `'games.hd' is not any of the forms allowed here (a mapping)` for a game with a key it does not have (`spread:` for `dynamics:`), and nothing about the key. A game is a table game or a tournament, an unknown key fails both at the game itself, and the message had nothing to prefer. Now, in a mapping that fails every form at the mapping itself, the form that fails in the fewest places is the one meant, if one does: `'games.hd.spread': there is no key 'spread' here. The keys here are description, dynamics, payoffs, players, strategies, symmetric.`, with `Did you mean 'dynamics'?` for a near miss, and a misspelt `tournment:` says it is `tournament`. Where two forms fail alike the message is the general one, as before. The test `an_unknown_key_in_a_game_is_named` in `src/parser/schema_errors.rs` fails on b47c0f7 with the general message.
- **A chance node at the root of a decision tree lists its outcomes in the optimal path (a wrong output).** `forge decision-tree` printed `Flip → (await outcome)` and then nothing, because the branches were looked up among the named nodes and the root is not one of them; a chance node anywhere else listed its branches. The test `a_terminal_node_ends_the_path_and_adds_no_outcome` in `src/decision_trees/engine.rs` fails on 6e4a729.
- **Correlated draws and BCa bootstrap intervals use a normal distribution function right to the last digits.** Both used the `statrs` crate's, which is off by up to 9e-11 for |z| from 0.9 up (measured against mpmath at 50 digits; its inverse, which Forge also uses, is right to 2e-16). They now use the one `NORM.S.DIST` uses, right to about 3 units in the last place. A correlated simulation moves in the tenth digit: on `examples/vineyard/vineyard_risk.yaml` the median profit is 39,680.667472, not 39,680.667474, and the 95th percentile 153,625.617060, not 153,625.617063, both what Python computes from Forge's draws; the printed numbers, to the cent, are the same.
- **`forge real-options` with `method: black_scholes` gives prices right to the last digits (a wrong answer).** Its normal distribution was a hand-written approximation of `erf` (Numerical Recipes), off by up to 1.2e-7: on `examples/real-options.yaml` with `method: black_scholes` the wait-two-years option was worth 3,237,829.74 and is 3,237,829.65, expanding moves by 0.014 and abandoning by 0.001 (the decision is the same). It now uses the distribution function `NORM.S.DIST` uses, right to about 3 units in the last place; the `statrs` crate's, which the code might have used instead, is right to only 11 digits (its `erf` is off by 4.9e-11 at 0.5). Calls and puts are checked against scipy 1.18.1 and mpmath at 40 digits, to within 1e-12 of the spot.
- **`forge bayesian` lists its evidence in name order.** `-e sales=slow -e weather=rainy` printed the two lines in either order from one run to the next (they were kept in a hash map); the printed probabilities and the written result were not affected. The test that gives the whole output found it, failing on some runs.

### Removed
- **Library functions of the simulation that nothing called (roadmap T1-COVERAGE-GATE).** `forge simulate`, `forge mcp` and Forge Studio draw every value through `Distribution::inverse_cdf`; a second way of drawing, `Distribution::sample` and `sample_n`, was used only by its own tests, and so were `Distribution::theoretical_mean` and `theoretical_variance`, `Statistics::probability_greater_than`, `probability_less_than` and `get_percentiles`, `Histogram::bin_centers`, and `MonteCarloEngine::sampler` and `sampler_mut`. They are gone, and with them the `rand_distr` dependency. `theoretical_variance` was wrong for two distributions: 2.96 for `MC.PERT(0, 3, 10)`, whose variance is 3.32, and -0.83 for `MC.Lognormal(2000, 500)`, whose variance is 250,000. A `Distribution` is built only by its checked constructors now: its `dist_type` is read with `dist_type()`. No number Forge prints changes.

### Changed
- **The Excel translation is covered in full (T1-COVERAGE-GATE).** `excel/previous_rows.rs`, `workbook_refs.rs`, `workbook_refs/reverse.rs` and `workbook_refs/local_names.rs` are at 100% lines, functions and regions: each refusal of a malformed formula, workbook reference, LET, LAMBDA and COUNTUNIQUE has a test of its message, and a LET name Excel cannot write (`coût`) is `_xlpm.v`. Paths no input reaches are gone: `calls_function`, which nothing called, and checks of a function name the caller had already matched. One `allow` attribute less (`too_many_arguments` on a function that no longer needs it).
- **The documentation says what games can do now (ADR-073).** The README's `forge game` row and its two lines on what is checked named only equilibria and tournaments, Gambit and axelrod: they now name games of many players, the symmetric mixes with their stability, the `dynamics:` key, egttools and the R check. `docs/EXAMPLES.md` has a Games section for the ten models of `examples/games` and the bagel's two. The architecture index calls ADR-068 and ADR-073 built, as they are, and ADR-068's example count says ten with ADR-073's.
- **The coverage floors in `ci.yml` rise to 99.0% lines, 98.1% functions and 98.7% regions (T1-COVERAGE-GATE).** They were 98.9, 97.8 and 98.6. CI's Coverage job on main after #341 measured 99.075%, 98.153% and 98.789%.
- **`TEXT` and `format:` number formats are covered in full (T1-COVERAGE-GATE).** Each code Forge refuses (an open quote, a `\` or `_` or `*` at the end, `E+` without zeros, an open `[`, a colour number outside 1 to 56, six `m`, a date mixed with digits, text between grouped digits, a point after the exponent, a comma that is not between digits, two decimal points) has a test of its exact message, and the numbers that Gnumeric 1.12 and LibreOffice 24.2 both write (grouped percent, scientific with text after it, `E-00`, zero, a mantissa that rounds up to a new power) are asserted. Where the two disagree (a percent sign after an exponent, a lone `.,` section, a lowercase `e`), nothing is pinned as right: the lowercase `e` test says it records Forge's behaviour and that Excel was not checked. The code that no format could reach is gone, and the pieces written as they are share one function. Nothing `TEXT` returns changes.
- **Tests for the printing and writing of `forge simulate` results, the files held in memory and the formula parser (T1-COVERAGE-GATE).** A column of rows with its thresholds, each output file and each failure to write one, the nesting limit of every kind of link, and the message of every malformed formula. `SimulationResult::to_json` returns the text, not a `Result` that could never be an error. Nothing else in Forge changes.
- **The coverage floors in `ci.yml` rise to 98.9% lines, 97.8% functions and 98.6% regions (T1-COVERAGE-GATE).** They were 98.6, 97.3 and 98.3. CI's Coverage job on main after #337 measured 98.90%, 97.82% and 98.61%; the floors are that, rounded down to a tenth, as before, and not from a local run. Nothing in Forge changes.
- **The coverage floors in `ci.yml` rise to 98.6% lines, 97.3% functions and 98.3% regions (T1-COVERAGE-GATE).** They were 98.2, 96.8 and 97.9. CI's Coverage job on main after #333 measured 98.67%, 97.37% and 98.37%; the floors are that, rounded down to a tenth, as before, and not from a local run. Nothing in Forge changes.
- **`forge real-options` is covered in full, and says what its approximations are (T1-COVERAGE-GATE).** `docs/FEATURES.md` listed Monte Carlo as a third valuation method; `method: monte_carlo` values each option on a binomial tree of 200 steps and does not use `monte_carlo_iterations`, and the page now says so. New tests state the other approximations as they are: a switch option is the larger of expanding and contracting by a fifth, whatever its own factors, and a compound option half an expansion plus waiting a year at half the cost. Theta and rho of a call are checked against mpmath. The decision no longer has branches for an analysis with no options, which `validate` refuses.
- **`forge goal-seek` and `forge break-even` calculate the model fewer times per search (T1-COVERAGE-GATE).** The bisection keeps the output at each end of the interval as it goes, so it no longer calculates the model again at the low end after widening the range, or at the answer it has already calculated. The answers, the iteration counts and the printed text are unchanged (checked bit for bit on ten small models and by the examples' tests). New tests use one input and one output, so each answer is known by hand: the search ranges from a positive, a negative and a zero input and their widening, a target out of reach, an output that cannot be calculated at either end, at a widened end or at a midpoint, a step the target falls inside (which never converges, ending at either neighbouring float), and `--verbose`.
- **`forge bayesian` prints no "Query Result" heading above an error.** It printed the heading, then said the variable or the evidence was wrong; the query is now asked first and the heading printed with its answer. The same code reads the network, the evidence and the query for `forge bayesian` and for the library call, and `-o` is written by the shared writer of the prediction commands. Exact tests give each output, error and written file, with the probabilities worked by hand (P(roadwork | rainy, slow) = 3/11).
- **The Bayesian engine, its inference, the decision tree and real options configs and engines, and the model's input overrides are covered by tests that assert a result (T1-COVERAGE-GATE).** Measured with `cargo llvm-cov --lib`, none of their files has a line, function or region without one. Code that validation already rules out is gone: `BeliefPropagation::query` and `query_with_evidence` were two copies of the same 60 lines (the first is now the second with no evidence), and the decision tree's optimal path, policy and outcome collector no longer re-check what validation guarantees. The overrides of a model's inputs moved to `src/types/overrides.rs` (`types.rs` was 1,462 lines), and an override of a date in an included file now gives the message the scalar's gives when the name has nothing after the include. The floors in `ci.yml` are unchanged until CI measures this.

### Added
- **The bagel's games of many shops (ADR-073).** `examples/bagel/price_war.yaml` follows the price war across the city: with a tenth of Montreal's bagel shops at $14 today, and each month the prices that earn more gaining shops in proportion (`dynamics:`), 99.1% of the shops cut after two years, each then earning 19,190 a month against 21,061 today; with loyal regulars the shops at $14 fall to 2.4%. `examples/bagel/street_fund.yaml` is new: the street's five food shops each asked for 1,000 for a December festival whose lift in sales they all share, a public goods game of five players in the count form; keeping pays 374.85 more whatever the others do, so no one pays, though all paying would leave each 2,125.73 better off, and a borough that matches every dollar makes everyone pay. The numbers are worked out by hand and in Python from the plan's margin, and asserted in `src/cli/commands/game.rs`; both are in Forge Studio's bagel set.
- **Games of many players and the dynamics are checked again in R, and through the MCP server.** `validation/games/many_players.R` works out from the payoffs alone, in R, every generation of the dynamics (and the whole path where its end is known by hand), the symmetric mixed equilibria of games of two strategies as the roots of the population function, with their stability and payoffs, the volunteer's dilemma's closed form and the public goods game's pure equilibria, on the same seeded games as the Python checks and the bagel's price war: 86 games and 3,713 generations on every pull request, 0 failed. The bagel's price war is also stepped against egttools, and its festival compared cell by cell and against Gambit. A test calls `forge_game` in-process on the bagel's price war and festival and on the volunteer's dilemma, by path and as text with their includes.
- **Forge Studio draws a game of many players by count, and the dynamics as a chart (ADR-073).** Studio drew a game of three or more players as the list of its profiles, 32 rows for the public goods game of five, and drew none of the dynamics. A game whose players are alike (each has the same strategies, and gets the same payoff for its own strategy and the others' split, read off Forge's cells) is now one row for a player's own strategy and one column for each way the others split: the public goods game is 10 numbers, a cell marked where a player of a pure equilibrium stands. Its pure equilibria are listed by split, with how many profiles each is: at r = 5, the 32 are 6 lines. A game with `dynamics:` has the shares by generation as a chart, with the last shares and average payoff named beside it, a generation's shares where the chart is pointed at or touched, and the path as a table. Each equilibrium says whether a population returns to it, where Forge says. The Games set adds `public-goods.yaml`, `volunteers-dilemma.yaml` and `hawk-dove.yaml`. `studio/tests/games.mjs` checks every number against Forge's report: each count against every cell with that strategy and split, the splits and their payoffs, the symmetric mixed equilibria, the last shares (hawks at 2/3; the stag hunt all stag from 0.8 and all hare in `few_stags`), and the generation under the pointer.
- **A symmetric game of many players is written in two lines, not as its whole table (ADR-073, roadmap T2-GAME-THEORY-MORE).** `symmetric: true` took exactly two players, so kinship-protocol's public goods game of five players was 32 cells of five payoffs, written by a script. Now a symmetric game of any number of players can give one payoff for each strategy, a formula over how many of the other players play each (`pg.others.contribute`), and Forge expands it into the table every result is worked out from: equilibria, dominance, the even mix, `forge game`, tornado and the rest. `examples/games/public-goods.yaml` has five players: below a multiplier of 5 everyone keeps (10 each, where contributing together would give 16), at 5 all 32 profiles are equilibria, and above it everyone contributes, as by hand (keeping pays 10 (1 - r / 5) more whatever the others do). `validation/games` checks the expansion cell by cell and the pure equilibria against Gambit, on that game and 300 seeded ones of three to five players. A symmetric game of three or more players written out as a table is refused with a message that shows the count form, and a symmetric game's message now says every player needs the same strategies, not two players.
- **The mixed equilibria of a symmetric game of two strategies, for any number of players, and whether a population returns to each (ADR-073, question 4).** A game of three or more players had its pure equilibria only, so in the volunteer's dilemma (one of five must do a chore) Forge listed the five profiles with one volunteer and nothing on what happens when no one knows who: the mix in which each volunteers with 1 − (c / b)^(1 / (n − 1)). Now Forge finds every mix in which all players play alike, as the roots between 0 and 1 of the population function g(x) = Σ C(n−1, k) xᵏ (1−x)ⁿ⁻¹⁻ᵏ dₖ (dₖ: what the first strategy pays more than the second with k of the others playing it), and lists them after the pure ones by increasing share. `<game>.equilibrium_<k>.stable` is 1 when a population returns to that equilibrium after a small change in the shares and 0 when it moves away, for every equilibrium in which all play alike, pure or mixed, two players included (the stag hunt: both pure ones stable, the mix at 3/4 not). Where the two strategies pay the same whatever the others do (the public goods game at r = n) every mix is an equilibrium: `degenerate` is 1, the tie is named, and none is listed. Such a game of three or more players has no `equilibria` count, since mixes in which players differ are not looked for, and both `forge game` and the error for that name say so. `examples/games/volunteers-dilemma.yaml` has five players: each volunteers with 0.204729, and nobody does with 0.318108, against 0.16 for two players, as by hand. The roots come from the `polycool` crate (linebender), not `roots` as ADR-073 first chose: measured, `roots` 0.0.8 missed a root in 41,413 of 119,818 such polynomials of five to eight players; with polycool and three steps from the exact algebra around it (a root at either end divided out, a root where g touches 0 found from g′, two roots with g within the tie between them made one), all of 31,500 polynomials of two to eight players had the exact number of roots (sympy). `validation/games/symmetric.py` checks the volunteer's dilemma of 2 to 8 players against the closed form, and seeded games of three to five players against the exact roots and Gambit's `enumpoly_solve`, every equilibrium Gambit finds being one of Forge's, with each payoff and `stable` worked out with fractions. For two players, the symmetric equilibria are the support enumeration's, as before: a test compares them on 2,000 seeded games. `forge game -o` has `stable` on such an equilibrium and `symmetric_searched` on the game.
- **Strategies that spread: the `dynamics:` key of a symmetric game (ADR-073, question 3).** An equilibrium says which states are stable, not which one a population reaches or from where: in the stag hunt, all-stag and all-hare are both equilibria, and Forge said nothing on which a population ends in. Now a symmetric game, of any number of players and strategies, in the table form or the count form, can have `dynamics: {start: {stag: 0.8, hare: 0.2}, generations: 100, baseline: 0}`, and Forge follows the shares by the discrete replicator equation, x′ = x (f + b) / (f̄ + b), generation by generation, where f is what a strategy pays against the population over every way the other players' strategies can fall. `start`, `generations` and `baseline` can be formulas, so a scenario or a tornado moves them. `<game>.dynamics.share.<strategy>` and `<game>.dynamics.payoff` are the shares and the average payoff after the last generation; `forge game` prints every generation, and `-o` writes them (`dynamics.path`), as Forge Studio's data has them. A strategy still played that pays no more than minus the baseline would take its share below 0, so it is refused with the strategy, the generation and a baseline that is enough. `examples/games/hawk-dove.yaml` (V = 4, C = 6) goes from 10% hawks to 2/3, as by hand (V / C); `examples/games/stag-hunt.yaml` now has dynamics too, all stag from 0.8 and all hare from 0.7. `validation/games/dynamics.py` checks every generation against egttools 0.2.1's replicator gradient, with each average payoff worked out exactly, on those games, the volunteer's dilemma of five players, rock, paper, scissors of three, the examples and 300 seeded games of two to five players. That suite found a fault before release: the shares were divided by f̄ + b, which equals their sum only on the simplex, so where f̄ is below 0 a rounding grew by b / (f̄ + b) each generation, and in a seeded game of three players the share of one strategy passed 1 in generation 23; each step now divides by the sum, the same number on the simplex.
- **The quantiles of each distribution are checked against scipy.** `MC.Normal`, `MC.Triangular` (symmetric and not), `MC.Uniform`, `MC.PERT` and `MC.Lognormal` at five probabilities each, within 1e-9 of scipy 1.18.1. New tests also give each refused distribution, threshold, correlation and engine setting its exact message, and `monte_carlo/distributions.rs`, `statistics.rs` and `engine.rs` are fully covered. Two lint allows went with the removed code, so the budget in `validation/repo/src/no_skipping.rs` falls from 36 to 34.

## [10.0.0-rc.32] - 2026-11-21

Wrong answers fixed, and a stricter, standard validator. `forge import` read a range over part of a table's column as the whole column, SWITCH with two arguments gave an answer instead of an error, and a NaN or an infinity in a model gave different answers in Forge, in its workbook and after the round trip; all three are fixed. A YAML merge key (`<<`) is refused with one message wherever it is written (ADR-071), and the `jsonschema` crate checks every model again (ADR-072). `forge import` also reads workbooks it did not write, and there are two new examples: `inherited-budget` and the takeover's rival bidder as a game. Wrong answers were fixed, so the two weeks in docs/STABILITY.md start again from rc.32.

### Fixed
- **A YAML merge key (`<<: *base`) is refused with one message, wherever it is written (ADR-071, roadmap T1-YAML-MERGE-KEYS).** Each part of a model met a key named `<<` in its own way: in a tournament's players it was "not any of the forms allowed here", in a payoff row a strategy named `<<`, in a scenario "must be a number, not a mapping", in a `decision_tree:` branch an "unknown field". A scalar written `y: {<<: *x}` was accepted without a word, and no scalar `y` existed: a formula that read it failed with "Unknown variable", and with none its value was lost without a word. Now every model text becomes YAML through one function, `parser::read_yaml`, which refuses a merge key anywhere with its place: `'scenarios.more.<<' is a YAML merge key (<<), which Forge does not read: YAML 1.2 dropped merge keys`. This is in the model, an included file, each document of a multi-document file, `forge upgrade`, the MCP server's inline models and the commands that read their own section (`simulate`, `scenarios`, `tornado`, `bayesian`, `bootstrap`, `real-options`, `decision-tree`). It replaces the scenario message the entry below names for `<<:`. Anchors and aliases (`players: *roster`) work as before; docs/FEATURES.md says so. Found building kinship-protocol's models; the test in `src/parser/merge_keys.rs` (`every_place_gives_the_same_refusal`) fails on caf9097.
- **One bad scenario no longer makes the good ones look wrong (a wrong message).** A model with a scenario that had a misspelt key (`scalar: {c: 2}`) got the right line for it, "a scenario has no key 'scalar'. Did you mean 'scalars'?", and two wrong ones for a scenario that was fine: `'scenarios.good.description' must be a date (YYYY-MM-DD), not the text "fine"` and `'scenarios.good.scalars' must be a number or text, not a mapping`. Each scenario also fails the flat form of `scenarios:` (a name and its value), deeper in, and the deepest form was the one reported. Now the form under which the fewest scenarios fail is reported, so only the bad one is named. A key close to none of a scenario's (`weight:`), a comma inside a flow-style description, or a YAML merge key (`<<:`) is now named as the one unknown key, where before every scenario in the file was reported. Found building kinship-protocol's models (roadmap T1-SCENARIO-FALSE-ERRORS); the test in `src/parser/schema_errors.rs` (`one_bad_scenario_does_not_make_the_good_ones_wrong`) fails on 4077877.
- **`forge import` reads a range over part of a table's column as that part, not the column (a wrong answer).** A formula that summed some rows of a table, `=SUM(sales!A2:A3)` of 10, 20, 30 and 40, was imported as `=SUM(sales.amount)`, 100 where the workbook has 30, without a warning; and a running total down a column, `=SUM($A$2:A2)`, `=SUM($A$2:A3)`, ..., came in as `=SUM(amount)` in every row, 100, 100, 100, 100 where the workbook has 10, 30, 60, 100. A range is the column only when it runs from the table's first data row to the column's last cell; any other range is imported as its values, with a warning that says so. Found reading the importer for T1-EXAMPLE-EXCEL-ROUNDTRIP; the test in `src/excel/importer/mod.rs` (`a_range_over_part_of_a_column_is_not_the_column`) fails on b14fe77f. A wrong answer fixed, so the two weeks before the stable release start again.
- **`forge import` says when it drops a formula column, and no longer reads a third column as a formula unless it is headed `Formula`.** A sheet with rows above its header had every formula column imported as text, with no warning. A column whose first row was typed in and whose other rows held formulas came in as its values silently; it now comes in as one formula when that is possible (Added, below), and otherwise with a warning. On a sheet of scalars, any third column (a unit, a comment) was read as a Forge formula written as text, as in workbooks from before format 5.1.0.
- **SWITCH needs at least three arguments, as in Excel.** `SWITCH(1, 2)` gave 2, reading the 2 as a default with no value to match; it is an error, as its test (`test_switch_insufficient_args`) always meant. No example or validation case calls SWITCH with fewer.
- **No model holds NaN or infinity, so Forge, its workbook and the round trip agree.** YAML reads `.nan`, `.inf` and `-.inf` as numbers, and Forge took them: with `[3, .nan, 2, 1]` in a column, MEDIAN was 2.5 (the NaN counted as a value above the others), MIN, SMALL, QUARTILE and RANK gave answers and MAX, LARGE, PERCENTILE, STDEV and VAR #NUM!; `forge export` wrote the NaN as the text `NAN`, so the workbook's MEDIAN was 2 (LibreOffice), and `forge import` read that cell back as 0, so the model's was 1.5. A formula reached NaN too: `1E309` was read as infinity, `=1E309 - 1E309` gave NaN, `forge calculate` wrote `value: .nan` into the model, `forge export` wrote the formula `inf - inf` with a cached `NaN` (LibreOffice: Err:502), and `forge import` of that workbook wrote `nanres: .nan`. Now each way in is closed: a model with a number that is not finite is refused as it is read, naming the place (`'t.x row 2' is .nan, which is not a number a model can hold`), in every file and from every command, the browser and MCP included; a formula's stored `value:` is not checked, as it is calculated again, so a file an older Forge wrote with `.nan` still opens. A number past the largest double in a formula (`1E309`) is #NUM! as it is read, as Excel refuses it. Arithmetic that is not a number (infinity minus infinity) is #NUM!, as an overflow already was. A cell of a workbook that holds NaN or an infinity, which only a workbook Forge exported can, is imported as Excel's #NUM! (as an error cell, named in the warnings), never as `.nan`. No example, validation case or Studio model holds one.

### Changed
- **The `jsonschema` crate checks every model again, instead of a reader of Forge's own (ADR-072).** ADR-069 had replaced it on 2026-11-20 mostly for its size in the browser. `jsonschema` is the implementation the official JSON Schema Test Suite is run against (Bowtie), with years of use outside Forge; the reader was a day old and only checked against it. Nothing changes in which models are accepted or in what is said: the messages are still Forge's own (`schema_errors.rs`), and while both were in place, every model a test read and 78,838 generated ones got the same lines from both. Forge Studio's download grows by 682 KB gzipped (1,355,065 to 2,037,051 bytes before wasm-bindgen), under ADR-070's 3 MB ceiling: what it buys is a standard validator in place of 2,000 lines of our own. The reader's own tests go with it, so the test count in `README.md` and `VALIDATION.md` is "over 2,700" (it was 2,750). `getrandom` is now allowed in two versions (0.3 through `jsonschema`'s `ahash`, 0.4 for Forge), and `r-efi` with it (5 and 6, for UEFI firmware only), the maintainer's decision that the rule against duplicate crates does not compete with keeping a core library (`clippy.toml`, CLAUDE.md).
- **The coverage floors in `ci.yml` rise to 98.2% lines, 96.8% functions and 97.9% regions (T1-COVERAGE-GATE).** From CI's run on main after #326, which measured 98.21%, 96.88% and 97.91% (they were 97.1, 94.8 and 96.3), rounded down to a tenth as before. The Coverage job fails below them.
- **More of the evaluator is covered by tests that assert a result (T1-COVERAGE-GATE).** Its functions are checked argument by argument: an error in any argument is passed on as it is, and text where a number is needed is refused with that argument's message (`each_argument`, a helper of the evaluator's tests), for the financial, trigonometric, rounding, logarithm, normal-distribution, statistical, schedule, date, lookup, text and Forge functions. New tests reach what none did: NORM.S.DIST near 0, where it sums a series (to 1e-15 of mpmath's values); IRR finding the root nearest its guess when Newton's method has no NPV to start from; ACCRINT with coupons before the issue date and at the ends of the calendar; text criteria such as `">b"` in COUNTIF, which compare text with text ignoring case (LibreOffice counts the same); WEEKNUM for weeks starting on each day; DATEDIF's anniversaries, from 29 February as Excel takes it; DDB with a factor of at least the life; VALUE's signs, exponents and times; SWITCH comparing arrays; the evaluator's own errors (an index into what is not an array, a call of what is not a LAMBDA, a row past the end of a column). Reference values are from LibreOffice Calc 24.2 where it agrees with Excel. Forty tests that read a column with `if let` or `match` passed or panicked whatever the column held; they now fail unless it holds what they check (`ColumnValue::texts`, beside `numbers`). A test that accepted MEDIAN of an empty column either failing or giving 0 asserts that it fails, and 43 tests that asserted nothing do: 36 ended in `let _ = calculator.calculate_all();` and seven in `assert!(result.is_ok() || result.is_err())`. Each now asserts what its formula gives, checked by hand; the 17 that put a text formula (LEFT, MID, UPPER, SUBSTITUTE and the like) in a scalar, which holds a number, assert that the scalar refuses it and what the function gives, and one that calculated no formula at all concatenates its two columns. Code no test could reach is gone: IRR read its first argument twice (it reads the value it has); the bisection's check for an NPV that is not a number (both ends of a bracket have one, and so does every rate between them); ACCRINT's second build of a coupon it had built; `with_day(1)`'s failure; the normal distribution's check for a z that is not a number (it gives one that is not either) and the error of a standard normal distribution that cannot fail to exist; PERCENTILE's and QUARTILE's own answer for one value (the interpolation gives it); VALUE's failure to read the text it wrote itself; INDIRECT's check that a split at a dot has two parts. PRICEDISC, YIELDDISC and ACCRINT moved to `financial/securities.rs`, so `financial.rs` stays under 1,500 lines.
- **Forge Studio's download has a stated purpose and a ceiling of 3 MB gzipped (ADR-070).** CI failed above 1,362,000 bytes, a number with no reason written down, and it pushed code toward replacing libraries for size alone (ADR-069's schema reader in part, and a hand-written scan instead of `regex` in #323). The target is now Studio usable within 3 seconds on a 10 Mbps connection on a first visit (conference or hotel Wi-Fi in the cities Studio is shown in), which allows 3,000,000 bytes gzipped; the module is about 1.29 MB. Growth over 100 KB in one pull request is said in its description and here, and size alone is no reason to replace a library with code of our own (CLAUDE.md). Two roadmap items follow: deciding again between Forge's schema reader and `jsonschema` (T1-REVISIT-VALIDATOR), and importing a sheet of scalars headed in another language (T1-IMPORT-OTHER-LANGUAGES).
- **`examples/README.md` says Studio opens the games.** It said Studio opened every example but `games/`, which has been wrong since rc.31.

### Added
- **`forge import` reads a workbook it did not write (roadmap T1-EXAMPLE-EXCEL-ROUNDTRIP).** Titles above a table, headings merged over its columns, a blank row inside it and a total row under it are taken out of the table, and every formula that reads the sheet is still translated by the rows it names; the total row's cells come in as scalars (`monthly_total.revenue: =SUM(monthly.revenue)`), and `=Monthly!D17` elsewhere reads `monthly_total.revenue`. A sheet of labels and values, with `Value` or nothing over the values, is a sheet of scalars named from the labels (`Opening volume` is `assumptions.opening_volume`), with its `Unit` and `Notes` or `Comment` columns kept as `unit:` and `notes:`. Headers that are not names become names (`Volume (kg)` is `volume_kg`). A named range is read as the cell or range it names. A column whose formula changes once (from July) or has a number typed over it in a row or three comes in as one formula that picks by row, `=IF(ROW() <= 6, a, b)` or `=IF(ROW() = 10, 21000, a)`, with a warning that names the rows, instead of as values. The heading over the import's warnings says "What the import changed or could not keep" (it said every one was a formula imported as values). docs/FEATURES.md lists the rules and what is not read.
- **A budget inherited as a workbook (`examples/inherited-budget`).** Kestrel Coffee Roasters' FY2027 budget: three sheets laid out by hand (titles, merged headings, a blank row between the half-years, a total row, a named range, number formats, units and comments, and October's staff cost typed in), written with openpyxl by `make_workbook.py` and calculated by LibreOffice, never by Forge. `forge import` reads it and calculates to every number LibreOffice stored, the months, the total row and the summary (asserted in `excel_io/mod.rs`, `inherited_budget`); it names three things: the price rise from July and October's typed staff cost, kept as formulas that pick by row, and H2's revenue over H1's, a sum over part of a column, imported as its value. `forge audit` follows net income down to October's 21,000. With a pay rise to 22,500 a month and both put back as formulas (`SUMIFS` by month for H2 over H1), net income is 642,935.46; left typed in, October would have overstated it by 1,125. `check_export.py` exports the model and has LibreOffice recalculate every formula on load: 120 numbers, 103 formulas, 0 different. The README says what import does not read.
- **The takeover's rival bidder, as a game (`examples/acquisition/deal_game.yaml`, `forge game`).** Quillon's board asks for sealed best and final offers, and Valdane and Thornvale each bid a 30% or a 40% premium. Each payoff is the bidder's value created from `deal.yaml` (a point of premium costs 12.24, so Valdane's 224.51 at 30% is 102.11 at 40%); Thornvale's synergies are a round 530 against Valdane's 603.15. Both bidding 30% and both bidding 40% are equilibria, and both expect 61.2 less at 40%: the knockout bid is a trap, not a way out. With cost cuts worth 400 (`thornvale_cost_only`), both bid 30%. Worked out by hand and with nashpy 0.0.43 and asserted in `game.rs`; `validation/games` checks the file against Gambit (25 named games, from 23); Studio's acquisition set opens it, and `studio/tests/games.mjs` checks it. Where `deal_bid.yaml` types in Thornvale's chances, this works its choice out.
- **The bagel README shows `forge audit`.** The year's profit, 786.32, traced to its 15 inputs (9 in `bagel.yaml`, 6 in `costs.yaml`) and two data columns, asserted in `audit.rs`. No story example's README showed the command before.

## [10.0.0-rc.31] - 2026-11-20

Games in Forge Studio. A model with a `games:` section shows each game on the Model view, worked out again with every input and scenario: a payoff table with its equilibria marked, a tournament's ranking and matches, and each game's results under the names a formula reads them by. Studio has a Games set with the seven `examples/games` models, and the bagel has a price war. No wrong answer is fixed in this release (the Bayesian network's last digit is not one: docs/STABILITY.md promises no numbers to the last digit), so the two weeks still run from rc.30: the stable release is no earlier than 2026-12-04.

### Fixed
- **The list of scenarios in "Scenario 'x' not found" is in name order.** It listed them in the order of a hash table, so the same mistake gave a different message from one run to the next (`Available: ["big", "zero", "bad", "later", "base"]`). `forge compare` and the other commands that apply a scenario now list them sorted. `comparison_json` no longer adds a `null` row for a date variable that has no values. Tests in `compare.rs` fail on the commit before (the order, with five scenarios, matched by chance once in 120 runs).
- **A Bayesian network gives the same probabilities, to the last digit, on every run.** Its nodes were kept in a map whose order is random from one run to the next, and the factors of the inference were multiplied in that order, so the last digit could move: `forge bayesian examples/bagel/slow_week.yaml -q roadwork -e sales=slow -e weather=rainy` gave P(no road work) as 0.7272727272727272 on some runs and 0.7272727272727273 on others (both 8/11 to within one unit in the last place). The nodes and each conditional probability table are now kept in name order, so the answer is the same on every run and whatever order the nodes are written in the file, and the order in which nodes are listed, and which of several errors in a network is reported, no longer change from run to run either. A test builds the slow-week network 200 times, in each of the six orders of its nodes, and requires the same bits each time; it fails on 4fe05ea.
- **The `cargo binstall` install checks ask GitHub with the job's token.** The macOS check of rc.30 took 18 minutes: every request cargo-binstall made to GitHub's API to find the release's archive got 403 Forbidden, the limit of 60 requests an hour for a caller without a token, which GitHub's macOS runners share and had used up. cargo-binstall waited 120 seconds for each of the four macOS archive names it tries, twice, so the first of its five tries failed after 16 minutes and the second passed after a 91-second wait; under the new 20-minute limit (Changed, below), one more wait would have failed the check. The checks now pass `GITHUB_TOKEN`, which raises the limit and changes nothing that is installed. A user's own computer has its own 60 an hour.
- **The README counts six prompts in `docs/PROMPTS.md`, and names the games one.** #316 added a sixth prompt (games); the README still said "Five more prompts" and listed five. It now says six and lists games.

### Changed
- **One version of each crate but syn (roadmap T1-NO-SKIPPING).** `multiple_crate_versions` is no longer allowed in `Cargo.toml` or `forge-wasm/Cargo.toml`. statrs is used without its default features, so nalgebra and its four versions of glam are out of the tree (99 lines fewer in `Cargo.lock`). petgraph, which pulled a second hashbrown and foldhash, is replaced by `src/core/array_calculator/graph.rs`: the same topological sort and strongly connected components, visiting nodes in the same order, checked against petgraph on 5,000 random graphs, so the calculation order, which error is reported first and every number are unchanged. syn 2 and 3 are both still in the tree, because tracing-attributes, zeroize_derive and windows-implement have no syn-3 release; `clippy.toml` allows syn alone (`allowed-duplicate-crates`, counted in `validation/repo`), so any other duplicate fails clippy.
- **The install checks after a release stop after 15 and 20 minutes.** On 2026-11-20 the macOS `cargo binstall` check of rc.30 was still on its install step 25 minutes after the other five checks had passed (the step takes seconds elsewhere and retries five times at most 150 seconds each), and a job with no limit runs six hours before GitHub stops it. The Homebrew checks now fail after 15 minutes and the binstall checks after 20, each with its log.

### Added
- **The calculator's core is asserted in full (roadmap T1-COVERAGE-GATE).** `core/array_calculator/mod.rs`, `recursive.rs`, `order.rs` and the new `formats.rs` (the check of a formula's `format:` against its value, moved out of `mod.rs`, which was over 1,500 lines) are at 100% of lines and regions in a full run. New tests give each way a calculation stops its exact message: a later row that fails or is not a number (in a column of text, of true/false or of numbers), a formula that does not parse, a table with formulas and no rows, a `format:` of the wrong kind for its value (a scalar, a column, a column of dates, a format the parser would refuse, in `calculate_all` and in the outputs of a simulation), a cycle, a name that fits two scalars, a scalar formula that gives a column, and, in a group of columns that read each other through `PREV`, a failing row, a syntax error, an empty table, a read of the whole column, an ambiguous name and a scalar named like a column. Code no input could reach is gone: `cell_dependencies`, `extract_scalar_dependencies` and `dependency_graphs` cannot fail and no longer return a `Result` (which also removes a `clippy::unnecessary_wraps` allow, so the budget for lint allows in `validation/repo` falls from 37 to 36), the steps of a calculation hold their plan and context as stated invariants where an `if let` had an `else` that never ran, a name laid over the context twice is put back correctly without a set that tracked it, and the cycle check of the grouped steps (they cannot have one). The timing test of 16,000 rows of `INDEX`/`MATCH` and `SUMIF` ran only in a release build, so the coverage run never reached it; it runs in every build now with the same limits (10 and 24 times a plain search of the column; a debug build took 0.9 and 3.5 times, release 3.4 and 11.8). The test count in `README.md` and `VALIDATION.md` is "over 2,650".
- **The bagel example has a price war (`examples/bagel/price_war.yaml`, `forge game`).** Bagel Lune and the shop across the street each hold $16 a dozen or cut to $14 every month. The payoffs are each shop's monthly margin before rent and staff, read from the plan (`bagel.yaml`, `costs.yaml`): 21,489 each if both hold, 25,585 and 12,894 if one cuts, 19,189 each if both cut. Played once, cutting dominates and both lose 2,300 a month: a prisoner's dilemma the plan's own numbers make. Played month after month with a 0.95 chance that both shops are still open, tit for tat and grim trigger cannot be beaten by a discounter (the threshold is 0.640); with loyal regulars (a cheaper shop takes 55%, not 70%) holding dominates, and with the rival's lease ending (0.6) only the discounter is stable. Every number is checked by hand, with nashpy 0.0.43 and with the axelrod library 4.14.0 (4,000 seeded matches of each pair, within 1.19 standard errors) and asserted in a `bagel_example` test.
- **Forge Studio shows a model's games (ADR-068).** A model with a `games:` section shows each game on the Model view: a payoff table with the pure equilibria marked, the equilibria with their chances, the strategies removed as dominated, and a tournament's ranking, collectively stable players and the match of every pair. They are worked out again with every input changed and every scenario tapped, so dragging the share a cheaper shop takes in the bagel's price war, or tapping `loyal_regulars`, moves the equilibrium from (cut, cut) to (hold, hold). The bagel set has `price_war.yaml` (open it from Files), and the Tools tab has `forge_game`. To draw the table from Forge's numbers alone, `forge game -o`, `forge_game` and forge-wasm's `game` now report every cell's payoffs (`cells`), and forge-wasm's `model` names the games. `studio/tests/games.mjs` checks every number on screen against the `game` tool in the plan and both scenarios, and runs in CI.
- **Forge Studio has a Games set.** The seven models of `examples/games` open from the welcome list: the stag hunt (first), chicken, Axelrod's tournament, the inspection game, a tournament with mistakes, the battle of the sexes and a tournament that goes on with a chance after each round. `studio/tests/games.mjs` opens each from Files and checks every game in it against the `game` tool, every equilibrium with its chances included, and that the stag hunt's scenario `c3` and a cost typed on its card move its mixed equilibrium to (3 - c) / 4 stag, worked out by hand. Every test that runs on all the sets (the numbers on screen, the grid, formulas and elements changed on their cards, suggestions, keys, scenarios) runs on it, and forge-wasm calculates the stag hunt natively and in the browser to the same numbers (`tests/cases.json`). Running those tests on it found that Studio left out a game's results: `forge calculate` gives them as scalars a formula reads (`stag_hunt.even_mix.me.stag`, `stag_hunt.equilibrium_3.me.stag`), and the page neither showed them nor offered them while a formula was typed. Each game's card now lists its results by name with Forge's values, and the suggestions offer them, from Forge's `calculate` answer (a third equilibrium is named only when there is one). Where a game's results crowd a name out of the 16 offered for its first three letters, the suggestion tests require it once more is typed.
- **`forge tornado` and `forge real-options` are asserted in full (roadmap T1-COVERAGE-GATE).** `cli/commands/prediction/tornado.rs` and `real_options.rs` are at 100% of lines and regions in a run of the prediction tests, with tests for each refusal and its exact text (a missing file, text that is not YAML, no section, an unknown key, no inputs or options, an input range the wrong way round, an unknown output or option, a volatility out of range, an output that does not calculate), `--verbose`, `--compare-npv`, `--option`, `--output-var`, a bar of an input that does not move the output, an option with no rule of thumb, and `-o` to a file and to a folder that is not there. The prediction commands that write `-o` share `write_result` (it serialises, writes and says so). Code no input could reach is gone: `RealOptionsEngine::analyze` could not fail and no longer returns a `Result`, the second YAML read of a model that was just parsed cannot fail, and a result with no `probability_exercise` (it is always empty, so `forge real-options` never printed it) has no line for it. The field stays in the JSON.
- **`forge compare` is asserted in full (roadmap T1-COVERAGE-GATE).** `cli/commands/compare.rs` is at 100% of lines and regions in a run of its own tests: the table of a model with a date, a description, a `format:` and a verbose line (with every character of the output), the CSV and the JSON of a date, a scenario with no value (`—`), each way the command stops (a missing file, an unknown scenario, an override of a name the model does not have, a calculation that fails), and the terminal's width: `COLUMNS`, then the terminal's own (read from a pseudo-terminal opened by the test), then none. `terminal_width` takes what it reads as parameters, and `window_columns_of` the descriptor, so a test gives them. The comparison's lookup of a description no longer has a branch that could not happen.

## [10.0.0-rc.30] - 2026-11-20

Games. A `games:` section (format 5.5.0) finds each game's dominated strategies, pure and mixed equilibria and even-mix payoffs, and a `tournament:` plays repeated games between built-in strategies with exact expected values; `forge game`, `forge_game` (the 21st MCP tool) and forge-wasm read them, and seven examples ship in `examples/games`. The games are compared with Gambit, the axelrod library and R in CI, and no disagreement was found. Wrong answers fixed (`MAX` and `MIN` of dates, `XNPV` with a date before the first, `ROUND` at -309 and below, `HOUR`, `MINUTE` and `SECOND` past 9999-12-31, and more under Fixed), so by docs/STABILITY.md the two weeks start again from this release: no earlier than 2026-12-04. Forge Studio downloads 679 KB less.

### Changed
- **The coverage floors in CI rise to 97.1% lines, 94.8% functions and 96.3% regions (roadmap T1-COVERAGE-GATE).** From 95.6, 92.6 and 94.6: CI's run on main after the tests of the Excel exporter and the formula translator measured 97.15%, 94.86% and 96.39%. Floors are set from CI's number, not a local run; they go on rising to 100. The test count in `README.md` and `VALIDATION.md` is "over 2,600", which the last merges passed (the repository check that compares them with the real count failed on main until now).
- A tornado bar that does not move said "the output's formula does not use it", which was not always so (a game's equilibrium reads every payoff and can stay put; `=MAX(x, 100)` reads x). It now says "the output does not use it, or does not move over this range".

### Added
- **The games are checked against Gambit, axelrod and R in CI (roadmap T2-GAME-THEORY-E2E, ADR-068).** `validation/games` runs `forge game -o` on 23 named games (kinship-protocol's three at four costs each, the inspection game at three penalties, battle of the sexes, matching pennies, rock-paper-scissors, a game solved by three steps of dominance, and degenerate ones) and on the examples that ship, and on seeded random games from 2 x 2 to 6 x 6 with ties on purpose, and compares the equilibria with Gambit (pygambit 16.7.0); the match values of every pair of the nine strategies in three settings with the axelrod library (4.14.0), as averages of seeded matches within 4.5 standard errors; and the closed forms of 2 x 2 games with R. A disagreement fails the run unless Forge reports the game as degenerate, and a degenerate report has to be proved by the suite, so it cannot excuse a disagreement it does not describe. The `Games vs Gambit, axelrod and R` job in `validation.yml` runs it on every pull request that changes `src/` or `validation/`, and weekly with a new seed. No disagreement was found, so Forge did not change.
- **`forge sensitivity` is asserted in full (roadmap T1-COVERAGE-GATE).** `cli/commands/analysis/sensitivity.rs` has tests for each refusal with its exact text (a missing file, an unknown or ambiguous name, a date as the second input, each malformed range, in the core, the printed table and the JSON), an output the model does not have, and the verbose lines of both tables; the tests that took a result apart with `let ... else panic!` now read its JSON. The table and the JSON find the model's names through one function, and the matrix's cells through another, so the checks they repeated (a date input, the second input's name) are made once. Code no input could reach is gone: an error for JSON that cannot fail to write, and one for setting an input whose name was just found.
- **Games in the model format (roadmap T2-GAME-THEORY, ADR-068, format 5.5.0).** A `games:` section holds games played once: players, their strategies, and a payoff table whose cells are numbers or formulas over the model (`hare: {stag: =3 - c, hare: =3 - c}`). Forge works out each game's strictly dominated strategies, its pure equilibria (any number of players), its mixed equilibria (two players, by support enumeration), and each strategy's payoff against an even mix, and stores them as scalars named under the game (`inspection.equilibrium_1.human.audit`), which formulas can read and `scenarios`, `compare`, `tornado`, `sensitivity`, `goal-seek` and `simulate` can use as outputs. kinship-protocol's stag-hunt flags become `=IF(stag_hunt.even_mix.me.stag > stag_hunt.even_mix.me.hare, 1, 0)`. A cell that cannot be used names itself (`me's payoff in games.stag_hunt.payoffs.hare.stag`); a game that reads its own results is a cycle; a result a game does not have says how many equilibria it has; a degenerate game says so. Every equilibrium in the tests is checked with nashpy 0.0.43 or by hand. `forge schema v5.5` and `forge upgrade --to 5.5.0` know the format; files of the earlier formats read as before. `forge export` warns and names the games (`games: not exported (stag_hunt)`): Excel cannot find an equilibrium, so the payoff formulas are not written and the results are numbers as of the export; before this check it wrote them without a word, and a changed input in Excel moved nothing. `forge game model.yaml [--game NAME] [--scenario NAME] [-o FILE]` prints each game's dominated strategies, equilibria, ties and even-mix payoffs, and writes them as YAML or JSON.
- **Tournaments of repeated play (roadmap T2-GAME-THEORY, ADR-068).** A game in `games:` can be a `tournament:` that plays a symmetric game of two strategies round after round between built-in strategies (`always_cooperate`, `always_defect`, `tit_for_tat`, `suspicious_tit_for_tat`, `tit_for_two_tats`, `grim_trigger`, `win_stay_lose_shift`, `generous_tit_for_tat` with `forgive`, `random` with `cooperate`), each against every other and, with `self_play`, against itself. A match lasts `rounds`, or goes on after each round with the chance `continuation`; `noise` flips each move. Each match is a joint Markov chain of at most nine states, stepped or solved, so the results are exact expected values with no seed, and a tornado or a sweep over `noise` or `continuation` is smooth; any of these numbers, and a strategy's parameter, can be a formula. Results are scalars: `<t>.score.<p>`, `.rank.<p>`, `.cooperation.<p>`, `.match.<a>.<b>` and `.stable.<p>` (collectively stable: no player does better against it than it does against itself). `forge game` prints the ranking, the match table and the stable players. kinship-protocol's tournament gives grim 2.596, tft 2.44825, ad 2.208, ac 2.1, random 1.90875 (it typed in 2.622, 2.445, 2.212, 2.112 and 1.9, half of a table that cannot be right); AlwaysCooperate overtakes AlwaysDefect at a cost of 0.108, not 0.1. The nine strategies are checked against the Python axelrod library 4.14.0: every pair, with noise, over fixed rounds and with a continuation, is within 2.4 standard errors of its average over seeded runs. With noise 0.05, TitForTwoTats wins and TitForTat falls from first to third.
- **`forge_game`, the 21st MCP tool, and `game` in forge-wasm.** The same arguments as `forge game` (`game`, `scenario`), each report marked `kind: table` or `kind: tournament`.
- **Seven game examples (`examples/games`, `forge examples`):** kinship-protocol's stag hunt, chicken and Axelrod tournament, with the flags it wrote by hand now read from the games and its stored results reproduced (the tournament's within 0.026, explained); the inspection game, where a tornado shows a harsher penalty lowering the audit rate and not the cheating; a tournament with noise; the battle of the sexes; and a sweep of the continuation at which GrimTrigger becomes stable, (T - c - R) / (T - P). Each number is asserted in an inline test against nashpy, axelrod or a hand calculation.
- **The table, scalar and array readers are asserted in full (roadmap T1-COVERAGE-GATE).** `parser/variables.rs` and `parser/arrays.rs` have tests for each refusal with its exact text: a period column that is not one, a rich column whose values or `format:` do not fit, a column that is neither a list nor a formula, a scalar whose `value:`, `formula:`, `format:` or keys are wrong, a date scalar with a unit or a number format, each rule a date breaks, and an empty cell in a column that is not numbers. The tests that matched a column on `match ... _ => panic!` now compare the whole `ColumnValue`. No input could reach the "unsupported array type" error, the "invalid number format" error or the second parse of a checked date, so they are gone.
- **The date rewriter, the in-place YAML writer and the parser's schema errors are asserted in full (roadmap T1-COVERAGE-GATE).** `excel/workbook_refs/dates/rewrite.rs` (what a date in an exported formula becomes, and each reason an export refuses one), `writer/in_place.rs` (what `calculate` and `upgrade` write into a file you typed, and the checks that read it back) and `parser/schema_errors.rs`, `schema.rs` and `model.rs` (what is said about a model that does not fit its format) each have inline tests that assert the exact formula, text or reason, and are at 100% of lines and regions in a run of the tests that use them. The checks that read an edited file back moved to `writer/in_place/verify.rs`, which keeps both files under 1,500 lines. Code that no input could reach is gone: the check that a converted file has as many scenarios as the original (its documents are already equal by then), the wording for a text reference read as a number that could only be a call or an `&`, and the errors for a schema that does not load, which now take the schema's text as an argument so a test can give a broken one.
- **The Excel importer is split by what it does and asserted in full (roadmap T1-COVERAGE-GATE).** `src/excel/importer.rs` was 1,479 lines with no room for its tests; it is now `importer/mod.rs` (the workbook's layout and the public API), `sheet.rs` (a sheet's cells, formulas and number formats), `scalars.rs` (the Name / Value sheets) and `table.rs` (table sheets). New tests build workbooks with `rust_xlsxwriter` for each case the importer handles: a column of one number format, of two, or of a format for text; a date format on a number; a header that is a number; a sheet with only a header; a column without a header, and an empty one; text that starts with a date; numbers shown as dates by formulas that differ, and a column whose later rows have no formula (both imported as values, with the reason); numbers beside longer formulas; a boolean scalar; an older workbook's formula as text; a formula Forge cannot read; a date scalar in the model and in an included file; a sheet named like an included file's that is not one; and the date columns of an included table. All four files are at 100% of lines, functions and regions. Code that could not fail no longer has a branch for it (`convert_to_column_value` gives a column of empty cells for an empty column rather than an error no caller could get); `cells_of` and `imported_format` take an iterator object and a slice, so the coverage run counts one copy of each and not one per caller.
- **`forge audit` is asserted in full (roadmap T1-COVERAGE-GATE).** The command that prints the audit trail had no test of its own; 19 tests now cover what it prints (the formula, the calculated value or date, a stored value that matches or is stale, a constant formula, a repeated branch, a column's rows and empty cells), the NPV and IRR warnings about empty cells, a model that does not calculate, names that resolve nowhere (an unknown include, a missing column of an included table), the depth limit of 30, and the error that lists what the model has. `Scope::column_values` indexes the table it is given, which the caller has checked.
- **`forge import` is tested in every mode (roadmap T1-COVERAGE-GATE).** Tests cover its verbose, split, multi-document and text forms, each place it cannot write, each kind of value it writes (booleans, empty cells, dates, formats), and when an included file already there holds other values. Two small changes came with them. A workbook with a scalar and a scalar group of the same name (`a` and `a.x` on the Scalars sheet) is refused with a message ("'a' is both a scalar and a scalar group"); before, `a.x` was dropped without a word. And the check that a table and a scalar group do not share a name runs once, when the workbook is read, so every form of the import gives the same answer.
- **More of `calculate`, `validate`, `variance` and `Rounded` is asserted (roadmap T1-COVERAGE-GATE).** New inline tests cover what `calculate` and `validate` print for an empty cell, a unit warning, a scenario, a batch and a result already stored; the terminal, Excel (read back with calamine) and YAML reports of `forge variance`, the lines it does not compare and each status word; and every kind of value that `Rounded` passes through to a serializer. `print_table_results` no longer has a branch for a column that is missing after a calculation, which cannot happen.
- **No test is ignored any more (roadmap T1-COVERAGE-GATE).** `round_trip_corpus` needed an environment variable and was skipped everywhere; it is now `round_trip_examples`, which exports and imports every model in `examples/` and asserts the numbers come back (`monte-carlo.yaml`, whose formulas are draws, is asserted to be refused as it is). The 5,000-row `SUMIFS` test was skipped in debug builds; it now runs in every build and asserts its result (247,500), and holds the one-second time of ADR-058 in a release build only, as the 16,000-row tests do. The budget for ignored tests in `validation/repo` falls from 2 to 0.
- **`forge upgrade`, `forge watch` and the API server are tested with nothing compiled out (roadmap T1-COVERAGE-GATE).** `watch` and the server's shutdown were stubbed out of the coverage run, which the rules forbid; both stubs, and the `cfg_attr(coverage, allow(...))` that went with them, are gone, so the budgets for coverage-only code and for lint `allow`s in `validation/repo` fall to 0 and 37. Watch mode is now `src/cli/commands/watch.rs`: what starts the watcher is a parameter, so tests feed it events (a change to the model, a stray `.txt`, a watcher error, the end of the stream) and read what it prints, and one test watches a real directory. The server takes its shutdown future as a parameter: a test serves on a free port, answers `/health`, and stops it; another sends the process SIGINT and SIGTERM. `forge upgrade` (16 tests: the 5.0.0 split, each short-form step, includes and their loops, a failing backup, a dry run) writes the backup and the file through one function, so a backup that cannot be made says "Failed to back up and write" and leaves the file alone. The three files are at 100% of lines, functions and regions (watch.rs one region short); the CI floors rise to 95.1 / 91.8 / 94.9 (lines, functions, regions), from 93.1 / 89.2 / 91.9. Two small behaviour changes: watch mode's relevance check treats any `.yaml`/`.yml` event path alike, and `forge watch` on a file it cannot read says "File not found".
- **`forge update` is tested, with no coverage exception (roadmap T1-COVERAGE-GATE).** The command was compiled out of the coverage run (a stub stood in for it, citing ADR-006), which the rules forbid. It now takes the programs it runs (`curl`, `tar`), the platform, the binary it replaces and its download directory as arguments, and 36 inline tests drive it with a shell script standing in for `curl`: a newer release installed with the old binary kept as `.bak`, an answer of no, `--check`, a release with no checksums, a checksum mismatch, a failing or missing `tar`, an archive without the binary, and each error the update can report. The result: `cli/commands/update.rs` is at 100% of lines, functions and regions, and the budget for code compiled only for or without coverage in `validation/repo` falls from 5 to 3. Behaviour changes in two small ways: the new binary is written with mode 755 where it is created (it was copied, then its mode set), and a system that cannot name the running binary is refused before anything is downloaded.
- **MCP and the REST API give the examples' numbers (roadmap T1-INTERFACE-PARITY).** The headline numbers of `examples/bagel` were asserted through the command line only; an agent building a model through MCP, a main use, had only small inline models and the one-command files. Every one of the 20 MCP tools now has an inline test that runs a bagel model by file path and as inline content (`content` and `includes`), and asserts the numbers `bagel_example` asserts: the year's profit 786.3203617, the flour shock -16943.271075 (a scenario that overrides a value in the included `costs.yaml`), the tornado's ten outputs, break-even at 15.9666 and 24.2687 hours for 60,000, the weighted expected value 621.641286, the variance of costs judged as costs, 18.3541 a dozen for an 80% chance of profit, the simulation's threshold probabilities and rank correlations, the pop-up's 61,500, the options' 64604.6835 and 279.7243, the bootstrap against numpy and the 3/11 chance of roadwork. The examples built since are in too: the takeover's 224.5079 (`calculate`), its weighted 139.4853 (`scenarios`) and the free cash flow of the included target at which it creates nothing, 51.40 (`break-even` on an `@target...` input), and the vineyard's 10,000 correlated seasons (`simulate`). The three discovery tools run no model, so they are checked against the models that use them (the schema the tool serves accepts bagel, the function list has the functions it calls, the starter example it serves calculates). Each of the five REST endpoints has an in-process test through `build_router` on bagel (`bagel_over_http` in `src/api/server.rs`), and `docs/FEATURES.md` has a request and a response for each. One difference between the doors was found and fixed (below).
- **A scenario without a probability sits beside the weighted ones (roadmap T1-UNWEIGHTED-SCENARIOS, ADR-067).** `forge scenarios` refused a file if any scenario had no probability, though `forge compare`, `calculate --scenario` and `simulate --scenario` use such a scenario, so a deal's payment structures (choices, not chances) could not sit beside its risk cases. It now weighs the scenarios that have a probability, leaves out the rest and names them: a line in its output with the `forge compare` command that shows them, and `unweighted` in its JSON, its `-o` file, the MCP tool and Studio. The probabilities it weighs must still sum to 1, and the error names the scenarios left out, so a forgotten probability shows itself; with none to weigh, or `--scenario` naming one left out, it says so and points to `compare`. Studio's Analyze tab gives Forge's reason when it cannot weigh a model's scenarios, where it said the model had none. `examples/acquisition` compares paying all in cash, all in shares and 60/40: the same 224.51 created, and year 3 accretive (+1.3%) only in cash, with leverage at 2.60, past the agencies' 2.5. Checked against the example's Python.
- **`forge tornado`, `goal-seek`, `break-even` and `sensitivity` vary an input of an included file (roadmap T1-VARY-INCLUDED).** Found building `examples/acquisition`: `--vary @target.company.free_cash_flow_next_year` was "not found" in all four, though a scenario overrides the same name and `forge simulate` draws one. The name is written as a scenario writes it, `@alias.name`, in full or bare inside the included file, and through a file that file includes; the included file is calculated with each value, and a date there is refused as one in the model is. An `_includes` entry that is not there is an error that lists the model's entries. In the acquisition example, Quillon's free cash flow can fall to 51.40 a year from 62 before the deal creates nothing. Tests beside each command check every value against the plain model with that input.
- **`examples/acquisition`: a takeover, from the board's model to year one (roadmap T1-MA-EXAMPLE).** Project Kittiwake (fictional): Valdane Instruments bids 31.20 a share for Quillon Sensors, a 30% premium, 60% in borrowed cash and 40% in new shares; Quillon and Valdane are included files. `deal.yaml` gives the value the deal creates (224.51, the synergies covering the premium 1.68 times, 91% of their worth after year 5), earnings per share year by year (12.0% dilutive in year 1, accretive from year 4, neutral in year 1 as the press release counts it), four weighted scenarios, a tornado in which the discount rate and terminal growth move the value more than any synergy, the walk-away price (35.60), the synergies or the cash needed for earnings a share to hold in year 3, and the banker's table of premium against synergies. `deal_risk.yaml` simulates 10,000 futures in which every synergy leans short (mean 147.13 against 224.51 at plan), an earn-out that moves Quillon's growth risk to its sellers, and the premium that creates value in three futures of four (34.2%). A rival bidder (`decision-tree`), Quillon's next platform (`real-options`), 24 comparable premiums (`bootstrap`), a diligence red flag (`bayesian`) and the deal a year after closing (`variance`: value created halves, and most of the loss is Quillon's own growth, not the synergies) complete it. The numbers were written again in Python from the description and are asserted beside each command (`acquisition_example`). Forge Studio opens it as an example set, and forge-wasm compares its calculation with the native one. What it made hard is in the roadmap: T1-VARY-INCLUDED, T1-SEEK-UNUSED-FORMULA and T1-UNWEIGHTED-SCENARIOS.
- **`examples/vineyard`: a season when the harvest and the price move together (roadmap T1-EXAMPLE-CORRELATION).** Les Trois Pentes (fictional) sells its grapes to its region's wineries; a big regional crop sells cheap. `vineyard.yaml` is a normal year (72,140 profit, break-even at 1,593.81 a tonne) with four scenarios and a tornado; `vineyard_risk.yaml` draws the crop (PERT), the price (lognormal) and a spring frost (`MC.Discrete`), with the crop and the price correlated at -0.7; `vineyard_independent.yaml` is the same file with the correlation at 0. Over 10,000 seasons the correlation cuts the chance of a loss from 33.4% to 25.6% and the worst 5% from -111,209 to -79,829, and costs 8,766 of the mean: the vineyard never sells a big crop at a high price. It is the first example with `correlations:`. numpy and scipy checked Forge's draws (their rank correlation -0.690 against the copula's -0.683, each input's distribution at five quantiles, one frost in ten), recalculated every season from them, and ran 2,000,000 seasons of their own; Forge agrees within four standard errors, with and without the correlation and with both sampling methods. Tests in `src/monte_carlo/correlation.rs` (`vineyard_example`) and beside `scenarios`, `tornado` and `goal-seek`. Forge Studio opens it, and forge-wasm compares its calculation and its simulation with the native ones.
- **`examples/fund`: a venture fund's cash flows on their dates (roadmap T1-EXAMPLE-DATES).** Corvane Seed Fund I (fictional) invests 30,000,000 in eight companies and sells them years later, on dates set with `EDATE`; it calls its fee each 31 March (`EOMONTH`) from a fee table read with `XLOOKUP`, and the managers take 20% carry from the last exit. The investors' ledger gives the return on the companies (15.68% by `XIRR`), the investors' own after fees and carry (10.83%), and their flows' value at 12% (`XNPV`, -1,599,342.07). Four scenarios (a year's delay costs 1.8 points and 3.0 million), a tornado, and a goal seek: exits 1.2324 times the plan give the investors 15%. Python with scipy, written from the README, agrees on every return to 1e-9 and every value to the cent; LibreOffice recalculates the exported workbook to Forge's digits. Gnumeric 1.12 has no `XLOOKUP` or `LET`, so the 26 dated flows are typed into a new validation case, `edge_fund_cash_flows.yaml` (5 cases, 2,156 in all), which it judges. Building it found two items for the roadmap: `MAX` of a date column is a number on which a date format is refused (T1-DATE-OF-MAX), and Microsoft documents `#NUM!` for a date before the first in `XNPV` and `XIRR`, where Forge and LibreOffice calculate (T1-EXCEL-XNPV-ORDER). Forge Studio opens it, and forge-wasm compares its calculation with the native one.

### Changed
- **Forge Studio downloads 679 KB less: Forge reads its model schemas itself (roadmap T1-ONE-VALIDATOR, ADR-069).** The `jsonschema` crate was 684 KB of the browser module (measured on 2026-11-19, 1,887,038 bytes gzipped), and it could not be left out: without it, misspelt keys, a table column that is not a list, a date where none can be and a misspelt scenario probability would pass in the browser and fail on the command line. A small reader of the 18 JSON Schema keywords the seven schema files use (`src/parser/schema_reader.rs`, checking in `schema_check.rs`) now checks every model on the command line, in the MCP server, in the REST API and in the browser, reading the same files in `schema/`. The patterns those files use are matched by a matcher of the reader's own (`src/parser/schema_pattern.rs`), because the `regex` crate alone was 277 KB of the module and nothing else in the browser calls it. The module is 1,261,203 bytes gzipped, against 1,939,940 on main with the games, 678,737 bytes (35%) less; the size budget in CI falls from 2,000,000 to 1,362,000. Models are accepted and refused as before, and with the same lines, word for word and in the same order, except four kinds of line that were `jsonschema`'s own words and are now Forge's. That was checked on 78,838 models, 44,473 of them refused by main: every example as each of the seven formats, and bad models made from each one. Every model a test reads is also checked by `jsonschema`, now only a dev-dependency, and the two must agree. The changed lines are `'case' must be a date (YYYY-MM-DD), not the text "text"` (was `value does not match "^[0-9]{4}-[0-9]{2}-[0-9]{2}$"`, 3,241 lines), `'cash.year.start' must be a month (YYYY-MM) or a day (YYYY-MM-DD)` (54), `'monte_carlo.correlations[0].variables' has more than 2 entries` (was `value has more than 2 items`, 8) and `'games.axelrod.tournament.players' needs at least 2 entries` (was `value has less than 2 properties`, 4). The browser comparison in CI gains 14 refused models, each refused with the command line's message. 53 crates leave the browser build (`jsonschema`, `referencing`, `fancy-regex`, `fluent-uri`, `ahash`, `getrandom` 0.3, `idna` and ICU among them), and with them the size settings #296 gave them.
- **Forge Studio downloads 87 KB less: the JSON Schema crates are built for size.** The browser module was 1,973,854 bytes gzipped against a budget of 2,000,000, so one dependency bump (`jsonschema` 0.61, +57 KB) was enough to fail CI. The schema check runs once for a model that is read and never in a loop, so its crates (`jsonschema`, `jsonschema-regex`, `jsonschema-value`, `referencing`, `fancy-regex`, `fluent-uri`, `fraction`) are now built with `opt-level = "z"` in the `wasm` profile, and the calculator stays at `"s"`. The module is 1,887,038 bytes gzipped, 113 KB under the budget, and as fast: simulations and seeks took 0.97 of the time and all cases 0.98, over five interleaved runs of each build (the noise between runs of one build is about 5%); every WebAssembly answer still equals the native one. The regex, Excel and zip crates at `"z"` saved 50 KB more and read 3 to 4% slower, so they are left out. Nothing changes for the command line or the MCP server.
- **The coverage floors in CI rise to 95.6% lines, 92.6% functions and 94.6% regions (roadmap T1-COVERAGE-GATE).** From 95.1, 91.8 and 94.1: CI's run on main after the tests of `forge watch`, `forge upgrade` and `forge serve` measured 95.69%, 92.68% and 94.64%. Floors are set from CI's number, not a local run, which reads about a point higher on regions; they go on rising to 100.
- **The round-trip test covers every example, and the 5,000-row `SUMIFS` test holds its time in every build.** `round_trip_examples` read only the 11 models at the top of `examples/`; `round_trip_corpus` walks the subfolders too, 48 models: 39 come back from Excel with no difference, and the 9 that do not calculate on their own are named and each draws from an `MC.` distribution. The 5,000-row `SUMIFS` test checked its time in a release build only; it is now timed against a plain nested loop doing the same 25 million comparisons in the same process (about 7 times the loop in debug and release alike, limit 100 times), because a fixed limit cannot hold in debug, release and the coverage run (12 s).
- **The check that counts ways round the coverage rule finds `coverage` in any `cfg`, `cfg_attr` or `cfg!` (roadmap T1-NO-SKIPPING).** It matched only `cfg(coverage)` and `cfg(not(coverage))`, so `all(not(coverage), ...)` and `any(not(coverage), test)` were compiled out of the coverage run without being counted: that is how `forge watch` stayed out of the report. The budget for it is 0 and the code now found is none. Also tested: `BinomialTree::early_exercise_boundary` (values from an independent Python calculation, the same Cox-Ross-Rubinstein recursion) and the MCP tools' answer to a call with no model.
- **CI restores compiled dependencies instead of building them again in every job.** One push built Forge about a dozen times from scratch: test, lint, the oldest Rust, two WebAssembly builds, the release build, coverage and the two validation suites, about 25 runner-minutes of compiling. The cache had been turned off with the note "proc-macro issues". `Swatinem/rust-cache` is in those jobs now: it keys on the toolchain and `Cargo.lock`, caches the dependencies and not Forge's own crates, so coverage and clippy still compile Forge itself; and only runs on `main` save a cache, which pull requests restore. `wasm-bindgen-cli` and `cargo-audit`, which were built from source on every run, are restored from the same cache, so `cargo install` finds them and does nothing (0.07 s here, against 1.1 minutes for `wasm-bindgen-cli`). The release workflow is unchanged and still builds from nothing.
- **The Validation workflow installs R without its recommended packages: 20 packages, not 866.** The R job's install took 155 minutes on 2026-11-18, all of it apt downloading 849 MB: `r-base` brings R's recommended packages, and they bring GDAL, a speech recogniser and a JavaScript runtime, which the validators never load. It is now `r-base-core` and `r-base-dev` (the compilers the CRAN packages are built with), and the CRAN packages build four at a time; the install takes under two minutes. The Gnumeric job installs Gnumeric and LibreOffice the same way: Gnumeric is 7 packages, not 91, and the suite passes all 2,150 cases with it, LibreOffice 26.2 included. The validators load `jsonlite`, `boot`, `mvtnorm`, `mc2d`, `derivmkts`, `data.tree` and `bnlearn`, and the suite is unchanged.

### Fixed
- **The printed two-input table of `forge sensitivity` takes an input of an included file.** `--vary2 @target.company.free_cash_flow_next_year` said "Variable ... not found", though `--format json` and the one-input table took the same name (T1-VARY-INCLUDED): the printed matrix checked the name again against the model's own scalars only. That check is gone; the name is found once, as for the other inputs. The test (`the_printed_matrix_takes_an_included_input_too`) is in the same commit as the fix.
- **A value with no output in `forge sensitivity`'s one-input table shows `ERR`, and its reason is under the table.** The whole error was printed in the output column, several lines long, and the column was as wide as its longest line (190 characters for a division by zero), so the table no longer lined up. The cell now shows `ERR`, as the two-input matrix does, and each failed value's reason follows the table (`ERR s.x = 1.0000: ...`). The JSON is unchanged.
- **A scenario override that is not a day names its place as the other errors do.** `up: {rate: "2026-02-30"}` said "'Scenario 'up': 'rate'' is not a date", with the quotes doubled; it now says "'scenarios.up.rate' is not a date", as the schema's checks name the same place.
- **The repository checks build the binary they run, so they cannot test an old one.** `cargo test -p mollendorff-forge-repo` ran whatever `target/debug/forge` held; after a checkout of newer code without `cargo build`, `tables_for_example_files_match` failed with "expected ident at line 1 column 2", because a binary from before 29b3729 wrote YAML into `forge real-options -o results.json`, though the code was right. The checks now run `cargo build --bin forge` once before the first command (the pre-commit hook and the Makefile did so already; CI names its release binary with `FORGE_BIN`, which is unchanged). A test fails if the binary is older than any file in `src/`; the doc table check fails on the old binary and passes once it is rebuilt.
- **`forge serve` logs where it listens, and whether it asks for a token (roadmap T1-COVERAGE-GATE).** With no `RUST_LOG` it printed nothing at all, not even "Forge API Server starting on ...", the notice that no token is set, or the folder it is limited to: its default log setting named `forge`, and the program's log messages come from `mollendorff_forge`. It now logs those lines by default, and still never the token. Found by measuring coverage: the lines that build the message were never run, because the log level that would have run them was off.
- **`MAX`, `MIN`, `LARGE`, `SMALL`, `MAXIFS` and `MINIFS` of dates give a date (roadmap T1-DATE-OF-MAX, ADR-060 addendum).** `=MAX(deals.exit_date)` was the day number 47369, and `format: "d mmm yyyy"` on it was refused as "a date format, and the value is a number", though Excel shows 8 Sep 2029 for the same formula. It is a date now when every number the function chooses from is a date: `MAX(d, DATE(2026, 6, 1))`, `LARGE(t.d, 2)`, `MINIFS(t.d, t.kind, "exit")`; with a plain number among them, or over no dates, it stays a number. In `examples/fund`, `last_exit` has its format and shows 8 Sep 2029 in `forge calculate` and as a date cell in the workbook. A result can change: a text function of such a value reads the date, not the number (`=LEFT(MAX(d), 4)` is `"2029"`, was `"4736"`; `MAX(d) & ""` is `2029-09-08`), and `ISNUMBER` of it is FALSE. Arithmetic and comparisons give what they gave. Tests beside each function, in the export's reading of a result (`rewrite.rs`) and for the fund (`the_funds_last_exit_is_a_date`) fail on the commit before.
- **`XNPV` gives `#NUM!` when a date comes before the first (roadmap T1-EXCEL-XNPV-ORDER).** Forge calculated it anyway (26.80 for -100, -50 and 200 on 2021-01-01, 2020-01-01 and 2022-01-01); Excel gives `#NUM!` (`ERROR.TYPE` 6), checked in Excel for iOS on 2026-11-19. Microsoft's documentation says the same of `XIRR`, but Excel calculates it (0.23587 for the same flows), as Forge does, so `XIRR` is unchanged. A result can change: a model whose dates are not in order after its first now shows the error for `XNPV`; put the earliest date first. The XNPV and XIRR code moved to `financial/dated.rs` to keep `financial.rs` under 1,500 lines. Tests in that file fail on the commit before; two cases in `edge_excel_checks.yaml` hold Excel's answers (2,162 validation cases now).
- **An included file that includes another file works as inline content (roadmap T1-INTERFACE-PARITY).** `forge_simulate` on `examples/bagel/bagel_simulate.yaml` sent as `content` failed with "Included file not found: .../costs.yaml", though the same model by path simulates: it includes `costs_risk.yaml`, which includes `costs.yaml`, and only the files the model itself includes were written to the temporary folder. The `includes` map now also holds the files an included file includes, under their own `as` names (`{"costs": ..., "base": ...}`), written relative to the file that names them; an include with no content in the map is named in the error, one namespace for two different files is refused, and a file named twice is written once. The same holds for `content` on the REST API. Inline and by path, the simulation gives the same threshold probabilities and rank correlations. Tests in `src/inline_model.rs` (`a_file_an_included_file_includes_*`, `a_nested_include_*`) fail on the commit before; `docs/MCP.md` (Inline Includes) describes it.
- **`MC.Discrete` can be used (roadmap T1-DISCRETE).** The function list, `docs/FEATURES.md` and `forge simulate --help` named it, but a model with it failed with "Unknown distribution type: Discrete". It takes two array constants (ADR-064), the values and their probabilities, each a row or a column: `MC.Discrete({0, 0.3}, {0.9, 0.1})` is 0 nine times in ten and 0.3 the tenth. The probabilities must add to 1, the two arrays must be as long, and anything else written is refused with the form to use. `examples/vineyard` draws a spring frost with it. Tests in `src/monte_carlo/distributions.rs` (`discrete_*`); they fail on the commit before.
- **Correlations that cannot hold together are refused naming the inputs.** The message named a cell of a matrix the model does not show, "Correlation matrix is not positive definite (element [2,2])"; it now says "the correlations of a, b and c cannot all hold at once", which is what a with b 0.9, b with c 0.9 and a with c -0.9 means, and how to fix it. A coefficient of exactly 1 or -1 is refused the same way, as before. Tests in `src/monte_carlo/correlation.rs`.
- **`forge simulate --seek` is not stopped by a formula its output does not use (roadmap T1-SEEK-UNUSED-FORMULA).** `--seek "P(valuation.value_created > 0) = 0.75" --vary offer.premium --min 0` failed on `valuation.synergy_cover: Division by zero`, a ratio over the premium that the value does not read; break-even, goal-seek, sensitivity and tornado had been given the same fix. Each of the seek's simulations now calculates every formula but fails only for one its output uses (`ArrayCalculator::calculate_outputs`, a table column included); `forge simulate` itself still reports a failure anywhere. The acquisition example's seek starts at a premium of 0, and gives the same answer from 0 as from 0.1.

- **`ROUND(x, -309)` and below gives 0, not an error (found by checking the roadmap's list of differences from Gnumeric).** From 10^309 the rounding unit is not a number a computer holds, so `ROUND(12345.6, -400)` said it had no result; Gnumeric and LibreOffice give 0, as does Forge now, and so does `ROUNDDOWN`. `ROUNDUP` of a number there still has no result, since the answer is a whole unit no double holds. **A result can change:** a model that relied on the error now gets 0.

- **`HOUR`, `MINUTE` and `SECOND` of a number past 9999-12-31 are `#NUM!` (found by checking the roadmap's list of differences from Gnumeric, in Excel for iOS).** `HOUR(2958466.5)` was 12 and `HOUR(1E+20)` was 0; Excel gives `#NUM!` for both, and for `MINUTE` and `SECOND` of `1E+20` and `HOUR(1E+10)`, while `HOUR(2958465.5)`, noon on the last day, is 12. **A result can change:** a model that read a time from a serial that large now gets the error.

- **The two 16,000-row timing tests (`SUMIF`, `INDEX/MATCH`) compare with a plain search of the column on the same machine, not with a fixed time.** The `SUMIF` limit was 2 s and a CI runner took 2.09 s and 2.19 s, failing the "README commands and timings" step on `main` twice (2026-11-18); a longer fixed time would hardly tell that runner from the copies of a column the test guards against (about 5 s there). Now the limit is 24 times (`SUMIF`) and 10 times (`INDEX/MATCH`) the time of 16,000 searches of 16,000 whole numbers, between what the search takes (15 and 4 times) and what the copies took (35 and 29 times). No change to Forge itself.

- **The Validation workflow's installs stop after 180 minutes, not 45.** The 45 minutes of rc.29 failed the R job on `main` (2026-11-18): the install of R and its packages takes 3 minutes on one run and took 155 on another the same morning, which passed. The limit is now above what has been seen, and still stops a hung install well before GitHub's six hours.

## [10.0.0-rc.29] - 2026-11-18

A sum near zero is 0, as in Excel. **A result can change:** `=0.1 + 0.2 - 0.3` was 5.55E-17 and is now 0, and so is a `SUM` that cancels, and everything calculated from them (a balance check written as its own cell now passes, as it does in Excel). Excel's rule was measured on 69 formulas in Excel for iPhone: the result of a formula's last `+` or `-`, and the last addition of `SUM`, is 0 when it is less than 8 units in the last place of the larger operand, and not inside parentheses around the whole formula, another operation or a function (ADR-066). A formula that wants the noise writes it in parentheses, as in Excel. `forge break-even`, `goal-seek`, `sensitivity` and `tornado` are no longer stopped by a formula their output does not use, ADR-065's comparisons are checked in Excel (all 13 agree), and the Validation installs stop after 45 minutes. A wrong answer fixed, so by docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-12-02. One difference from Excel is written down, not changed: Excel cuts a number typed in a formula to 15 significant digits (roadmap T1-EXCEL-LITERAL-DIGITS).

### Changed
- **The Validation workflow's installs stop after 45 minutes.** Installing Gnumeric, LibreOffice and R takes a few minutes as a rule; on 2026-11-18 the Ubuntu mirror was slow, two installs took 27 minutes and more, and nothing would have stopped one that hung before GitHub's six hours. A hang now fails the job within the hour, on the install step.
- **ADR-065's comparisons are checked in Excel (roadmap T1-EXCEL-EQUALITY).** They were taken from Microsoft's documentation. In the Excel app for iPhone (2026-11-18), Excel gives Forge's answer to all 13 formulas of the ADR, among them `1E15 + 1 = 1E15` (TRUE, where Gnumeric and LibreOffice give FALSE) and `XLOOKUP(0.1 + 0.2, ...)` over a range of 0.3s (#N/A, where LibreOffice finds 0.3). No result changes. The same sheet gave `0.1 + 0.2 - 0.3` and `1E15 + 0.2 - 1E15` as 0, where Forge gives 5.55E-17 and 0.25: Excel sets a final subtraction near zero to zero. That is now roadmap T1-EXCEL-SUBTRACTION, and VALIDATION.md and docs/STABILITY.md say so. ADR-065, `validation/gnumeric/tests/edge/edge_equality.yaml` and VALIDATION.md give Excel's answers.

### Fixed
- **A sum near zero is 0, as in Excel (ADR-066, roadmap T1-EXCEL-SUBTRACTION).** `=0.1 + 0.2 - 0.3` was 5.55E-17 and `=1E15 + 0.2 - 1E15` 0.25, where Excel gives 0 to both; a balance check written as its own cell, `difference: =assets - liabilities - equity` read by `=IF(difference = 0, ...)`, failed in Forge where it passes in Excel, and so did a `SUM` of debits and credits that cancel. Excel's rule was measured in the Excel app for iPhone on 69 formulas (2026-11-18), and Forge follows it: the result of a formula's last `+` or `-` is 0 when it is less than 8 units in the last place of the larger operand, which only numbers that nearly cancel can be, and so is the last addition of `SUM`, wherever it is. Not inside parentheses around the whole formula, another operation or a function: `=(0.1 + 0.2 - 0.3)` and `=ABS(0.1 + 0.2 - 0.3)` are 5.55E-17 in both. `1E15 + 1 - 1E15` is 1 (8 units) and `1 + 1E-15 - 1` 0 (5 units), as in Excel; `SUMPRODUCT`, `SUMIF` and the comparisons of ADR-065 are unchanged. Each row of a row formula is a cell, as in Excel. A wrong answer fixed: by docs/STABILITY.md the two weeks before a stable release start again from the release that carries it. 68 of the 69 formulas, with Excel's answers, are tests in `src/core/array_calculator/mod.rs` (`final_sum`), which fail on the commit before (the 69th is about a typed number, below), and 13 are cases of `validation/gnumeric/tests/edge/edge_subtraction.yaml` (2,151 cases in all). A test of the in-place writer that showed the noise of `(a + b) - 418.33` now writes it in parentheses, as Excel needs too. Found by the same sheets: Excel cuts a number typed in a formula to 15 significant digits, and Forge does not (roadmap T1-EXCEL-LITERAL-DIGITS).
- **`forge break-even`, `goal-seek`, `sensitivity` and `tornado` are not stopped by a formula their output does not use.** Each moves an input and reads one output, but a formula anywhere in the model that failed at that value of the input failed the whole command, or, in the matrix of `sensitivity` with two inputs, left the cell empty (`ERR`). `forge break-even examples/realestate/realestate.yaml --output valuation.npv --vary deal.price` stopped on `returns.equity_irr` ("IRR needs at least one positive and one negative cash flow") at 1% of the price, where the search starts, though the value does not use the IRR; it needed `--min` and `--max`. It now finds 4,753,414.10 without them, as the Python of `realestate_example` gives. The output is calculated with every other cell, and is an answer only when it and everything it uses calculated: when it fails, or uses a failed formula, the command fails with the same report as before. Tests in `src/cli/commands/analysis/goal_seek.rs` (`realestate_break_even`), `src/tornado/engine.rs`, `src/cli/commands/analysis/sensitivity.rs` (`two_inputs`) and `src/core/array_calculator/mod.rs` (`one_scalar`); those of break-even and the tornado were run on the commit before and fail there.

## [10.0.0-rc.28] - 2026-11-18

Fixes from the evaluation of rc.27 (2026-11-15), and uncertainty that moves year by year. **Two changes can break a setup someone wrote:** `forge mcp` keeps file paths inside the folder it starts in unless given `--root` or `--any-path`, and a formula nested more than 128 levels is refused (split it into named values or columns). Eight wrong answers are fixed, among them comparisons that now follow Excel's rule (`0.1 + 0.2 = 0.3` and `0.1 + 0.2 > 0.3` were both TRUE; ADR-065), `VLOOKUP` and `HLOOKUP` reading their index, `PERCENTILE.EXC` at its lowest k reading the value before the first, and `forge export` leaving an uncertain input's cell empty. A table column can now be an uncertain input drawn for each row on its own, and `examples/realestate` values a building under uncertainty, with the flexibility to sell early. By docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-12-02. ADR-065's comparisons are from Microsoft's documentation and not yet checked in Excel (roadmap T1-EXCEL-EQUALITY).

### Changed
- **No `too_many_lines` allow is left in the main crate or `forge-wasm`: 14 functions of 131 to 572 lines are split by what they do (roadmap T1-NO-SKIPPING).** The five evaluator dispatch tables (financial, statistical, date arithmetic, `DATEDIF` and Forge's own functions) have one function per spreadsheet function, listed in one table with a line each; `is_excel_function` is a sorted list searched by bisection, with a test that it stays sorted and has no repeats; the two Excel formula translators are a sequence of named passes, and the two passes that were written twice are shared; `translate` in the workbook references, `write_call` in the date rewriter, `write_number` for `TEXT` and the `calculate` command are cut at their stages. Nothing was rewritten: each part is the code that was there. The Gnumeric `Cargo.toml` allow hid nothing, and the R suite's three long functions are split too.
- **No `approx_constant` allow is left (roadmap T1-NO-SKIPPING).** 18 allows, each over a test module, were switched on; 17 hid nothing, and the 3 that did were `0.7071` in the sine and cosine tests of `trig.rs`, which now say `FRAC_1_SQRT_2`, the number they meant.
- **No `cast_precision_loss` is allowed any more: a count or a whole number becomes a number through `precision::count`, `whole` and `unsigned` (roadmap T1-NO-SKIPPING).** The crate-wide allow in `Cargo.toml` and in `forge-wasm`, and 25 attributes (nine of them covered a whole file of the evaluator), hid about 100 places where a length, a place in an array, a day count or a random integer was turned into a number with `as f64`. The three functions in `core/precision.rs` give the number `as f64` gives, to the last bit, for every input (above 2^53 the nearest number, a tie to the even one), built from 32-bit halves that convert without loss, with a test at each edge. No result changed: `forge simulate` (both samplings, seeds, a scenario, a seek), `bootstrap`, `tornado`, `scenarios`, `decision-tree`, `real-options`, `bayesian` and `calculate` print the same bytes on the examples before and after, the Gnumeric suite gives the same result for all 2,138 cases, and the R suite the same for its 50 passing and 7 skipped tests. The two validation suites do not link Forge, so each keeps its own small conversion (`whole` in `validation/gnumeric`, `count` in `validation/r`), with tests.
- **`forge simulate`'s printing is a module of its own, `src/cli/commands/simulate/print.rs`.** `simulate.rs` would have passed 1,500 lines with the tests of the real-estate example; it is now a folder, the simulation in `mod.rs` and how the results are printed and written to a file in `print.rs`, each with its tests. Nothing it prints changed.
- **The formula evaluator has no cast that could truncate, lose a sign or wrap (roadmap T1-NO-SKIPPING).** One `#![allow]` covered the whole evaluator, and 18 more covered its files and functions: 104 casts. Each number Excel reads as a whole number (a row, a count, a month, a return type, a mode) is cut toward zero through a checked conversion, as Excel cuts it, and a number no integer of the type holds is the error Excel gives, where `as` saturated it to the largest integer in silence. The edges are tested function by function, and checked against Gnumeric 1.12.56 where it has the function. Messages name the number as it was written: `LARGE: k=-0.5 out of range`, not `k=0`. `t.col[-1]` is out of bounds, where it read the first value. An array index, `INDEX`, `CHOOSE`, `OFFSET`, `ADDRESS`, `XMATCH`'s modes, `WEEKDAY` and `WEEKNUM`'s return types, `YEARFRAC`'s basis, `TEXT`'s dates and `RANDBETWEEN` give the same results as before for every number they took. `DATEDIF` counts its months and days in exact floats. A comparison of 152 commands against the binary before shows the same output. `validation/repo/src/no_skipping.rs` counts 95 lint allows, from 114.
- **Outside the calculator, no cast that could truncate, lose a sign or wrap is allowed (roadmap T1-NO-SKIPPING).** 37 allows hid 44 casts in the simulation, bootstrap, real options, tornado, the Excel export and import, the command line and MCP. A float becomes an integer through a checked conversion (`num_traits::ToPrimitive`), and each edge is decided and tested where `as` saturated in silence. A percentile below 0 or above 100 reads the smallest or largest value and a NaN the smallest, as before. `forge sensitivity` refuses a range with more steps than can be counted, where it tried to allocate them. Excel rows and columns are counted as Excel addresses them (`u32`, `u16`), so the writer's own limits refuse a cell past the sheet, where a column past 65,535 wrapped to the first. A binomial tree has `u16` steps: `binomial_steps` above 65,535 is refused when the model is read. Its work grows with the square of the steps, and the exponents and the time step are now exact conversions. MCP takes `iterations` as a count this machine can hold. A comparison of 152 commands against the binary before shows the same numbers. `validation/repo/src/no_skipping.rs` counts 118 lint allows, from 155.
- **No `float_cmp` is allowed any more: 64 allows of exact float comparison are gone (roadmap T1-NO-SKIPPING).** They hid 236 exact comparisons, 226 of them in tests. A test asserts an exact number with `assert_exact!`, which compares the bits, so a result off in its last digit, or `-0.0` for `0.0`, fails where `assert_eq!` let it pass; all 1,983 library tests pass with it. The ten exact comparisons in the engine are exact by design, as in Excel: `MODE` counts equal values, a variance line on budget has no variance, `DDB` and `VDB` find the first and last period, and the in-place writer keeps a number written as `16` or `16.0`. They now call `core::precision::same`, IEEE equality under a name, with a test against every edge (zeros, infinities, NaN, subnormals). No answer changes. `validation/repo/src/no_skipping.rs` counts 155 lint `allow` or `expect` attributes, from 213.
- **No test is outside the code it tests: the checks of the repository's own text are `validation/repo`, and the `tests/` folder is gone (roadmap T1-TESTS-INLINE, done).** The 8 files left in `tests/` and the Gnumeric suite's `doc_counts` checked what Forge says about itself: the conventions, the no-skipping ratchet, the counts in the docs, the examples in docs/EXAMPLES.md, the README's commands, the posts, docs/WORKFLOWS.md and the install script. Each is now a module of `validation/repo`: its code finds what the check reads, and its tests, inline, assert that the repository passes. The checks that run commands run the built binary as a reader types them, like the Gnumeric and R suites (ADR-057), because a crate that depends on Forge's library cannot pass the `cargo` lint group without allowing `multiple_crate_versions`. CI runs them on the release binary in a new Repository checks job, which the release jobs wait for; the pre-commit hook and `make test` build the binary and run them. The README check no longer skips `forge simulate --seek` in a debug build, and the Gnumeric count check is inline in its `runner.rs`. `tests/no_skipping.rs` is `validation/repo/src/no_skipping.rs`, and it counts 0 test files in `tests/` folders, from 9, and 5 places of coverage-only code, from 8.
- **The 17 test files in `tests/` that started the `forge` binary are inline, and call the command line in-process (roadmap T1-TESTS-INLINE).** A test runs `forge` with `cli::forge(args)`, which is `run_from` on buffers, and talks to the MCP server through `mcp::Session`, an in-memory connection to `serve_on` with a timeout on each answer. Each file's tests went to the command they check: `compare`, `report`, `simulate`, `variance`, `sensitivity`, `goal-seek`, `tornado` and the other analyses; tests of the whole command line, such as `agent_friction` and `--version`, went to `src/cli/run.rs`; the formula-depth tests to the calculator; the MCP folder limit to `src/mcp/mod.rs`. `forge functions | head` ending quietly is the one check only a real process can make, so it is now a step of CI's MCP Protocol Test job. The 75 tests are 74 library tests and that step, so there are 1,981 library tests, from 1,907. Most of the files ran nothing under coverage (`cfg(not(coverage))`), so `tests/no_skipping.rs` counts 8 places of coverage-only code, from 24, and 9 test files in `tests/` folders, from 26: the checks of the repository's text, which come next. The coverage floors in CI rise to 92.4% of lines, 88.5% of functions and 91.1% of regions.
- **`analysis.rs`, `excel_io.rs` and `prediction.rs` are folders with a module per command, to leave room for those tests.** They held several commands each, in 1,308 to 1,498 lines; every item moved as it was. `compare_core` moved to `compare.rs`, and `forge compare` reads the terminal's width from its console, as 4c meant it to. The property tests' saved failure cases (`properties.proptest-regressions`) move next to `src/lib.rs`, where proptest looks for them since the tests moved there; they were not re-run in between.
- **The command line runs in-process: each command writes to the console it is given, not straight to the terminal (roadmap T1-TESTS-INLINE).** `cli::run_from(args, console)` is `forge` from its arguments to its exit code. `main.rs` hands it the process's streams, and a test hands it buffers (`cli::console::capture`) and reads what a user would see. Commands write with `outln!` and `errln!` instead of `println!`, and the help, version and usage errors go through the same console in clap's colours. The command-line definitions moved from `src/main_args.rs` to `src/cli/args.rs`, with each command's flags in a struct of its own. Run against the binary before the change, 152 commands, each with and without colour, give the same output, messages, exit code and files. The exceptions are run-to-run noise (timings, and names printed in HashMap order) and these:
  - `forge schema v9` reports its error like every other command (`Error: Validation error: Unknown model format 'v9'. ...`) instead of a red `Error:` of its own.
  - When `forge examples NAME --run` fails, it gives the exit code as `1`, not `Some(1)`. It now runs the example in the same process instead of starting `forge` again.
  - A write that fails, such as on a full disk, fails the command with `Error:` and exit 1; `println!` panicked with exit 101.
  - The REST API's export and import no longer print the command line's progress on the server's output.
  - `forge update`'s question reads the answer through the console, without a panic if it cannot.
- **`main.rs` and `forge mcp` are measured by the coverage, which now runs the built program after the tests (`scripts/coverage.sh`, used by CI and `make coverage`).** It runs `forge --version` and an MCP session over stdin and stdout, which no in-process test can reach. Their coverage-only stubs are gone, and so is `run_api_server`'s: a configuration it refuses returns before the server's log starts, and a test runs that path. `tests/no_skipping.rs` counts 24 places of coverage-only code, from 31, and 213 lint allows, from 215. The coverage floors in CI rise to 91.9% of lines, 87.9% of functions and 90.5% of regions. Six command functions that had grown to over 100 lines are split by what they print, with no `too_many_lines` allowed.
- **The 19 test files in `tests/` that call the library are inline in the module they test (roadmap T1-TESTS-INLINE).** Each is a group in that module's `mod tests`: the array constants in the formula parser, the bagel and demo examples in `cli/commands/examples.rs`, the cached text and text numbers in the exporter's `cells.rs`, the column copies and scalar timings in the calculator, the row aggregates in `whole_column.rs`, empty cells, scalar dates and number formats in the parser, scenario forms in `scenarios/config.rs`, the function list in the registry, large numbers in the in-place writer, the import tests in the importer and `previous_rows.rs`, the real dates in `workbook_refs/dates/`, the property tests in `lib.rs`, and forge-wasm's cases in its `lib.rs`. The date kinds moved from `dates/mod.rs` to `dates/kinds.rs` to keep it under 1,500 lines. 26 files are left in `tests/` folders, from 45: the 17 that start the binary and the 9 that check the repository's text. The release-build and weekly workflows run the moved timing and property tests by their new names. The library tests are the same, 86 more of them inline.
- **No test module is left in a file of its own (roadmap T1-TESTS-INLINE).** The last 18 are inline in the file or module they test: the REST API's three, each engine's integration tests (Bayesian, bootstrap, decision trees, real options, scenarios, tornado, Monte Carlo) in the engine's `mod.rs`, `forge compare`'s and `forge report`'s in their files, the function registry's in `registry.rs`, the parser's two in `parser/mod.rs`, the what-if tests in `cli/commands/mod.rs` and the unknown-key tests in `lib.rs`, where all the configurations meet. The 1,798 library tests are the same before and after. The coverage floors in CI rise to 88.9% of lines, 85.4% of functions and 87.3% of regions, as the inline tests moved in.
- **The six files that passed 1,500 lines with their tests back are split by what they do, every test inline in the module it tests (roadmap T1-TESTS-INLINE).** The evaluator (`value.rs`, `operators.rs`), the calculator (`order.rs`, `names.rs`, `errors.rs`, `includes.rs`), the workbook references (`workbook_refs/reverse.rs`, and `dates/` as `rewrite.rs` and `print.rs`), the MCP server (its 20 tools in four routers: model, analysis, uncertainty, reference) and the Excel exporter (`exporter/layout.rs`, `exporter/cells.rs`). 18 test modules are left in files of their own, from 36, and the 1,798 library tests are the same before and after; nothing a user sees changes. Three module-wide `float_cmp` allows went with the old files: their exact comparisons go through `is_exactly`, which compares the bits.
- **No skipping the coverage, lint and formatting rules, and CI now enforces a coverage floor.** The Coverage job printed a rounded function percentage for a badge; it now prints line, function and region coverage and fails below a floor that only rises, to 100, and `make coverage` fails below 100. `tests/no_skipping.rs` counts each way round the three rules (on 2026-11-16: 218 lint `allow` or `expect` attributes, 16 lints allowed in Cargo.toml files, the `cargo` lint group missing in two crates, 31 places of coverage-only code and 2 ignored tests, and the tests kept outside the code they test: 45 files in `tests/` folders and 36 test modules in files of their own) and fails if any count rises, so they can only fall, to zero (roadmap T1-NO-SKIPPING, T1-TESTS-INLINE). The 1,500-line limit now covers every crate, tests included. The rules are in CLAUDE.md.
- **`forge mcp` keeps file paths inside one folder by default.** Without `--root`, the folder is the one the server starts in, so an agent, or a prompt injected into one, can no longer name any file you can reach. `--any-path` gives the old behaviour. A desktop app may start the server in `/` or your home folder: name the folder with `--root` there (docs/MCP.md). `forge serve` is unchanged.
- **`forge export` writes `VLOOKUP` and `HLOOKUP` as formulas where Excel's table is one column or one row, as Forge's is.** Both were always written as their values, with a note, since they ignored their index. A `VLOOKUP` over a table column or a column constant `{1;2;3}`, and an `HLOOKUP` over a row constant `{1,2,3}`, now mean the same in Excel: the same index rules and searches. An `HLOOKUP` over a table column is still written as its value (Excel's table would be a column of the sheet, searched in its first cell), and so is a lookup that touches a date, a row constant in a `VLOOKUP` and a computed table; the warning says which. In a row formula, the table of either is the whole column (ADR-058), as the calculation already read it. `forge import` still reads neither: a workbook's table may be wider. Checked by 22 new cases in `validation/gnumeric/tests/edge/edge_lookup_one_line.yaml`, which pass in Gnumeric 1.12.56 after export and import (2,114 cases in all, 2,113 passed, 1 skipped), and by `VLOOKUP` and `HLOOKUP` in the generated cases of `validation/sweep` (2,700 a pull request): 2,400 cases over six seeds agree with LibreOffice 26.2 and Gnumeric but one: `-1E-12` found 0, fixed by ADR-065 (below).

### Added
- **A table column can be an uncertain input, drawn for each row on its own.** `forge simulate` refused `shock: "=MC.Normal(0, 0.06)"` in a table with "Unknown function: MC.Normal" on each row, so a market that moves year by year needed one scalar a year and a `CHOOSE` to pick them. Each row of such a column is now an input of its own, named as a row of an output is (`years.shock (row 2)`), with its own draws, its own place among the drivers and its plan value; the rows are independent. `forge calculate` names the column when it refuses it, and `forge export` writes its plan values with the formula in a note. `examples/realestate/realestate_flex.yaml` uses it for its yearly shocks. Tests check that three rows of MC.Normal(0, 0.1) sum with a standard deviation of sqrt(3) x 0.1 and are not correlated.
- **`examples/realestate`: a building of 24 flats valued under uncertainty.** Linden Court (fictional) is offered at 4,600,000. `realestate.yaml` is the building year by year: rent, vacancy and costs, a sale in year 10 at an exit cap rate, and a 65% loan. The plan says it is worth 155,715.31 more than it costs, with an 11.37% return on the equity; four scenarios, a tornado and a break-even price go with it. `realestate_risk.yaml` simulates 10,000 futures with five uncertain inputs, and the median falls to -28,741.40: the flaw of averages. `realestate_flex.yaml` adds the flexibility of Geltner and de Neufville: the market moves year by year in cycles, and selling once the building fetches 135% of its price is worth 100,582.17 on average over holding ten years, and -54,006.87 in a random walk. The numbers were written again in Python from the description and agree with Forge's. Forge Studio opens it as an example set, and forge-wasm compares its calculation with the native one.
- **`examples/microgrid`: an island trading diesel for solar and a battery over 20 years.** Ilha Corva (fictional) burns 1.2 million litres of diesel a year. `microgrid.yaml` is the island year by year in two tables, `energy` and `money`: how much solar the grid can take depends on the battery, which fades and is replaced in year 11; a 10-year loan is repaid before then. The plan, 3.4 MWp and 10 MWh, is worth 13,161,304.86 at 8%, and four scenarios, a tornado, a break-even and two size sweeps go with it. `microgrid_risk.yaml` simulates 10,000 futures, and `microgrid_decision.yaml` weighs building now against a smaller system or waiting a year for cheaper batteries. The numbers were written again in Python from the description and agree with Forge's; a test recalculates each of the decision tree's 36 numbers from the model, so the tree cannot fall behind it. Forge Studio opens it as a tenth example set, and forge-wasm compares its calculation with the native one.
- **`forge simulate` shows the plan beside the mean (roadmap T1-SIM-MEAN-VS-PLAN).** `forge calculate` gives the bagel year a profit of 786.32 and `forge simulate` a mean of -15,925.94 for the same plan, and nothing said why: the uncertain inputs lean above their plan values. Each uncertain input now shows its plan value beside its sampled mean (`assumptions.staff_hours_per_day mean=32.67 plan=32.00 (value)`), and each output its value at plan, the model calculated once with every uncertain input at its plan (`At plan: 786.32`), with a note when the mean is more than a tenth of a standard deviation away; a table column's rows get an `at plan` column. The plan value is the `value:` written beside the `MC.*` formula, or else the distribution's mode (triangular, PERT), mean as typed (normal, lognormal), midpoint (uniform) or likeliest value (discrete). The draws are made first, so no other number changes. `-o results.json`, the YAML and `forge_simulate` carry `at_plan` and the inputs' `mean`, `plan` and `plan_from`. The bagel example now writes the plan's figures as `value:` beside its four uncertain inputs, and its README explains the gap. `tests/simulate_plan.rs` checks the value at plan against `bagel.yaml`, the inputs' means against their closed forms, and the gap against the closed form of a model linear in independent inputs (-16,703.34).
- **`forge simulate --output-var` shows only the outputs named (roadmap T1-SIM-SHOW-ONE).** `forge simulate examples/bagel/bagel_simulate.yaml` prints every output in `monte_carlo.outputs`, about 80 lines; `--output-var year.profit` prints that one, with the same numbers it has among all of them (the draws do not depend on the outputs). Repeat it for more; a name can be written without its group when only one output ends with it (`worst_month_profit`), a table column is all its rows, and a name that is not an output, or ends more than one, exits 1 with the outputs listed. `forge_simulate` takes the same choice as `outputs`. It cannot be used with `--seek`, which reports its own output. Tests in `tests/simulate_outputs.rs` and `src/mcp/server_tests.rs`.
- **Build attestations for the release archives.** The Release workflow signs a statement that it built each archive from its commit; `gh attestation verify <archive> --repo mollendorff-ai/forge` checks it (SECURITY.md). `checksums.txt` stays, for broken downloads.
- **Clippy on the oldest supported Rust, tests included.** The MSRV job now lints every target (`--all-targets`) as well as building; one doc comment that Rust 1.97's clippy refused is split, and the ten test sites it refused (`float_cmp` on exact whole numbers, a `const fn`) are fixed, so `cargo clippy --locked --all-targets -- -D warnings` passes on 1.97.

### Fixed
- **Two numbers compare as Excel compares them: to 15 significant digits for `=`, `<`, `>` and the rest, exactly for an exact lookup (ADR-065, roadmap T1-EQUAL-NEAR-ZERO).** `=` and `<>` treated any two numbers within 1E-10 as equal, so `-1E-12 = 0`, `1E-12 = 2E-12` and `1E-300 = 0` were TRUE, while `<`, `<=`, `>` and `>=` compared exactly, so `0.1 + 0.2 = 0.3` and `0.1 + 0.2 > 0.3` were both TRUE and `0.1 + 0.2 <= 0.3` FALSE. All six now round each number to 15 significant digits, as Microsoft describes Excel's comparison: `0.1 + 0.2 <= 0.3` is TRUE, `0.1 + 0.2 > 0.3` FALSE, `1 + 1E-14 = 1` FALSE, `-1E-12 = 0` FALSE. `SWITCH` matches as `=` does, and the criteria of `COUNTIF`, `SUMIF` and their family compare by the same rule, so `COUNTIF` counts `100 * 1.1` as 110 (it compared within 2.2E-16). An exact lookup (`MATCH` 0, `XMATCH`, `XLOOKUP`, `VLOOKUP` and `HLOOKUP` with FALSE) compares exactly, as Excel's does: `MATCH(0.1 + 0.2, {0.3}, 0)` is #N/A, as in LibreOffice and Gnumeric, where it found 0.3. `RANK` finds its number exactly. Excel was not at hand: the rule is from Microsoft's documentation and Q&A answers, LibreOffice 26.2 gives Forge's answer on 24 of 24 checks, and ADR-065 lists the formulas to check in Excel (roadmap T1-EXCEL-EQUALITY). `1E15 + 1 = 1E15` is TRUE by the rule and FALSE in both engines. Every example's results, the 2,138 cases of `validation/gnumeric` (24 new, in `edge_equality.yaml`) and the 27,000 generated cases of the weekly seed are unchanged or pass; the `equal-near-zero` rule in `validation/sweep/known.py` is gone. Tests in `src/core/precision.rs`, `operators.rs` (its `fifteen_digits` tests), `lookup/match_fn.rs` (`exact_numbers`), `criterion.rs` and `statistical.rs` fail on the commit before.
- **`VLOOKUP` and `HLOOKUP` read their index, and search as `MATCH` does.** Both ignored their third argument: `VLOOKUP(2, {1;2;3}, 5, FALSE)` was 2, where Excel gives #REF!. Forge has no two-dimensional values (ADR-064), so the table of a `VLOOKUP` is one column and that of an `HLOOKUP` one row, and the only column or row to return from is the first. The index is now cut to a whole number (`1.9` is 1, and `TRUE` and `"1"` are 1), and is #VALUE! below 1 and #REF! past the table, as Microsoft documents for Excel. It is checked before the search, so a value that is not there is still #REF!. The #REF! message suggests `XLOOKUP` or `INDEX` with `MATCH` to return another column. The approximate search (`TRUE`, the default) found the largest value at most the lookup value, searching every value, and skipped text. It is now `MATCH`'s with match type 1, the halving search Excel uses: on values sorted ascending it gives the same answer, on other values it gives what `INDEX(range, MATCH(v, range, 1))` gives, as `LibreOffice` does, and `VLOOKUP("b", {"a";"c"}, 1, TRUE)` is "a", where it was #N/A. Checked in `LibreOffice` on ranges of cells (it gives Err:502 for both bad indexes). A test that accepted either an error or a number now asserts one. Tests in `src/core/array_calculator/evaluator/lookup/xlookup.rs` (its `one_column` tests) fail on the commit before.
- **`forge export` writes an uncertain input as its plan value, where it left the cell empty.** An `MC.*` input has no Excel equivalent and no calculated value, so its cell was empty while the warning said "written as a value", every formula that read it ran on nothing in Excel, and the model was "exported, but not checked" because it did not calculate. Each uncertain input, the model's and an included file's, is now calculated and written at its plan value, the one `forge simulate` shows the outputs at (the `value:` beside it, or its distribution's mode, mean or midpoint), with the Forge formula in the cell's note as before: `examples/monte-carlo.yaml` exports its NPV at plan, 2,794,690.96, as a Python calculation gives it, and `examples/bagel/bagel_simulate.yaml` its year at 786.32. A formula left without a value, in a model that does not calculate, is now listed as "left empty". `forge import` still brings the cell back as its value; the distribution stays in the YAML file. Tests in `src/cli/commands/excel_io/export.rs` (`uncertain_inputs`).
- **Six formulas crashed on a number past an `i32`, and now give Excel's error or its answer.** In a debug build each panicked on an overflow, and in a release build it wrapped to a wrong result. Each has a test that fails on the commit before (5a3b541):
  - `DATE(2020, 1E+10, 1)`, `DATE(2020, 1, -1E+10)`, and `EDATE` or `EOMONTH` with `-1E+10` months, are #NUM!, as in Gnumeric.
  - `TIME(1000000, 0, 0)` is 0.666…, the time of day it lands on, as in Gnumeric. An hour, minute or second no `i32` holds is #NUM!, as in Excel.
  - `SEQUENCE(1E+20, 1E+20)` is #VALUE!. An array holds from 1 to 1,048,576 values, the rows of a sheet: 0 rows or columns is #CALC! and a negative count #VALUE!, as in Excel, where `SEQUENCE(0)` was an empty array.
  - `RANDARRAY` with a minimum above its maximum is #VALUE!, as in Excel, and with the two equal it gives that number. Before, both crashed on an empty random range.
  - `DB(1000, 100, 3E+9, 2)` is 0, as in Gnumeric: the rate rounds to 0.000.
  - `PERCENTILE.EXC` at its lowest k, `1/(n+1)`, is the first value. For 48 values k × 49 is 0.9999999999999999, which was cut to rank 0 and read the value before the first.
- **`ISEVEN(1E+20)` is TRUE and `ISODD(1E+20)` FALSE, as in Gnumeric.** A number past 2^63 was cut to the largest `i64`, which is odd. The remainder of the float is exact for every number.
- **`WORKDAY` stays in the dates Excel holds.** Counting past 9999-12-31, or back before 1900-01-01, is #NUM!, as in Gnumeric. It gave a day in the year 10000, or a day number below 1, and a count of `1E+10` days ran for billions of steps.
- **`forge real-options -o results.json` writes JSON.** It wrote YAML whatever the file was called, where every other analysis writes JSON for a `.json` path and YAML otherwise. It now uses the same rule. A test in `src/cli/commands/prediction/real_options.rs` fails on the commit before.
- **A distribution with an argument that is not a finite number is refused, not simulated into NaN or a crash (roadmap T1-NONFINITE).** `1E+400`, `inf` and `NaN` are read as numbers. `MC.PERT(0, 1, 1E+400)` ended `forge simulate` on a panic (exit 134) and a `forge mcp` server with it; `MC.Triangular(0, 1, 1E+400)`, `MC.Lognormal(1, 1E+400)` and `MC.Normal(0, nan)` printed NaN statistics with exit 0, a silent wrong answer. Each argument of each distribution must now be finite, and so must `max - min` (`MC.PERT(-1E+308, 1E+308, 1E+308)` has finite arguments and an infinite range) and the draws at both ends (`MC.Normal(0, 1E+308)`); the error names the scalar and the argument, as in `m.x: MC.PERT max must be a finite number, not inf`, exit 1 on the command line and an error answer over MCP, after which the server answers the next call. A wide triangular distribution such as `MC.Triangular(-1E+307, 0, 1E+307)` drew infinite values because its quantile multiplied before taking the root; it now takes the roots first when the product would overflow, and a model that calculated before draws exactly the same values. Tests in `src/monte_carlo/distributions.rs` and `tests/nonfinite_distributions.rs`, which fail on the commit before.
- **`MC.PERT(0, 1, 1E+308)` samples instead of panicking.** Its arguments and its range are finite, but its shape multiplied 4 by `max - mode` before dividing by the range, which overflowed to infinity, and the Beta it builds panicked. The shape divides first; multiplying by 4 is exact, so every other PERT draws the same values. A test in `src/monte_carlo/distributions.rs`.
- **A formula nested too deep is refused, not calculated until the stack overflows (roadmap T1-DEPTH).** A formula of 10,000 parentheses, or of 100,000 terms added, ended `forge calculate` with a stack overflow (exit 134), and `forge mcp` died on a call with one. A formula may now nest 128 levels (parentheses, function arguments, `[ ]`, a run of `-` or `^`, and each operator of a chain such as `a + b + c`, which nests to the left in the tree); one level more is an error that names the cell and the limit, exit 1 on the command line and an error answer over MCP, after which the server answers the next call. **A formula nested more than 128 levels that used to calculate (the command line managed about 1,000) is now refused**; split it into named values or columns. `tests/formula_depth.rs` checks both sides of the limit for each way to nest, and the deepest tree the limit lets through, on a 2 MiB thread.
- **Stale counts and wording, now checked by tests.** VALIDATION.md and docs/STABILITY.md said Excel was checked once, on 18 results; they now give the three rounds (2026-11-06, -14 and -15). VALIDATION.md said fourteen cases are checked against Forge only; the suite has 35, and `validation/gnumeric/tests/doc_counts.rs` now compares that count too. The README's unit-test row gave a dated count (1,873) and now points to the CI badge. "Battle-proven" is gone from docs/FPA-PREDICTION-METHODS.md, and a test keeps such words out of the docs.

### Removed
- **`src/core/array_calculator/dates.rs`, 612 lines that nothing called (roadmap T1-NO-SKIPPING).** An `allow(dead_code)` hid it: a second, older set of date functions (`DATEDIF`, `EDATE`, `EOMONTH`, `WORKDAY`, `NETWORKDAYS`, `YEARFRAC`, a day-of-week by Zeller's congruence) beside the ones the evaluator runs, untested, and with 24 casts that could truncate, lose a sign or wrap behind one more allow. No result changes: a comparison of 152 commands against the binary before shows the same output. `validation/repo/src/no_skipping.rs` counts 114 lint allows, from 118. The coverage floors in CI rise to 93.1% of lines, 89.2% of functions and 91.9% of regions, from 92.4%, 88.5% and 91.2%: the file was counted, and never run.

## [10.0.0-rc.27] - 2026-11-15

Forge is easier to start with an AI and easier for a program to use, after fresh agents ran the prompts and Sentinel ran the pipeline: `install.sh`, a prompt to paste, five tested prompts (docs/PROMPTS.md), four workflows with diagrams (docs/WORKFLOWS.md), and every item the agents reported fixed (T1-AGENT-FRICTION, T1-PIPELINE-FINDINGS). **Two changes can break a command someone wrote:** `-o` is always the output file and `-v` always `--verbose` (the output variable is `--output-var`), and a constant where `COUNTIF` and its family read a range is refused, because Excel refuses it too. The second is a wrong answer fixed (a workbook Excel could not open), so by docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-11-29.

### Changed
- **`-o` is always the output file and `-v` always `--verbose` (roadmap T1-AGENT-FRICTION).** In `forge sensitivity` and `forge break-even`, `-o` named the output variable, and in `sensitivity`, `goal-seek` and `break-even`, `-v` was `--vary`, while every other command used them for the output file and `--verbose`. Those short forms are gone (`-v` is now `--verbose` there too), so an old `-o profit` or `-v price` is refused instead of meaning something else. The output variable is `--output-var`, as in `forge tornado`; `--output` still works for it. A unit test in `src/main_args.rs` checks the short flags of every command and that every `forge ...` example in the help parses (it found `-v2` and `-r2`, which never existed). The command-line definitions moved from `src/main.rs` to `src/main_args.rs`.
- **The quick start puts `install.sh` first, and its `cargo binstall` line works.** The bare `cargo binstall mollendorff-forge` found no version, as Forge has only release candidates; it now asks for `>=10.0.0-rc.1` and disables compiling, which binstall did silently for six minutes in a sandbox whose GitHub token cannot use the GraphQL API. Building from crates.io (`cargo install mollendorff-forge --version '>=10.0.0-rc.1'`) is listed beside building from a copy of the repository.

### Added
- **A bare name works where it names one scalar.** `forge break-even`, `goal-seek` and `sensitivity` (and their MCP tools) take `price_per_dozen` for `assumptions.price_per_dozen`, as the same model's scenarios and tornado sections write it; a name that fits two scalars is refused with both. **`forge variance --fail-on-alert`** exits with 1 when a line exceeds the threshold, for a script or CI (without it the exit code is 0, as before, and the help now says so). **`forge real-options`** prints what each option adds over the traditional NPV, and the JSON has `value_added`; it used to label a defer option's project value "option value".
- **docs/WORKFLOWS.md: the AI pipeline has run once.** Sentinel ran the fourth workflow on Apple's release for Q4 of fiscal 2026, with an AI in a chat and Forge as the only calculator; the page links to the run, which is in git (the saved filing, the model, Forge's results, the brief, every prompt and answer), and says what the run does not show: a person started it and checked four input figures, it is one quarter of one company, and no scheduled job ran it. The roadmap item T2-PIPELINE-DEMO is done; what Forge made hard for a program is T1-PIPELINE-FINDINGS (two documentation errors in docs/MCP.md: the Monte Carlo `enabled` flag, which `forge simulate` never reads, and the function count, 173 against 203; and a tornado that lists an input that cannot move the output with a swing of 0 and no note).
- **The last results of T1-EXCEL-CHECKS, checked in Excel (2026-11-15).** Excel agreed with Forge on all eight that calculate: `LARGE` with k = 1.2 and 1.8 (rounded up), `MATCH` type -2, `MATCH` over mixed numbers and texts, `DB` with a fractional life and period, `COUNTIF(dates, "*")` (0). They are in `validation/gnumeric/tests/edge/edge_excel_checks_2.yaml`, 2,092 cases in all, and the roadmap item is closed. ADR-064 is marked Accepted.
- **docs/WORKFLOWS.md: four ways to use Forge, with diagrams.** A person alone (YAML in git), a person with an AI in a chat, a pipeline without AI (Forge as the deterministic calculator at month-end) and a pipeline with AI (an agent writes the model, Forge checks and calculates, a person reviews the pull request). Each has a Mermaid diagram, which GitHub draws, and the commands it uses, run against rc.26: failed formulas exit with 1, `forge validate` exits with 1 on a file whose stored values no longer match its formulas, and `forge report` gives JSON or CSV. The page says plainly that the two pipelines are architecture not yet run end to end; roadmap item T2-PIPELINE-DEMO is to show the AI one with Sentinel. `tests/workflows_doc.rs` checks that every command the page names exists. The README gets a "Four ways to use Forge" section near the top, with a diagram of the four around one engine.
- **The prompts say the conversation goes on.** Each of the six prompts (the README's and the five in docs/PROMPTS.md) now tells the AI that the user will keep asking questions about the model and to use `forge --help` for the rest. A fresh agent given the first prompt and three follow-ups (rent rising from month 7, a second product, NPV of the monthly profits) answered all three with Forge in about 35 seconds of commands; the checks agree (the rent rise costs 6 x 600 = 3,600 of profit). The tests check the line.
- **docs/PROMPTS.md: five prompts to paste into an AI, and how to write your own.** Everyday work first: build a model from a description; bring a workbook in from Excel and back; budget against actual; what-if (scenarios, break-even, goal seek, sensitivity); risk and decisions (simulation, tornado, decision tree, real options). Each installs Forge with `install.sh`, asks the AI to check one result its own way rather than repeat Forge's numbers, ends with every YAML file printed to open in Forge Studio (pasted on its YAML tab, then "Check and apply", which was tried), and says what to do without a sandbox. Each was run by a fresh agent on 2026-11-15 before it went in, and the page gives the outcome under each; all five worked on the first try, in one to three minutes. `tests/install_script.rs` checks that every prompt installs the same way, ends the same way, and names only example files that exist. The README links to it.
- **`install.sh`: Forge in one line, with nothing to build.** `curl -fsSL https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh | sh -s -- --examples` downloads the release archive for the system (Linux or macOS, x86_64 or ARM), checks it against the release's `checksums.txt` and refuses it if they differ, puts `forge` in `~/.local/bin` (or `FORGE_INSTALL_DIR`), and with `--examples` puts that release's examples in `./forge-examples`. It finds the latest release from GitHub's redirect, with no API call, so a sandbox's GitHub token cannot get in the way. Checked on Linux x86_64 with curl and with wget, under dash, for an older release (rc.24's checksum file names a folder too), a version that does not exist, a damaged archive and an examples folder that already exists; not yet run on macOS or ARM. `tests/install_script.rs` checks that it asks for archives the release workflow publishes.
- **README: a prompt to paste into an AI** ("Try it with your AI", right after Forge Studio). It names the project exactly, installs with `install.sh`, runs the bagel example, and asks the AI to recompute two results with its own code rather than compare them with the README, then change an input and explain the result. Found when Claude and Grok, asked to try Forge on another machine, could not tell which Forge was meant and then built it from source. A fresh agent given the prompt installed Forge in 2.4 s and agreed with Forge to six decimals (2026-11-15). It needs an AI that can run commands: the maintainer's tries worked on Claude and Grok, free tiers included, and not on the free tiers of ChatGPT and Gemini, which have no sandbox; the prompt ends by asking an AI that cannot run it to say so, invent nothing and point to Forge Studio.

### Fixed
- **A Bayesian network with a continuous node is refused with a reason.** The node type was accepted and inference then failed with "No factors remaining". It now says that continuous nodes are not supported yet (ADR-023 lists them as future work) and to give the node states and probabilities. The unreachable internal function `most_likely_explanation` is renamed `most_likely_states`: it gives each node's own most likely state, not the most probable explanation of the whole network. Roadmap item T2-BAYESIAN-LINK records what a Bayesian network is missing for a financial model.
- **What five fresh agents stumbled on (T1-AGENT-FRICTION).** `forge validate` on a model never calculated said "All scalar values match their formulas!" with nothing stored; it now says the formulas are valid and how many have no stored value yet. After an edit it says the formulas are valid and the stored values out of date, and to run `forge calculate`. In `forge variance`, a line on target said `is_favorable: true` but was not counted as favorable; it is now `null`, neither. `forge export` names what stays only in the YAML file (analysis sections such as `tornado:`, `better:`, comments), and `forge import` says when every formula was kept. Help: `forge tornado` showed `--output npv` for the output variable, `forge calculate` did not mention the `.bak` copy, and `forge variance` did not explain `better:`. The examples' comments gave paths under `examples/`, which fail in the `forge-examples/` folder `install.sh` makes; the starter says where the other format versions are listed. Tests: `tests/agent_friction.rs`.
- **Forge refuses a constant where `COUNTIF` and its family read a range.** Checked in Excel on 2026-11-15, `=COUNTIF({1,2,3,2},2)` and `=SUMIF({1,2,3},">1")` are both refused ("There's a problem with this formula"), though Forge, Gnumeric and LibreOffice accepted them, so a model using one exported a workbook Excel could not open. Forge now refuses a constant in a range argument of `COUNTIF`, `SUMIF`, `AVERAGEIF`, `COUNTIFS`, `SUMIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS`, with the reason (the first two were checked in Excel, the rest are the same family). A constant is still fine as a criterion and in `SUMPRODUCT`, `MATCH` and `INDEX`. A parser change, noted in the title of the pull request.
- **What a program found hard in Forge (roadmap T1-PIPELINE-FINDINGS, from Sentinel's first run).** `docs/MCP.md` said a Monte Carlo section needs `enabled: true`; `forge simulate` never reads the key, so the doc now says it is accepted and not read. It also said `forge_functions` lists 173 functions; there are 203, and `tests/doc_counts.rs` now reads `docs/MCP.md` too. A tornado input that cannot move the output used to be listed with a swing of 0 and no reason; the table now says "Changing this input does not change the output: the output's formula does not use it", and the JSON bar carries a `note` field only in that case.

## [10.0.0-rc.26] - 2026-11-15

Five wrong answers fixed after 40 formulas were checked in real Excel, array constants such as `{1,2,3}` in formulas (ADR-064), and terminal output that reads better: `forge variance` shows `n/m` for a percentage that means nothing, and `calculate`, `scenarios` and `compare` show numbers with their `format:`. These are wrong answers fixed, so by docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-11-29.

### Fixed
- **`main` did not build** after #222 (array constants) and #223 (shared columns) were merged one after the other: each passed on its own, but #223 made `Value::Array` hold a shared list and #222 built one from a plain list. The constant is now made into a shared list, and three date helpers moved from `evaluator/mod.rs` into `evaluator/serial.rs`, which the two together had taken past 1,500 lines.

Checked in Excel (iPhone app) on 2026-11-14: 40 formulas where Gnumeric, LibreOffice, Forge or Microsoft's documentation disagreed. Excel agreed with Forge on 35, most of them against one or both engines (`ACCRINT`, `PRICEDISC` and `YIELDDISC` over month ends and long spans, `VDB` from a fractional period, `SYD` past the life, `TIME` with fractions, `HOUR`/`MINUTE`/`SECOND` of a negative number, `WEEKNUM` types 11 to 17 at year end, `DATEDIF "YD"` from 29 February, `DATE` with a year below 1900, `VALUE("TRUE")`, `ADDRESS` with abs_num 5, `MAXIFS` with a pattern over numbers) and once against Microsoft's own `VDB` page (Excel gives 540.19, not 396.31). All 40 are in `validation/gnumeric/tests/edge/edge_excel_checks.yaml` with Excel's values; `validation/sweep/known.py` cites them, and the two rules Forge now matches the engines on are gone. The five where Excel differed were wrong answers in Forge:
- **`DB` with a fraction of a month** used the fraction: `DB(10000, 1000, 5, 1, 6.5)` was 1998.75. Excel cuts the month (1845), as LibreOffice does.
- **`LARGE` with a fractional k** cut k down: `LARGE({5,1,3,3,8}, 1.5)` was 8. Excel rounds it up (5), as both engines do, while `SMALL` cuts it (`SMALL(.., 1.5)` is 1, which Forge gave): `LARGE(k)` is `SMALL(n + 1 - k)`.
- **`MATCH` with a match type other than 1, 0 or -1** was an error. Excel counts it by its sign: `MATCH(3, {1,3,5}, 2)` is 2.
- **`MATCH` with match type 1 or -1 on values not sorted that way** searched from the first: `MATCH(0, {1,3,5,7,9,11}, -1)` was 1. Excel halves the range, as both engines do, and finds 6. On sorted values the answer is the same, the last of repeated values included.
- **`TEXT` of a negative number that rounds to zero** kept the minus: `TEXT(-0.004, "0.00")` was `-0.00`. Excel writes `0.00`, as both engines do.

These are wrong answers fixed, so by docs/STABILITY.md the two weeks before a stable release start again from the release that carries them. T1-YEARFRAC-FEB is done; T1-EXCEL-CHECKS keeps what is still open.

### Added
- **Array constants in formulas (ADR-064)**: a row `{1,2,3}` or a column `{1;2;3}` of numbers, texts and `TRUE`/`FALSE`, as in Excel: `=LARGE(x, {1,2,3})`, `=MATCH(v, {"a";"b";"c"}, 0)`, `=SUMPRODUCT({1,2,3}, {4,5,6})`. A constant is a whole list, as a column given to an aggregate is (ADR-058); `SUM({1,2,3} * 2)` is 12, and in a row formula the constant is the same list on every row. `forge export` writes it as Excel does, and `forge import` keeps a workbook formula with one, where it imported the formula as its values ("unsupported character '{'"). A constant with rows and columns (`{1,2;3,4}`) is refused, as Forge has no two-dimensional values, and so is an error value such as `#N/A` in the braces (`NA()` gives it); each refusal says why. `examples/capex-plan` types the IRS's 7-year MACRS rates as a constant. 20 cases in `validation/gnumeric/tests/functions/array_constants.yaml` (three judged by LibreOffice, each with its reason), and `tests/array_constants.rs` for the refusals and the import.
- **`forge variance` shows `n/m` for a percentage that means nothing** (roadmap T2-VARIANCE-NM): when the budget is zero, or the budget and the actual are on opposite sides of zero. On examples/bagel the year's profit went from 786.32 to -28,313.87 and the report said -3,700.8%; it now says `n/m` beside the 29,100.19 variance, and a line under the table says why. Such a row stays an alert (a change across zero is larger than any share of the budget; a change from a zero budget is now an alert too, where its percentage was printed as 0.0%). JSON, YAML and the MCP tool keep `variance_pct` and add `pct_meaningful`; the Excel report writes `n/m`. Forge Studio's variance cards show `n/m` too. `tests/output_readability.rs`.
- **The terminal shows numbers with their `format:`** (ADR-061, roadmap T2-CLI-FORMAT), as `forge report` and Forge Studio do. `forge calculate` prints `year.margin = 0.2%  (0.00203274189215848)`: the formatted value, then the full one, which is what the file holds; a column with a format prints its formatted values, separated by `;` because a format may write commas, with the full values under them. `forge scenarios` and the table and Markdown of `forge compare` print the formatted value. CSV, JSON, the MCP tools and the file are unchanged. The README's rolling-forecast lines show the new output. `tests/output_readability.rs` checks the printed text against `forge report`'s.
- **The README's Quick start gives the commands to download, check and unpack the Linux release archive** (roadmap T2-LINUX-INSTALL), which it named only as "the archive for your system". `tests/readme_commands.rs` checks that every archive it names is one the release workflow builds.

### Changed
- **A row formula whose result has several values** says so ("the result has 3 values, and a row formula gives one value a row. Aggregate it with a function such as SUM or INDEX"), where it said "result is not a number".

## [10.0.0-rc.25] - 2026-11-14

A release's `checksums.txt` now verifies with a plain `sha256sum -c`, `forge calculate` no longer slows to a crawl on models with thousands of scalars, and the release binaries are no longer packed with UPX. No wrong answer is fixed, so the stable date in docs/STABILITY.md stays where rc.24 put it: no earlier than 2026-11-28.

### Fixed
- **`forge calculate` took time growing with the cube of the number of scalars.** Every formula laid each short name of the model (`price` for `summary.price`) over the context and checked it against every name laid before it, so 1,000 scalars took 0.3 s, 4,000 took 14 s and 26,600 did not finish in 10 minutes. Short names are now looked up when a formula reads one, and only the few that hide a name of their own (a top-level `price` read from section `summary`) are laid over the context. 26,600 scalars take 0.3 s, a chain of 26,600 formulas each reading the one before as well. A model of many small sections (1,000 sections of 10) was quadratic too: each section's short names were found by going through every scalar. `VLOOKUP`, `HLOOKUP` and `OFFSET` in a row formula copied the whole context (every scalar and table) for each row: 8,000 rows of `VLOOKUP` took 2.8 s and now take 0.6 s. What is left there, a column copied for each row, is roadmap T1-COLUMN-COPIES. Results are the same: the Gnumeric suite, the unit tests and the generated cases give what they gave. `tests/scalar_scaling.rs` checks that 10,000 scalars take under 2 s in a release build; new tests in `scalar_scope_tests.rs` check that a LAMBDA or LET name, or a table column, still hides a short name, and that INDIRECT reads one. Roadmap T1-SCALAR-SCALING.
- **`sha256sum -c checksums.txt` failed next to a downloaded release archive.** The release's `checksums.txt` named each archive with the build job's folder in front (`forge-aarch64-apple-darwin/forge-aarch64-apple-darwin.tar.gz`), while the archive is published without it, so the check said "No such file or directory" although every hash was right (rc.24 and earlier). `scripts/release-checksums.sh` writes the published names now; the release workflow checks the file against the archives before publishing and again against the assets downloaded after publishing, so a wrong `checksums.txt` fails the release run. `forge update` and the Homebrew formula script read both forms. The README's Quick start shows the check, and says that `forge calculate` writes its results into the model and keeps a `.bak` copy.

### Changed
- **A row formula that reads a whole column no longer copies it for every row** (roadmap T1-COLUMN-COPIES). `Value::Array` holds its values in an `Arc`, and the columns of the calculation are kept the same way, so reading `d.k` whole in each row is a reference count, not a copy; `collect_values_as_vec`, which `SUMIF`, `COUNTIF`, `AVERAGEIF`, `FILTER` and others read their ranges with, returns the shared column too. 16,000 rows (release): `=INDEX(d.v, MATCH(k, d.k, 0))` 5.2 s → 0.5 s, `VLOOKUP` 2.9 s → 0.5 s, `XLOOKUP` 5.5 s → 0.6 s, `=SUM(d.v) + k` 2.9 s → 0.9 s, `SUMIF` 6.3 s → 1.2 s. Each row still searches the column, as in Excel, so the time still grows with the square of the rows. Results are unchanged: the files Forge writes for these models and for 24,400 generated cases are byte for byte the same as before, and the Gnumeric suite passes as before. `tests/column_copies.rs` (run in release by the Validation workflow, with `scalar_scaling`) fails on the old code.
- **Test counts brought up to date** in README.md, VALIDATION.md and validation/gnumeric/README.md: 1,871 tests and 2 doctests; 2,024 Gnumeric cases in 57 files, 150 of them judged by LibreOffice. ADR-063 is marked Accepted.
- **Release binaries are no longer packed with UPX.** The Linux x86_64 and Windows builds were; packed executables are a common trigger for antivirus false positives (Windows Defender and corporate scanners quarantine them), they unpack into memory on every start, which a command an AI agent may call hundreds of times pays for, and the step ran with `|| true`, so a failed packing shipped an unpacked binary without a word. The `.tar.gz` and `.zip` archives are compressed already, so the download grows less than the file does (the Linux binary compresses to 5.5 MB with gzip alone). Every platform now ships the binary as built. `make build-compressed` is still there for anyone who wants a packed binary of their own.
- **The generated cases run as one model a batch** (`validation/sweep/generate.py`), no longer split into models of 1,000 for the slowdown above: the weekly 26,600 cases take 5 s with both engines, against 27 s.

## [10.0.0-rc.24] - 2026-11-14

Wrong answers fixed in the lookup, math, text, statistical and financial functions (found by sweeps and by the new generated cases, ADR-062), `NA()` is now the error #N/A, and `forge validate` refuses a table with columns of different lengths. Forge Studio gets a welcome card. These are wrong answers, so by docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-11-28.

### Added
- **A count or a command in the docs that is wrong now fails a test** (roadmap T1-CLAIMS). `tests/doc_counts.rs` compares every function count written in the README, `docs/FUNCTIONS.md`, `docs/FEATURES.md`, the help text, the MCP instructions and Cargo.toml with the registry, `docs/FUNCTIONS.md`'s category headings with the code, and the test count with the code (the docs say "over 1,850 tests", in steps of 50). `validation/gnumeric/tests/doc_counts.rs` compares the case, LibreOffice case and file counts in the README, VALIDATION.md and the suite's README with what the suite loads. `tests/readme_commands.rs` runs each `$ forge ...` block in the README and checks that every line shown is a line printed; `forge simulate --seek` takes over a minute in a debug build, so it is skipped there and run in release by the Validation workflow. A mutation check (a changed `397.04`) fails it. They found two stale claims at once: `docs/FEATURES.md` and the instructions the MCP server gives an agent said 202 functions, and there are 203. The case counts were stale as well: 2,024 cases (1,873 pass, 1 skipped with Gnumeric on rc.24), 150 for LibreOffice, 57 files.
- **Generated cases against Gnumeric and LibreOffice in CI (ADR-062).** `validation/sweep/generate.py` draws each of 133 functions' arguments from a seed, toward the values where spreadsheets go wrong. A pull request runs seed 1 (2,660 cases, 3 s), and the Monday run of the Validation workflow a new seed every week (26,600 cases, 22 s). A case where Forge disagrees with the engines fails, unless `validation/sweep/known.py` covers it: 21 rules, one class of input each, with the reason and where it is tracked. A failure prints the command that replays it.

### Fixed
Wrong answers found by the generated cases (seeds 1 to 10 and 202646). Each now gives what both engines give, or LibreOffice where Gnumeric cannot judge, or the exact value where every engine loses digits. Cases are in `validation/gnumeric/tests/edge/edge_generated.yaml`, and the Forge-only answers have unit tests.
- **`NA()` was an empty value**, the same as an empty cell (ADR-059). So `IFNA(MATCH(...), x)` and `ISNA(MATCH(...))`, the usual test for "not found", failed instead of catching it; `IFERROR` and `ISERROR` took an empty cell for an error; and `ISBLANK(NA())` was TRUE. `NA()` is now the error `#N/A`, which a lookup that finds nothing also gives (`MATCH`, `XMATCH`, `XLOOKUP`, `VLOOKUP`, `HLOOKUP`, `RANK.EQ`, `IFS`, `SWITCH`). `IFNA` and `ISNA` catch it and no other error. The `IS` functions never fail. `TYPE` of an empty cell is 1. A formula that reads `NA()` now fails, as in Excel, where before it read nothing.
- **`CORREL`, `SLOPE`, `INTERCEPT`, `RSQ`, `FORECAST`, `COVARIANCE.P` and `COVARIANCE.S` failed when a column had an empty cell**: it was dropped from one column only. A pair with an empty cell is left out, as in Excel.
- **`DATEDIF` with the start after the end gave a number**; it is #NUM!.
- **`HOUR`, `MINUTE` and `SECOND` of a negative number gave a negative result**, and a time that rounds up to midnight gave hour 24. A negative number is #NUM!; midnight is the next day's 0.
- **`PMT`, `PV`, `FV`, `IPMT`, `PPMT`, `RATE` and `NPER` lost digits at a rate near 0**: `PMT(1e-9, 24, -2.5, -0.227)` was 0.11362885, where it is 0.11362886. `RATE` stopped short of the root with a large loan (`RATE(276, -100, 1E15)` was -0.0725; it is -0.0951). `CUMPRINC` lost digits at a rate of 50% (7E-6 relative) and is now a closed form, exact to 15 digits. `NPER` is exact to 15 digits where both engines lose some.
- **`NORM.DIST` far in a tail was an error**; the density there is 0.
- **`DB` gave nonsense past the life** (-6.7E+36) and 0 for a life of 0. It is #NUM! outside LibreOffice's range: salvage from 0 to the cost, a period up to the life + 1, a month from 1 to 12. **`DDB` with a fractional period**, or past the salvage, used a loop over whole periods; it uses the closed form `VDB` and both engines use. **`VDB` with a salvage above the cost** is #NUM!, as both engines give.
- **`RRI` refused a negative ratio over one period**: `RRI(1, 100, -50)` is -1.5, as `POWER` gives.
- **`COUNTIF` and the other criteria did not compare text with `>`, `<`, `>=` and `<=`**: `COUNTIF(names, ">c")` was 0. They compare text, ignoring case. A pattern (`*`, `?`) no longer matches an empty text, which the workbook holds as an empty cell, and neither a pattern nor a comparison with text matches a date, which the workbook holds as a number.
- **`RANK.EQ` counted 1E-12 as equal to 0**, one place early; it counts the values above, exactly.
- **`MOD` computed n - d·INT(n/d) in floating point**: `MOD(7.3, 0.1)` was -5.8E-16, negative for a positive divisor, and `MOD(1E15, 1E-12)` was 0.0068, larger than the divisor. It is the exact remainder, with the divisor's sign.
- **A number as text rounded its binary value to 15 digits**: -985667.1985084685 was written ...468, not ...469. It rounds the shortest decimal form, as LibreOffice does.

These are wrong answers fixed, so by docs/STABILITY.md the two weeks before a stable release start again from the release that carries them.

### Fixed
- **`forge validate` accepted a table whose columns have different lengths.** A table with a 3-row and a 2-row column passed validation ("All tables are valid"); the error came only when a formula read the table. `validate` now refuses it, naming the table, the column and both lengths, and exits 1. `forge export` still writes it, as columns of different lengths are ranges in a workbook (the Gnumeric suite's fixtures use them), but now warns with the same message. Roadmap T1-VALIDATE-GAPS; `tests/validate_gaps.rs`.
- **A misspelled scalar name was reported as `Unknown column: a.price`, with no suggestion.** It now says `Unknown name: a.price. Did you mean 'a.prce'?` when the name is close to one in the model, as `.asimov/project.yaml` requires. A missing column of a table that exists still says `Unknown column`.
- **`forge calculate` could not write a whole number of about 9.2e18 or more back to the model.** It wrote it as digits alone (`100000000000000000000`), which YAML reads as an integer too large to hold, so the written file did not parse and Forge refused to write any result ("results not written, the file is unchanged"). A model with `x: 10000000000` and `=x * x` failed this way; so did any result such as 6.02e23. A whole number from 1e15 on is written with a decimal point now (`100000000000000000000.0`) and reads back as the same number. No answer was wrong: the calculation refused rather than writing. Found by the new property tests; `tests/large_numbers.rs` and a wider `numbers_read_back_exactly` check it.
- **The CI Test job passed when tests failed.** It ran `cargo test | tee test-output.txt` in GitHub's default shell, `bash -e`, without `pipefail`, so the step's status was `tee`'s. It runs with `shell: bash` now, which sets `pipefail`.
- **The R formula suite could not fail.** `validation/r/validators/r/run_all.sh` ran each validator through `tee`, so it tested `tee`'s exit status, not R's: on rc.23 it printed 121 passed and 15 failed, then "All validators passed", exit 0. It stops at the first failing validator now (`set -o pipefail`), and the check was shown to fail with a deliberately wrong value. The 15 failures were `DATE` and `WORKDAY` checks: since ADR-060 Forge prints a date as text and the R helper expected a serial number; it reads both. 136 of 136 checks pass.
- **Forge did not build on Rust 1.97.0** (8 uses of `Option::map_or_default`, stable only since 1.98, and 14 more in the validation suites). They are `map(..).unwrap_or_default()` now.

### Added
- **`forge mcp --root DIR` and `forge serve --root DIR`** (roadmap T1-MCP-ROOT): every file path a tool or request names must be inside `DIR`. A path is resolved first (`..` and symbolic links followed) and refused unless it is inside, for reading (`file_path`, `yaml_path`, `budget_path`, `actual_path`, an import's workbook) and for writing (an export's workbook, an import's model, results written back). A model that includes a file outside `DIR`, directly, through another include or in any document of a multi-document file, is refused before that file is opened: the parser itself runs the check, at exactly the paths it would read. A link to a file that does not exist yet is refused, as writing it would create the file it points to. A relative path is relative to `DIR`, and the MCP server's instructions tell the agent the folder. Without `--root` nothing changes. `docs/MCP.md` and `SECURITY.md` describe it, including its limit: it checks what requests name, before the command runs, and is not a sandbox. `src/mcp/root_tests.rs`, `src/api/root_tests.rs`.
- **Property tests** (`tests/properties.rs`, the `proptest` crate, roadmap T1-PROPERTIES) for four rules that must hold for any model, on generated models with numbers from 1e-6 to 1e12, negative and zero, and empty cells: `format:` never changes a value; `forge export` then `forge import` gives the same numbers; calculating gives the same output every time, and calculating the file Forge wrote changes nothing; a seeded simulation repeats exactly. A pull request runs about 150 cases from a fixed seed (`PROPTEST_RNG_SEED=1`, about 3 seconds); the weekly workflow runs 1,000 per property from that week's seed, printed so a failure can be replayed.
- **Forge Studio greets a first visit with a welcome card** (ADR-056 addendum): what the page is (a real model, calculated in the browser, nothing sent anywhere) and three tips (change an input, open a formula with Edit, where Grid, YAML and Files lead). Got it removes it for good on that device (a flag in `localStorage`); "Show the welcome tips again" on the Files tab brings it back. It replaces the guided tour parked on 2026-11-13, now that newcomers are trying Studio. `studio/tests/welcome.mjs` covers it.
- **`rust-version = "1.97"`** in Cargo.toml, the same `msrv` in `clippy.toml` (clippy stops suggesting newer APIs), and a CI job that builds on the declared version.

### Changed
- **`forge --help` says Release candidate, not Beta**, as docs/cli/README.md does.
- **Bug-fix rule:** a failing test now comes first for every bug fix (an error, a crash, a wrong message), not only a wrong answer: `.asimov/project.yaml`, CONTRIBUTING.md and the pull request template.
- **Stale numbers and labels corrected:** 1,826 tests and 2 doctests, 1,931 Gnumeric cases (139 by LibreOffice, 55 files, 14 checked against Forge only), `VALIDATION.md`'s CI wording (beta Rust runs weekly, not on every push), the function count in a Cargo.toml comment (203), and the goal-seek block in the README (the command prints 397.04 and 80,000.00).
- **Author lines name Claude plainly** in Cargo.toml (`Claude (Anthropic)`) and 23 ADRs, without the self-given title.
- A committed `__pycache__` file is removed and ignored.

### Removed
- **Three ADRs about work that is not Forge's:** ADR-026 (FPGA acceleration for high-frequency trading), ADR-028 (crystal analysis for DANEEL, never built) and ADR-030 (a go-to-market plan from the Elastic-2.0 period). All three were deferred, not scheduled or superseded. ADR-031 keeps the licence history. No code or behaviour changes.

### Fixed
Wrong answers found by sweeping the statistical, lookup, math and text functions (about 5,900 generated cases) against Gnumeric and LibreOffice; each now gives what both engines give, or what LibreOffice and Excel's documentation give where Gnumeric differs. Cases in `validation/gnumeric/tests/edge/edge_text_lookup_sweep.yaml`; the sweep is in `validation/sweep/`.
- **Wildcards were read as plain text.** `*` (any run of characters), `?` (one character) and `~` (the next character itself) now work in the criteria of `COUNTIF`, `SUMIF`, `AVERAGEIF`, `COUNTIFS`, `SUMIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS` (also after `=` and `<>`), in `MATCH` and `VLOOKUP` with an exact match, in `SEARCH`, and in `XMATCH` and `XLOOKUP` with match mode 2. `COUNTIF(names, "b*")` counted only a cell holding `b*`. A pattern matches text only, never a number or an empty cell, as in Excel.
- **`XLOOKUP` ignored its search mode**: `-1` (from the last) found the first match. `XMATCH` and `XLOOKUP` now share one search, and the binary search modes 2 and -2 are read (on sorted values they find what a search from the first finds) instead of being errors.
- **`FIND` and `SEARCH` counted bytes, not characters**: `FIND("γ", "αβγ")` was 5, and a start inside a character such as `FIND("β", "αβγ", 2)` crashed Forge. A start below 1 is #VALUE!, as it was not.
- **`REPLACE` with a start past the end of the text crashed Forge**; it adds the new text at the end, as Excel does.
- **`LEFT`, `RIGHT`, `MID`, `REPT`, `REPLACE` and `SUBSTITUTE` accepted a negative count or a position below 1** and gave text; they are #VALUE!. `REPT` longer than Excel's 32,767 characters is #VALUE! too.
- **`ROUND`, `ROUNDUP`, `ROUNDDOWN` and `TRUNC` rounded the binary value**: `ROUND(1.005, 2)` was 1.00, `ROUNDDOWN(4.35, 2)` 4.34 and `ROUNDUP(0.1 + 0.2, 1)` 0.4. They round the value to 15 significant digits first, as Excel does (1.01, 4.35, 0.3). `FLOOR`, `CEILING` and `MROUND` do the same with their quotient (`FLOOR(0.3, 0.1)` was 0.2).
- **`FLOOR` and `CEILING` of a positive number with a negative significance gave a number**; it is #NUM!. `FLOOR` with a significance of 0 is #DIV/0! (it was 0); `CEILING`'s is still 0, as in Excel.
- **A number turned into text kept 17 digits**: `CONCAT(0.1 + 0.2)` was `0.30000000000000004` and `LEN(2/3)` 18. Excel and LibreOffice keep 15 significant digits (`0.3`, 17); a whole number below 1E+16 is written in full and a larger one as `1E+20`.
- **`CONCAT` of a column wrote `[a, , b, c]`**; it joins the values (`abc`).
- **`VALUE` read `inf` and `nan` as numbers, and `1,2,3` as 123**, and refused `50%`, `$1,000`, `(5)`, `5-`, `2024-01-15` and `12:30`. It now reads what Excel reads in an English locale and nothing else.
- **`MATCH` with a fractional match type** is cut to a whole number, as LibreOffice does (0.5 is an exact match).

These are wrong answers fixed, so by docs/STABILITY.md the two weeks before a stable release start again from the release that carries them.

## [10.0.0-rc.23] - 2026-11-14

Eight wrong answers in date and financial functions fixed, plus a Studio fix for the decimal comma. They are wrong answers, so by docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-11-28.

### Fixed
Wrong answers found by sweeping the 45 date and financial functions (7,959 generated cases) against Gnumeric and LibreOffice; each now gives what both engines give, or what Excel's documentation says where they differ. Cases in `validation/gnumeric/tests/edge/edge_date_finance_sweep.yaml`; the sweep is in `validation/sweep/`.
- **`NETWORKDAYS` and `WORKDAY` ignored their holidays.** The third argument was accepted and dropped, so a range with holidays counted them as working days. A date, a day number or a column of them is read now; empty cells are skipped.
- **`WEEKDAY` with return type 11 to 17 answered as type 1**, and any other unknown type did too. Types 11 to 17 start the week on Monday to Sunday; other types are #NUM!.
- **`DATEDIF(start, end, "YM")` gave 0 instead of 11** when the end was in the same calendar month as the start, on an earlier day, a year later (2023-01-30 to 2024-01-01).
- **`DATE` with a year from 0 to 1899 used that year**: `DATE(99, 1, 1)` was the year 99. Excel adds 1900 (Microsoft's example: `DATE(108, 1, 2)` is 2008-01-02). A year below 0 or above 9999, or a date after 9999-12-31, is #NUM!.
- **`TIME` past 24 hours gave more than a day** (`TIME(25, 0, 0)` was 1.0417): it starts the day again, as Excel does (0.0417). A negative time is #NUM!.
- **`EFFECT` and `NOMINAL` used a fractional number of periods per year**; Excel truncates it (`EFFECT(0.05, 2.7)` is `EFFECT(0.05, 2)`).
- **`IPMT` and `PPMT` at a rate of 0 accepted a period outside 1 to nper**; it is #NUM!, as at any other rate.
- **`DDB` gave 0 for a period after the life**; it is #NUM!.

These are wrong answers fixed, so by docs/STABILITY.md the two weeks before a stable release start again from the release that carries them.

### Fixed
- **Forge Studio read a decimal comma as a thousands separator**: `0,03` typed on a card was 3, not 0.03, with no warning, on a phone set to French. A comma is now a decimal mark (`0,03`, `3,5`, `4,5 %`) except in the shapes that are thousands (`1,250` is 1250 as before, `1,234,567`, `1.234,56` and `1 234,5` with a space or no-break space). A group that does not fit, such as `1,2,3,4`, is refused instead of read. `studio/tests/format.mjs` and `layout.mjs` cover it.

## [10.0.0-rc.22] - 2026-11-13

`YEARFRAC` with basis 0, from the last day of February to a 31st, gives the answer of Gnumeric, LibreOffice and the algorithm Microsoft confirmed for Excel (not yet checked in Excel itself), and the command line and the MCP tools agree on dates. The fix is to a wrong answer, so by docs/STABILITY.md the two weeks before a stable release start again from this release: no earlier than 2026-11-27.

### Added
- **Studio's `formats.mjs` test** checks that the bagel's and the forecast's formatted numbers on the cards and in the grid are the text Forge gives, with the values unchanged. It runs in CI.

### Changed
- **`examples/rolling-forecast` uses `format:`** (ADR-061): revenue with thousands separators, variances and the volume, mix and price split with a shortfall in parentheses, `share_of_year` as `0.0%`. No number changes: `forge calculate` gives the same output as before, byte for byte, and `tests/demo_examples.rs` passes. A period column does not take a `format:` yet (`months.month.format` is refused), so the months keep their ISO dates.
- **`examples/rolling-forecast` has `format:` on more of its numbers**: units (`#,##0`), prices (`#,##0.00`), growth rates (`0.0%`), the budget by month, the year to date, the actuals so far and the last actual (`d mmm yyyy`). Its numbers are the same.

### Fixed
- **The CI job that regenerates `docs/FUNCTIONS.md` failed when `main` moved while it ran** (after a release). It runs one at a time and rebases and retries its push now.
- **`YEARFRAC` with basis 0, from the last day of February to a 31st, was one day short.** `YEARFRAC(DATE(2026,2,28), DATE(2026,12,31), 0)` gave 0.8333 (300/360, the NASD rule) and gives 0.8361 (301/360) now, as Gnumeric and LibreOffice do, and as the algorithm Microsoft confirmed matches Excel's `YEARFRAC` (D. A. Wheeler, OASIS office-formula list, 2008). Microsoft's `YEARFRAC` page warns that basis 0 "may return an incorrect result" for this start. No other pair of dates changes. `PRICEDISC`, `YIELDDISC` and `ACCRINT` keep the NASD count: an Excel check of `PRICEDISC` on month ends (2026-11-06) agrees with it, and nothing published says Excel's security functions share `YEARFRAC`'s exception. A wrong answer fixed, so the two weeks before a stable release start again from the release that carries it (docs/STABILITY.md).
- **`forge sensitivity` with one date input did not refuse it.** It printed an error on every row, then "Sensitivity analysis complete", and exited 0. It stops with the message the two-input form and the other analysis commands give, and a failing exit code (ADR-060).
- **The MCP tools `forge_compare` and `forge_scenarios` gave a date as its day number** (`46326`), where `forge_calculate` and `forge compare --format json` give `"2026-10-31"`. They give the text now (ADR-060).
- **Help and schema text said 5.4.0 was only for a date as a scalar.** `forge schema`, `forge upgrade --help`, the refusal when `forge upgrade` would go back to an earlier format, and the MCP `forge_schema` description name `format:` (ADR-061) and the empty cell (5.3.0) too.

## [10.0.0-rc.21] - 2026-11-13

A date can be a scalar (ADR-060) and `format:` holds an Excel number format beside `unit:` (ADR-061); both are in model format 5.4.0. Neither fixes a wrong answer, so the stable date stays no earlier than 2026-11-27.

### Changed
- **Forge Studio is at <https://forge.mollendorff.ai/>.** The old address, `mollendorff-ai.github.io/forge/`, redirects there. Models saved in the browser at the old address stay there: save them to Files and open them at the new one. The links in the READMEs point to the new address; the check after each release opens whatever address Pages reports.

### Added
- **`format:` beside `unit:` (ADR-061, model format 5.4.0).** An Excel number-format code that says how a number is shown, never what it is: `price: {value: 16, format: "$#,##0.00"}`, a data column `{value: [...], format: "0%"}`, a formula column `{formula: "=...", format: "#,##0;(#,##0)"}`, a date code on a date (`"mmm yyyy"`). `forge export` writes it into every cell of the scalar or column, and `forge import` reads it back where a column's cells share one (a code Forge does not read, or cells that differ, give a warning and no format). `forge report`'s table and Markdown show the formatted text, its CSV and JSON the value; JSON from `calculate` (MCP, the REST API, forge-wasm) has a `formatted` map beside the values, which do not change; Forge Studio shows what Forge formats and adds no rule of its own where there is a format. Forge accepts only a code it writes as Excel does, measured in Gnumeric 1.12 and LibreOffice 26.2 on 25 codes: a code it does not read (a fourth section, a condition such as `[>1000]`, a locale tag), a date code on a number and a number code on a date are refused with the reason. A model without `format:` exports the workbook it exported before. `examples/bagel` formats its price, its season and its dozens (a scalar, a data column and a formula column) and its margin, and is 5.4.0 now; its numbers do not change. 90 cases in `validation/gnumeric/tests/edge/edge_number_formats.yaml` and `tests/number_formats.rs` check it.
- **A scalar can be a date (ADR-060, model format 5.4.0).** `last_actual: 2026-10-31`, or `value: 2026-10-31` in the mapping form, is a date, read as a cell of a date column is (ADR-054): its day number where a formula reads a number (`=YEAR(last_actual)`, `=last_actual - start`, `">" & last_actual` in a criterion), its text where a formula reads text (`=LEFT(last_actual, 4)` is `2026`, `ISNUMBER` is FALSE). A formula scalar whose value is a date (`=EOMONTH(last_actual, 12)`) is a date too. Dates print as dates in `calculate`, `report`, `compare`, `audit` and Forge Studio (which gives a date input a date field and no slider), are text in JSON (`"2026-10-31"`), and are written back as dates in a 5.4.0 file (as the day number in an older one). `forge export` writes a date cell with the format `yyyy-mm-dd`, set by Forge because Gnumeric and LibreOffice guess the format of a formula cell differently (measured); `forge import` reads a date cell back as a date and writes 5.4.0. A scenario can give a date input another date. A month (`2026-10`), a date before 1900-03-01, an impossible date and `unit:` on a date are refused with what to write; formats before 5.4.0 refuse a date as a scalar and name 5.4.0; `forge upgrade --to 5.4.0` and `forge schema v5.4` exist. `sensitivity`, `goal-seek`, `break-even`, `tornado` and `probability-seek` refuse a date input, and `variance` lists a date among the scalars it does not compare. `examples/rolling-forecast` writes `last_actual: 2026-10-31`; its numbers do not change. 19 cases in `validation/gnumeric/tests/edge/edge_scalar_dates.yaml` and `tests/scalar_dates.rs` check the ADR's table.
- **Forge Studio opens `examples/capex-plan` and `examples/rolling-forecast`** (nine example sets, from seven). The page's tests run on both: the numbers on screen, the grid, the formula edits and the suggestions are checked against what Forge returns for them.

### Changed
- **`TEXT` reads the number formats finance uses** (ADR-061): up to three sections, `positive;negative;zero`, so `TEXT(x, "#,##0;(#,##0)")` is `(1,235)` for -1234.567; a colour in brackets (`[Red]`, no text); `_x` as a space; `*x` as nothing; and trailing commas, each dividing by 1,000 (`0.0,,"M"`). Each was an error and gives what Gnumeric and LibreOffice give now; that changes a model only where an `IFERROR` caught the error.
- **A formula column keeps its metadata.** The long form `{formula: "=...", unit: ..., notes: ...}` dropped its `unit:` and `notes:` when the file was read; they are kept now, and the exported workbook shows them as the column's note, as for a data column.
- **`DATE` gives a date**, as `EDATE`, `EOMONTH`, `WORKDAY` and `TODAY` do (ADR-060). A column or scalar whose formula is a `DATE` is a date: shown as one and exported as a date cell, where it was the day number. Where a number is read nothing changes. Where text is read it is the date's text, as for a date column: `LEFT(DATE(2026, 1, 1), 4)` is `2026` (was `4605`), and `ISNUMBER` of it is FALSE. No example, test or validation case read a `DATE` as text. `forge import` writes a workbook's `=LEFT(DATE(...), 4)` as its value, with a warning, since Excel gives `4605`. Two formulas over a column that holds dates as text (`n/a` among them) are now exported live instead of as values, because the date is compared as its text, which Excel finds equal too: `maturity = DATE(2026, 1, 31)` and `MATCH(DATE(2026, 12, 1), loans.maturity, 0)` (checked in Gnumeric by the existing cases).

### Fixed
- **Forge Studio did not suggest `TRUE` and `FALSE` inside a formula**, only `TRUE(` and `FALSE(`, so the `TRUE` of `=SUMIFS(months.revenue, months.is_actual, TRUE)` in the rolling forecast could not be completed. Found by running the suggestion tests on that example.

## [10.0.0-rc.20] - 2026-11-13

A table column can aggregate a column, of another table or its own (ADR-058), and a column of numbers can hold an empty cell (ADR-059, model format 5.3.0), which does what Excel does with one; `COUNTBLANK` makes 203 functions. Two wrong answers in `forge import` are fixed: an empty cell came in as 0, and a range where Forge reads the row's value came in as a formula with another answer. By docs/STABILITY.md those fixes start the two weeks before a stable release again: from rc.20, no earlier than 2026-11-27. The README and the longer docs are rewritten and shorter.

### Added
- **An empty cell in a column of numbers (ADR-059, model format 5.3.0).** `null` in a column of numbers is an empty cell, as a month that has no actual yet: `actual: [985, 1032, null]`. It does what Excel does with one, as measured in Gnumeric 1.12 and LibreOffice 26.2, which agree on every case: aggregates skip it and count a real 0 (`AVERAGE` of 10, empty, 30, empty, 0 is 13.33); a formula reads it as 0, `""` or FALSE, so `blank + 1` is 1 and `blank = 0` and `blank = ""` are TRUE; `ISBLANK` is TRUE and `ISNUMBER` FALSE; a formula that reads one gives 0, never an empty cell. `COUNTBLANK` is new (203 functions). `MAX`, `MIN` and `SUM` of only empty cells are 0, as in Excel (they were an error and -0). `NPV`, `IRR` and `MIRR` skip an empty cell, as Excel does, which moves the later cash flows a period earlier; `forge audit` warns when one reads a column with one, and `forge functions` says so. `XNPV` and `XIRR` leave out the cash flow with its date (they stopped with "values and dates must have same length"). `forge calculate` keeps the nulls, the JSON output shows `null`, `forge export` writes an empty cell, `forge import` reads one back, and `forge upgrade --to 5.3.0` sets the format. Formats 5.1.0 and 5.2.0 refuse a null and name 5.3.0. A model without null gives the same output as before, byte for byte (checked on every file in `examples/` and `test-data/`). `examples/rolling-forecast` holds null for the months not closed yet, and `is_actual` is `=ISNUMBER(actual_standard_units)`; its numbers do not change. 44 cases in `validation/gnumeric/tests/edge/edge_empty_cells.yaml` and unit tests check the ADR's table. Forge Studio's cards skip the empty cells in their sparkline and range.
- **A table column can aggregate a column: of another table, or its own (ADR-058).** In a row formula an aggregate's range is the whole column and its criterion the row's value, as on a summary sheet in Excel. A table of quarters is `revenue: "=SUMIFS(months.revenue, months.fiscal_quarter, quarter)"`, a share of the total is `=revenue / SUM(revenue)`, and `=PERCENTILE.INC(results.npv, p)` takes a different `p` in each row. This used to stop with "aggregations should be in scalars section". One table of functions and argument positions (`whole_column.rs`) is read by the evaluator, the calculation order and `forge export`, which writes a range as an absolute range; `forge import` reads it back. With several arguments `SUM`, `MAX` and the like still work row by row (`=MAX(0, ebit)`), and a row-count mismatch now says how to aggregate the whole column. A column that aggregates itself is circular, and a column calculated row by row through `PREV` cannot be read whole by its own group. `examples/rolling-forecast` has a table of quarters in place of four scalars written by hand, with each quarter's budget, variance and share of the year. `tests/row_aggregates.rs` checks one case per function against values worked by hand, and 50 new cases in `validation/gnumeric/tests/edge/edge_row_aggregates.yaml` check the exported workbook in Gnumeric and LibreOffice.

### Changed
- **Row lookups and conditional aggregates are faster.** `XLOOKUP`, `MATCH`, `XMATCH`, `INDEX` and `ROWS` in a row formula copied the whole model on every row; they now read the column in place (4,000 rows looking up 4,000: 0.79 s before, 0.26 s now, release build). A criterion of `SUMIF`, `COUNTIFS` and the like is read once per call instead of being turned into text for every value (`SUMIFS` in each of 5,000 rows over 5,000 rows: 1.16 s before this change, 0.47 s).
- **`-x` of a 0 is 0, not -0**, as Excel shows it.
- **`forge import` keeps a share of the total as a formula.** `=A2/SUM($A$2:$A$5)` imports as `=n / SUM(n)`; it was imported as its values.

### Fixed
- **Forge Studio offered nothing inside a formula typed without quotes.** After the strip inserts `formula: `, typing `=fi` left an unquoted formula, and the suggestions of rc.19 only read a quoted one. Both now work, and a `#` ends the formula. `studio/tests/yamlformula.mjs` covers the unquoted case.
- **`forge import` turned an empty cell among numbers into 0 without a word.** Excel skips an empty cell in `AVERAGE`, `COUNT`, `MIN` and the like, so a column of 10, empty, 30, empty, 0 has an average of 13.33 in Excel and had 8 in the imported model. An empty cell is now imported as an empty cell (below), and the model gives Excel's 13.33. A wrong answer fixed, so by docs/STABILITY.md the two weeks before a stable release start again at the release that carries it.
- **`forge import` gave a different answer for a range in an argument Forge reads row by row.** In a workbook not written by Forge, a column such as `=MAX(0, $B$2:$B$6)` or `=NPV(0.1, $B$2:$B$6)` was imported as `=MAX(0, revenue)` or `=NPV(0.1, revenue)`, which Forge calculates from the row's revenue, not the column's: a plausible number, and a different one. Such a column (and one cell where Forge would read the whole column, `=SUM(B2)`) is now imported as its values, with the reason in the warnings. A workbook written by `forge export` never has one. This is a wrong answer fixed, so by docs/STABILITY.md the two weeks before a stable release start again at the release that carries it.

## [10.0.0-rc.19] - 2026-11-12

Twenty-six new functions (202 in all) and two new examples, `rolling-forecast` and `capex-plan`, and Forge Studio suggests names and functions inside a formula in the YAML editor. No wrong answer was fixed since rc.13, so the two-week stable clock of docs/STABILITY.md still runs from rc.13 (no earlier than 2026-11-24).

### Added
- **Forge Studio suggests names and functions inside a formula typed in the YAML editor.** The strip above the editor offered only keys; inside a quoted formula (`formula: "=SU`, or `revenue: "=dozens * re` in a table) it now offers what the cards offer: the names that formula can use, as that formula writes them (a name of its group or table bare, any other as `group.name`, `table.column` or `@file.group.name`), and Forge's functions, taken from Forge and not from a list in the page. The scope comes from where the formula sits in the file, in the main file and in the files it includes. Keys are offered again once the formula is closed. `studio/tests/yamlformula.mjs` types the first three letters of each of the 218 names and functions in the 77 formulas of the examples' model files, at their place in the file, and checks that each is offered and completes to the same word, that nothing is offered after the formula, in a comment or for a plain value, and that the strip in the editor inserts exactly the text.
- **`examples/rolling-forecast`: a rolling forecast for FP&A.** A fiscal year that starts in April, actuals up to October 2026 and a forecast for twelve months after them, two products, a budget looked up month by month, quarters, year to date, the next twelve months, and the variance split into volume, mix and price that add up to it exactly. `tests/demo_examples.rs` checks its numbers against Python, and the exported workbook recalculates to them in Gnumeric. Building it found three gaps, now on the roadmap: a table column cannot aggregate another table (T2-TABLE-AGGREGATES), a number column cannot have an empty cell (T2-MISSING-VALUES), and a scalar cannot be a date (T2-SCALAR-DATES). The README has a paragraph on it.
- 26 functions, 202 in all: `RRI`, `SYD`, `VDB`, `CUMIPMT`, `CUMPRINC`; `SLOPE`, `INTERCEPT`, `RSQ`, `FORECAST`, `FORECAST.LINEAR`, `COVARIANCE.S`, `COVARIANCE.P`; `NORM.DIST`, `NORM.S.DIST`, `NORM.INV`, `NORM.S.INV`; `GEOMEAN`, `PERCENTILE.INC`, `PERCENTILE.EXC`, `QUARTILE.INC`, `QUARTILE.EXC`; `MROUND`, `TEXTJOIN`, `XMATCH`, `WEEKNUM`, `ISOWEEKNUM`. They are checked against Gnumeric, LibreOffice, R and Python (229 cases in `validation/gnumeric`) and export to Excel. Left out on purpose: `TREND` and `GROWTH` (they return arrays); `XMATCH` takes no wildcards and no binary search.
- `examples/capex-plan`: a loan, three depreciation methods and a revenue trend, with a test against Python.

### Changed

- The normal distribution's CDF and PDF no longer go through `statrs`, which is accurate to about 11 digits; Forge's own is accurate to about 15.

## [10.0.0-rc.18] - 2026-11-12

Forge Studio on a phone (the key suggestions sit on the keyboard, Delete takes less room), the validation suites in this repository, and `forge simulate`, `variance`, `sensitivity` and `break-even` printing numbers as the other commands do. No wrong answer was fixed since rc.13, so the two-week stable clock of docs/STABILITY.md still runs from rc.13 (no earlier than 2026-11-24).

### Fixed
- **Forge Studio on a phone: the YAML editor's key suggestions were out of sight, and Delete made every card taller.** Typing at the end of a long file makes the page scroll to keep the caret in view, which took the strip of suggestions (above the editor) off the top of the screen, so on an iPhone nothing seemed to be offered. While the editor has the focus the strip is now docked at the bottom of what is visible, on the keyboard (on a wide screen it stays where it was). Delete on the Model tab is a small bin beside the slider, or beside a result's name, instead of a row of its own, so a screen shows about a third more cards. The confirmation still asks before anything is deleted. `studio/tests/keys.mjs` now checks that the strip is docked, sits on a keyboard of 344 px, takes a tap, and goes back when the editor loses the focus (it fails without the change).
- **`LOG(number, base)` works, and `MODE` exists.** `LOG` took one argument, so Excel's `=LOG(8, 2)` stopped with "requires 1 argument(s), got 2"; the base is now optional (10 without it), and a base of 1 or less than 0 is an error as in Excel. `MODE` and `MODE.SNGL` return the most frequent value, the first met when several tie, and an error (Excel's #N/A) when none repeats. `STDEV`, `STDEV.P`, `VAR` and `VAR.P` always worked but were missing from `forge functions` and the MCP list: all six are listed now (176 functions, from 169). 14 new cases in the Gnumeric suite check them against Gnumeric. A new test fails when a function in the list is unknown to `forge export`.

### Added
- **The two validation suites are in this repository** (ADR-057): forge-e2e-gnumeric in `validation/gnumeric` and forge-e2e-r in `validation/r`, with their history. The Validation workflow runs the suites of the commit it builds, so a change to the engine and to a suite is one pull request (#161 needed two) and nothing outside Forge changes what its CI does. Their lint and unit tests run in CI, which forge-e2e-r never had. A new check, Expected values, fails a pull request that changes or removes an expected value of the suites unless its title says `changes expected values`. The Validation workflow also runs on `main` after a merge that changes the engine, `Cargo.toml` or a suite. The two old repositories are to be archived once it runs green there.

### Changed
- **`forge simulate`, `forge variance` and `forge sensitivity` print numbers as `forge report` does.** `simulate` printed `2731555.7601` and `variance` `386827.449538`; they now print `2,731,555.76` and `386,827.45`, and the sensitivity table is as wide as its names and numbers, so its header lines up. `forge sensitivity --format json` prints the numbers at their 15 significant digits for programs that read it (the table is not made for that).
- **`forge break-even` has a header of its own** and no longer says "Goal Seek" under "Break-Even Analysis"; a time horizon of one prints `1 year`.
- **`forge import` says which included files it wrote** beside the model (`Included files: costs.yaml`), in the `included_files` field of the JSON result too.

## [10.0.0-rc.17] - 2026-11-12

The YAML editor in Forge Studio suggests the keys of the model format, Studio downloads 20% less, and `forge scenarios`, `simulate --seek`, `decision-tree` and `real-options` print numbers as the other commands do. A workbook's cached text is stored as text, and CI no longer lets one hung run block the release. The Grid tab, which the rc.16 tag already contained, is now listed under rc.16. The two-week stable clock of docs/STABILITY.md is unchanged, still from rc.13 (no earlier than 2026-11-24).

### Added
- **Forge Studio suggests the keys of the model format in the YAML editor** (roadmap S12). A strip above the editor offers the keys that fit where the caret is (`value:`, `unit:`, `formula:`, `better:`, `notes:` under a scalar; `file:` and `as:` in an include; `probability:`, `description:` and `scalars:` in a scenario; the sections of the model at the top), and a tap inserts exactly the key. The keys are not a list in the page: they come from the JSON Schema Forge returns for the file's own format version (the `schema` tool, for the version in `_forge_version`), read through its references, alternatives and if/then/else, so they follow the format when it changes. Nothing is offered after a colon, inside a formula or text, or in a comment, and where the schema describes nothing (the sections it leaves to the commands that read them, such as `bootstrap` and `decision_tree`) nothing is offered. `studio/tests/keys.mjs` types the first two letters of each of the 162 documented keys in the examples' 16 files (formats 5.1.0 and 5.2.0) at their place in the file, and checks that each is offered, that only the schema's keys are offered, and that the strip inserts exactly the key; it fails when list items are not understood.

### Changed
- **`forge import` reads every `PREV` back as `forge export` wrote it.** A column whose `PREV` was part of a larger formula (`PREV(closing, loan.principal) * (1 + loan.rate) + x`) came back as `IF(ROW() = 1, ...)`, the same calculation written differently, and one that read two rows up (`PREV(x, 0, 2)`) came back as values. The first rows of the column are lined up with the later ones to give the `PREV`, which is kept only if it gives every first row as the workbook holds it. A running balance built by hand in Excel still comes in as `IF(ROW() = 1, ...)` (roadmap T3-IMPORT-PREV, ADR-053).
- **A formula that gives text keeps that text in an exported workbook.** The workbook stored `TEXT(n, "000")` = `010` as the number 10, and the words `TRUE` and `FALSE` as booleans, in the cached result a viewer shows without recalculating (Quick Look, iOS Files). Excel recalculated and was right; those viewers were not. The text is now stored as text. Adds the `zip` crate to the `excel` feature (already in the build through the workbook writer and reader).
- **Forge Studio downloads 20% less: Forge's WebAssembly is built for size.** A new `wasm` profile (opt-level `s`, otherwise the release profile) builds forge-wasm for the page and for CI. The module goes from 2.32 MB to 1.86 MB gzipped, as GitHub Pages serves it (6.6 MB to 5.4 MB unpacked), with the same speed: on the bagel example, a 10,000-run simulation takes 1.79 s against 1.62 s and calculate and tornado are faster (measured in Node on 2026-11-11). opt-level `z` would save 31% but makes that simulation 64% slower, and `wasm-opt -Oz` on top saves 0.2%, so neither is used. The WebAssembly answers equal the native ones on every case (`forge-wasm/tests/node/compare.mjs`), and CI now fails if the module grows past 2.0 MB gzipped.
- **`forge scenarios`, `forge simulate --seek`, `forge decision-tree` and `forge real-options` print numbers as `forge report`, `goal-seek` and `tornado` do.** They each had their own rule: a scenario's values to six decimals (`786.320362`, `24176.715596`), a probability seek's solution as `18.324083`, and money as `$61500.00` and `$-117000.00`. Values now have two decimals and thousands separators (`786.32`, `24,176.72`), a number under 1 keeps four significant digits (`0.002033`), the seek's solution is `18.32`, and money is `$61,500.00`, with the sign before the dollar sign (`-$117,000.00`). The rule of thumb and the recommendation of `real-options` say `$198,000` and `$4,605`, not `$198000` and `$4605`. JSON, YAML and `--output` files keep the numbers, to 15 significant digits. Nothing the validation suites read changes: they parse JSON, and the one table they read from text (`forge sensitivity`) is not touched. This does not move the stable date (no number changes, only how it is shown).

### Fixed
- **A CI run that hangs on `main` no longer holds up the ones after it, or the release.** The change of #145 gave every push to `main` the same concurrency group, so a run whose job hung (on 2026-11-11 the WebAssembly build of the rc.16 merge sat "in progress" for an hour, a runner problem at GitHub) kept every later run "pending", Auto Release included, and rc.16 was not tagged. Pull requests still cancel their older runs; every other run now has a group of its own. Every CI job also has a time limit (15 to 45 minutes; GitHub's default is six hours), so a hung job fails and can be run again.
- **Auto Release falls back to the API when GitHub refuses the tag push.** For rc.16 GitHub refused `git push` of the tag ("refusing to allow a GitHub App to create or update workflow `.github/workflows/ci.yml` without `workflows` permission") although the commit was already on `main` and rc.14 and rc.15 had gone through. The tag is then made through the API, which makes a ref to a commit GitHub already has.

## [10.0.0-rc.16] - 2026-11-11

Forge Studio works offline and can be added to the Home Screen, and adds and deletes model elements on its cards. No wrong answer was fixed since rc.13, so the two-week stable clock of docs/STABILITY.md still runs from rc.13 (no earlier than 2026-11-24).

### Added
- **Forge Studio has a Grid tab: the model as a spreadsheet reads it** (roadmap S11, ADR-056 addendum). Each table is shown as rows and columns, with the column's one formula under its name in the heading, and the scalars as a list with their formulas; the numbers are Forge's, in the scenario that is applied, formatted as on the cards. It is read-only: a tap on a cell or a heading shows its value and formula, and "Show its card" opens the Model tab at the card, where editing stays. On a phone the row labels and the headings stay in view while the table scrolls inside its card. `studio/tests/grid.mjs` compares each of the 2,385 cells and 155 scalars of the examples with what Forge returns (and with a scenario applied), the heading formulas, the formula a tap shows, and that the card is brought into view.
- **Forge Studio suggests names and functions while a formula is typed** (roadmap S10). In the formula field of a card, and in the form that adds an element, a strip above the field offers what the word being typed could be: the names of the model as the formula would write them (a name of the same group or table bare, any other as `group.name`, `table.column` or `@file.group.name`), then Forge's functions (with their syntax in the tooltip). A tap inserts exactly the suggestion's text and the keyboard stays. The names come from the model as Forge reads it and the functions from Forge's own list (the 169 of the `functions` tool), not from a list in the page, so a function Forge does not have is never offered. `studio/tests/suggest.mjs` types the first three letters of each of the 328 names and functions in the 113 formulas of the examples, and checks that each is offered and completes to the same word, that only Forge's functions are offered, that nothing is offered inside a text or for a number, and that a formula built with the strip is saved as typed.

### Added
- **Forge Studio adds and deletes model elements on its cards** (roadmap S9, ADR-056 addendum). Each group of inputs and results has an Add button for a new input (a number, with an optional unit) or a new formula, and each table one for a new column calculated by a formula; every input, formula and column has a Delete button, with a confirmation. The new lines are written at the end of the group, in the indentation and the style the file already uses, and a deletion removes the element's lines and nothing else (a comment above it stays). As for editing a formula, the change is kept only when the model still validates and Forge reads back exactly the model before with that one element added or gone; a name already in the model, a formula Forge refuses, or deleting an input other formulas use shows Forge's message, and the file is as it was. `studio/tests/elements.mjs` adds an input and a formula to every group, and a column to every table, of every example (64 elements in 7 sets), deletes each again, and checks byte for byte that only the new lines appeared and that the file came back; `studio/tests/text.mjs` covers the ways a file is written (indentation, block sequences, comments, units that need quotes, the top level).

- **Forge Studio works offline and can be added to the Home Screen.** Once Forge is running, the page keeps all its files (the page, Forge's WebAssembly, the examples) on the device with a service worker, so it opens and calculates with no connection, in a hospital, a tunnel or a plane. On an iPhone, Share, Add to Home Screen puts it on the Home Screen with its own icon and opens it without Safari's bars (`manifest.webmanifest`, `apple-touch-icon.png`). A new release is a new cache, taken over only when Studio is next opened after being closed, so the page and Forge always come from the same release. `studio/tests/offline.mjs` checks in CI, on the WebAssembly build, that every file of the site is kept, that with the connection cut the page opens in the same state as online with no failed request, and that a later release replaces the cache.
- **Eight posts in `docs/posts/`, one question each, answered with the examples.** The price that makes the bagel year pay (15.97 on the plan, 18.32 for a four-in-five chance), which months lose money, the second shop now or a pop-up first, the slow week (rain or roadwork), what waiting a year on the lease is worth, how sure an average day is, what 300 more a month does to a mortgage, and where October's money went. Each post runs the command on a file in `examples/` and shows what Forge printed; `tests/posts.rs` runs those commands and fails if a post stops matching the output. Writing them found a misleading line in `examples/bagel/README.md`: July and August (rows 9 and 10) are the months that reliably make money, not July to September. No behaviour of Forge changes, so this does not move the stable date.

## [10.0.0-rc.15] - 2026-11-11

The Excel workbook in Forge Studio, saving to Files and iCloud Drive, and numbers with at most 15 significant digits everywhere Forge writes or prints them. No wrong answer was fixed since rc.13 (the rounding changes how a number is shown, not its value to 15 digits), so the two-week stable clock of docs/STABILITY.md still runs from rc.13 (no earlier than 2026-11-24).

### Added
- **Forge Studio saves to Files and iCloud Drive.** On the Files tab, Save opens the share sheet with the model's files (the main one and the files it includes), and the workbook's Save does the same with the `.xlsx` `forge export` writes; on an iPhone or iPad, Save to Files puts them in iCloud Drive or any folder. Where a browser cannot share files, they are downloaded as before. Safari opens the share sheet only while it is handling the tap, so the workbook is made when the Files tab opens and shared at once. `studio/tests/save.mjs` checks with a recording share sheet that the right files are shared, that the workbook is `forge export`'s part by part, and that both calls happen within the tap (a wait for anything outside it fails the test).
- **Excel export and import in Forge Studio** (roadmap S8-EXCEL-IN-BROWSER). The Files tab downloads the model as the workbook `forge export` writes, and opens an `.xlsx` file, which Forge imports into a model as `forge import` does. `rust_xlsxwriter` and `calamine` build for the browser (with `rust_xlsxwriter`'s `wasm` feature, so a workbook's creation time comes from the browser's clock), and `forge-wasm` gains the tools `export` and `import`. The workbook Studio downloads for the bagel and mortgage examples is the one `forge export` writes: the same parts, each the same byte for byte, apart from the time it was made, to the second, in `docProps/core.xml`; made in the same second, the two files are equal byte for byte. `studio/tests/excel.mjs` checks this in CI on the WebAssembly build, and that `forge export`'s bagel workbook, opened in Studio, calculates to `year.profit` 786.32.
- **`ExcelImporter::from_bytes`, `export_bytes_core` and `import_text_core`**: a workbook read from memory, and export and import without files, with the same workbook, model and warnings as `forge export` and `forge import` (a test imports the same workbook from a file and from its bytes and compares). They build with the `excel` feature alone, without the command line.

### Changed
- **Numbers Forge writes or prints have at most 15 significant digits, as in Excel, so binary rounding noise no longer shows.** `forge calculate` stored `418.3299999999999` for a sum of prices that is 418.33, and `2170.9700000000003`; the bagel dry run printed `year.worst_month_profit = -7935.533406400002`. The engine calculates in full `f64` precision, about 17 digits, and the last one or two are noise from binary fractions (`0.1 + 0.2` is `0.30000000000000004`). Excel calculates the same way and shows 15 digits. Forge now does too, at its edges only: the values `forge calculate` writes into a file, the terminal output of `calculate` and `compare`, `csv` and `json` of `forge report` and `forge compare`, the `--output` files (JSON or YAML) of `scenarios`, `simulate`, `decision-tree`, `real-options`, `tornado`, `bootstrap`, `bayesian` and `variance`, the YAML `forge import` writes, and the MCP and REST API results. One function does it, `core::precision::to_15_digits`, and `core::precision::Rounded` for serialised results. The calculation is not rounded: a formula still gets every digit of the one before, so no result changes by more than one part in 10^15. Exported `.xlsx` files keep full precision, as Excel's own files do. `examples/quota_forecast.yaml` and `examples/scenarios.yaml`, the two examples that store results, now store them to 15 digits. `tests/float_noise.rs` fails if a value stored in `examples/` has more than 15 digits, if calculating any example writes or returns one, or if the bagel dry run prints the noise again; it also checks that the engine still keeps the noise between formulas (`(14.11 + 404.22) - 418.33` is 5.68e-14, not 0). This is not a wrong answer under docs/STABILITY.md (the numbers were right to 15 digits), so it does not move the stable date.

### Fixed
- **A new push to a pull request cancels the CI and Validation runs it supersedes.** Both workflows now share a concurrency group per pull request with `cancel-in-progress` for pull requests only, so a rebase or a fix push no longer leaves the old run using up the 20 concurrent jobs of the Free plan. Runs on `main` are never cancelled.
- **`forge --version` says which commit a build came from.** A build of main said `forge 10.0.0-rc.11`, the same as the release, though it had code the release did not, so a bug report could not say which code it came from. A build of any commit other than a release now says `forge 10.0.0-rc.13 (a8ec1db)`, or `(a8ec1db, modified)` with uncommitted changes; a release, a crates.io build and any build without Git history say the plain version, as before. It is text read at build time by `build.rs`, not a `-dev` version in `Cargo.toml`: Auto Release tags a version change, so a `-dev` version on main would publish a release for every merge. The release workflow sets `FORGE_RELEASE` as well, and the install checks that compare `forge --version` with the version still pass.
- **The MCP tool `forge_export` without a path did not say which formulas it wrote as values.** Exported to a file, it lists each formula Excel cannot express that was written as its value; exported to memory (`excel_base64`), it listed only whether the model calculates. Both now give the same warnings.
- **Forge Studio was not published after rc.14.** The Pages workflow waited for the Release workflow to finish (`workflow_run`), but a release started by Auto Release runs with GitHub's own token, and its end starts no other workflow. The Release workflow now starts the Pages workflow itself, with the release's tag, once the GitHub release exists.

## [10.0.0-rc.14] - 2026-11-11

The first release with Forge Studio, a web page that runs Forge itself in the browser and is published on GitHub Pages with each release (ADR-055, ADR-056). No wrong answer was fixed since rc.13, so the two-week stable clock of docs/STABILITY.md still runs from rc.13 (no earlier than 2026-11-24). The command line, MCP and the REST API give the same results; `forge compare`, `forge goal-seek` and `forge tornado` print their tables differently (below).

### Added
- **A formula can be edited on its card in Forge Studio** (roadmap S7-CARD-FORMULAS): scalars, table columns and the formulas of included files have an Edit button. The new formula is written into its one line of the YAML, in the way the file already writes it (`"=..."`, `'=...'`, plain, `{formula: ...}` or a `formula:` line), keeping the key, a comment and the rest of a flow mapping; plain text that YAML would misread is put in double quotes. It is kept only when Forge accepts it: the model validates (for a model with distributions, a ten-run simulation evaluates every formula), and Forge reads back exactly the formula typed and nothing else changed. Otherwise Forge's message is shown and the file is as it was. `studio/tests/formulas.mjs` changes every formula of every example on its card (113 in 7 sets) and checks byte for byte that only its line changed, by the two parentheses added, and that four invalid formulas are refused with Forge's message and no change; `studio/tests/text.mjs` covers the spellings the examples lack (comments after a formula, flow mappings, quoting).
- **Forge Studio colours formulas with the VS Code extension's rules, from one copy** (roadmap S6-HIGHLIGHT-ONE-SOURCE, ADR-056 decision 4): the build reads the patterns of `editors/vscode/syntaxes/forge-formula.injection.json`, in their order, into `formula-rules.json`, and the editor uses them as they are (matching as TextMate does: the earliest match, then the first rule). The hand-made copy this replaces had drifted in three places: an extra `@` allowed inside an included name, a number could start inside a name, and a function name had no word boundary before it. `studio/tests/highlight.mjs` fails when the built rules differ from the grammar's patterns or their order, when the grammar gains a scope Studio has no colour for or a pattern JavaScript cannot run, when highlighting any YAML file of `examples/` (26 files, 222 formulas) changes the text once its tags are removed, or when a formula does not get the grammar's classes. Only the colour of each scope and the YAML around formulas (keys, comments, strings) are Studio's own.
- **Forge Studio puts the YAML and the cards side by side on wide screens** (roadmap S5-SPLIT-VIEW, ADR-056 decision 3). Above 900 px the editor is on the left and Model, Analyze, Tools and Files on the right, each side scrolling on its own, with a divider that can be dragged (or moved with the arrow keys) and buttons to hide either side; the width and the choice are kept in the browser. Forge reads the editor's text as it is typed, after a pause, so a number typed there changes its card, and a number changed on a card shows in the editor. Below 900 px nothing changes: one view at a time, tabs at the bottom. `studio/tests/layout.mjs` checks in CI that no view scrolls sideways at 320 px, and at 1440 x 900 that typing in the editor changes the card, a card changes the editor, the divider moves and either side hides; it saves screenshots at 390 x 844 and 1440 x 900 in light and dark as the `studio-screenshots` artifact.
- **Forge Studio is published on GitHub Pages after each release** (roadmap S4-PAGES, ADR-056 decision 6): the workflow `pages.yml` follows the Release workflow, builds `forge-wasm` and Studio at the release's tag, deploys them, and then opens the published address in a headless browser and checks that the page shows that release's version and the bagel example's `year.profit` 786.32 (`studio/tests/live.mjs`). It can also be started by hand with a tag to publish a release that already happened. Pull requests still only build Studio as an artifact. Pages is switched on once, in the repository's settings (Source: GitHub Actions); until then the deploy step fails and nothing else is affected.
- **Forge Studio, in `studio/`** (roadmap S3-STUDIO-PORT, ADR-056): a phone-first web page that opens the repository's examples (bagel, mortgage, monthly plan, DCF, household, rentals, starter) and shows each model as cards, with scenarios, goal seek and break-even, a tornado, simulation with a seed, budget against actual, the 20 MCP tools run on the open model, and a YAML editor whose formula colours follow the VS Code extension. Every number comes from Forge through `forge-wasm`, in a background worker: the page reads no YAML and calculates nothing (`studio/tests/no-engine.mjs`), and changing an input on a card changes that line of the YAML and nothing else. In CI a headless browser opens each example and checks that every scalar on screen is `forge calculate`'s for that model, and the same with a scenario applied (`studio/tests/screen.mjs`). The mockup's JavaScript engine, which matched Forge on the examples but was a second engine (ADR-055), is not carried in. Not published yet (S4). See studio/README.md.
- **`model`, a forge-wasm tool for Studio**: the model as read, before calculation, with each scalar's input value or formula, each table's columns in the file's order, and the included files' scalars.
- **Forge's tools in WebAssembly** (roadmap S2-FORGE-WASM, ADR-055): a crate `forge-wasm` in this repository's workspace, not published, for Forge Studio (ADR-056). One function, `call(tool, request)`, takes the model's files and a tool's arguments as JSON and answers with that tool's result: validate, calculate, audit, scenarios, compare, goal seek, break-even, sensitivity, tornado, simulate, probability seek, variance, report, decision tree, real options, bootstrap, Bayesian networks, functions, examples and schema. Each runs the same core function as the command line and MCP. Every case in `forge-wasm/tests/cases.json` (31, all on `examples/`) gives the same answer from files in memory as from disk, and CI compares the WebAssembly build's answers with the native ones. The module's size is in that job's summary. See forge-wasm/README.md.
- **`parser::with_files_in_memory(files, f)`**: inside `f`, `parse_model` and the commands' core functions read the given files instead of the disk, includes too. `parser::read_model_text` reads one file that way. `mollendorff_forge::VERSION` is Forge's version.

### Changed
- **The commands' core functions build without the `cli` feature** (`calculate_core`, `simulate_core` and the rest), so the browser runs the same code as the command line. Watch, update, export and import still need `cli`; writing a variance or simulation report to `.xlsx` needs `excel` and says so without it. `colored` is no longer optional. The command line's output is unchanged.
- **The engine builds without the command line, the servers and Excel** (roadmap S1-CORE-NO-OS, ADR-055), the first step towards running Forge in a browser. A new default feature, `cli`, holds the command line, the MCP server, the REST API and Excel (`excel`); `cargo build --lib --no-default-features` builds the parser, the calculator and the analysis engines alone, and CI builds that for `wasm32-unknown-unknown`. `cargo install mollendorff-forge`, `cargo build` and the release binaries are unchanged: on every example, the same 74 commands (calculate, validate, scenarios, simulate, export and the rest) gave the same output before and after, apart from timings, file paths and the workbook's creation time.
- **A model can be read from memory**: `parser::parse_model_text(name, text, files)` takes the main model's text and the texts of the files it includes, by the path written in `_includes`, and reads nothing from disk. It gives the same model and the same results as `parse_model` on the same files, including an include of an include (tests in `src/parser/memory_tests.rs`).
- **`jsonschema` no longer fetches schemas over HTTP.** Forge's schemas are built in and never referred to the web, so nothing changes for a model; Cargo.lock loses 54 crates of HTTP and TLS code.
- **`forge compare` fits its table to the terminal, and takes `--format table|csv|json|markdown`.** With eight scenarios and long names, the header ran the names together (`rent_1500_prosupport_not_recognized`) and a long scalar name such as `bankruptcy.monthly_surplus_payment` pushed its values out of their columns: every column was 20 or 15 characters, padded with the colour codes counted in. Each column now takes its width from what it holds, with two spaces between columns. A table wider than the terminal (`COLUMNS`, or the terminal's width; a file or a pipe is not wrapped) is printed in blocks of columns that fit, one row per scalar, or one row per scenario when that needs fewer blocks. The numbers follow `forge report`'s rule (`1,450.00`, whole numbers whole, an input as written, so `27637.935076` is `27,637.94`), and the scalars come in the model's order, as in the MCP tool, instead of alphabetical. `csv` and `json` print the numbers at full precision and nothing else; `json` is the MCP tool's result. The formats share `forge report`'s code.
- **A scenario with `scalars` and no `probability` was refused with an error about something else, and `forge compare --help` showed one form only.** Removing `probability` from a scenario with `description` and `scalars` gave `'scenarios.rent_1100.description' must be a number, not the text ...`, because the file was then read as the flat form. `forge compare` weighs nothing and needs no probability, so the full form is now accepted without it (the schemas of 5.0.0, 5.1.0 and 5.2.0 are widened; the model format does not change, and a misspelt `probabilty` is still caught). `forge scenarios` does weigh by it and now says `scenario 'optimistic' has no probability` and that they must sum to 1, where it said `missing field`. `forge compare --help` shows the flat and the full form (one of them for all the scenarios of a file), and an output copied from a run.
- **Numbers in the output of `forge goal-seek` and `forge tornado` follow `forge report`'s rule, and `forge compare` prints the scenarios' descriptions.** The solution of a goal-seek printed as `living.rent = 1148.273882`, a tornado bar as `swing 0.18` They now print two decimals and thousands separators (`397.04`, `80,000.00`, `-1,125,000.00`) and a number under 1 keeps four significant digits (`swing 0.063`, not `0.06`). JSON and files keep the raw values. The `description` of a scenario (the full form) was read and dropped: `forge compare` prints it in a legend below the table (a list in Markdown), and the JSON result, which is the MCP tool's, has a `descriptions` field when a scenario has one.

### Fixed
- **Forge Studio no longer shows an exchange rate of 1.38 as 138%.** It decided a number was a percentage from its name alone (rate, growth, margin, share, pct, percent) for any value up to 5, so `exchange_rate 1.38` showed 138%, `hourly_rate 4.5` 450% and `margin 3` 300%, while `renewal_increase 0.04` showed 0.04. The numbers underneath were Forge's and right; the display was not. Now the model's unit decides: `%`, `percent`, `percentage` or `pct` shows the value (a fraction, as `VARIANCE_PCT` gives it) as a percentage, and any other unit never does. With no unit, the name decides by whole words (so `corporate_tax` is no longer read as a rate), now also `increase`, `inflation` and `wacc`, and only for values of 1 or less. One function, `isPercent` in `studio/format.js`, drives every card, hint, slider, table, report and analysis. On the examples nothing that was a percentage stops being one; the rent increases of the rentals example and the DCF's WACC now show as percentages. A percentage typed into a field ("4.5 %") is read as hundredths, 0.045, instead of being written as 4.5.
- **Forge Studio can change an input written with a negative exponent or in hex.** An input such as `1e-5`, `1.5E+3` or `0x10` gave "Not changed": the card's pattern did not have every number Forge reads. It now has the ones Forge accepts (a sign, a point, an exponent, 0x, 0o and 0b integers), in all three ways an input is written. `1_000`, `.inf` and `1,000` are not numbers to Forge, so they stay out.
- **The bagel example's `payback_months` is `first_year_return`.** In the base case `year.payback_months` was 1,449.79, about 120 years, and negative when the year lost money, so `forge scenarios` reported a range of -67.28 to 1,449.79 with an expected value of 717.79: a negative payback and an average of paybacks mean nothing. A payback that says "never" has to be an error or text, and `forge scenarios` and `compare` cannot carry either (the first one fails with `result is not a number`). The scalar is now the first year's profit divided by the fit-out (`year.first_year_return`, 0.83% in the base case, -17.8% under the flour shock), which is defined whatever the profit and can be weighed by probability. `bagel.yaml`, `actual.yaml` and `bagel_simulate.yaml` change; the engine does not. The tornado output in the README is the real output, with the separators of the last release.

## [10.0.0-rc.13] - 2026-11-10

One more wrong answer in `forge export` fixed, so the two-week stable clock of docs/STABILITY.md restarts here (no earlier than 2026-11-24).

### Fixed
- **`forge export` wrote formulas over text that looks like a number as they were, and Excel reads such text its own way.** With `s: ["5", "apple", "2", "x"]`: `SUM(t.s)` was 7 in Forge and 0 in Gnumeric and LibreOffice, `COUNTIF(t.s, ">3")` 1 and 0, and `IFERROR(IF(s > 3, 1, 0), -1)` 1, -1, 0, -1 in Forge and 1 in every row in both (Excel puts any text above every number). The same held for a column of months (`2026-01`) compared with a date. A formula that reads a number from text with a digit in it, that orders text with `<`, `>`, `<=` or `>=`, or that reads a number from text made in the formula (`LEFT(code, 2) * 1`), is now written as its values, with a warning; one that reads text as text stays a formula, and so does a column of words read as numbers (nothing, in both). `forge import` applies the same rule to a workbook's own formulas. Forge's own results do not change. A wrong answer under docs/STABILITY.md: the next release candidate restarts the two-week clock (ADR-054, decision 6, amended; roadmap T1-TEXT-NUMBERS).
- **`forge functions` listed six names a formula cannot call.** `Y`, `M`, `D`, `YD`, `YM` and `MD` are the units of `DATEDIF(a, b, "YD")`, not functions: `=YD(a, b)` was an unknown function. The list, the MCP `forge_functions` tool and every count are now 169, of which six are FP&A-native. A test calls every listed function by name. It also found that `=IRR()` with no arguments panicked; it now says `IRR requires cash flows` (roadmap T1-FUNCTION-LIST).
- **`forge import` said "Import Complete" and said nothing about two things it could not keep.** A column of numbers with text in it (`n/a`, a note) came in with 0 in those cells; the warning now names them (`orders.amount: ... A3 (n/a), A5 (see note) ... imported as 0`). A column that reads its own total, a share of the total `=A2/SUM($A$2:$A$5)`, came in as a column formula that `forge calculate` refuses (`aggregations should be in scalars section`); it is now imported as the values the workbook shows, with a warning, and the model calculates to those values (roadmap T1-IMPORT-MIXED, T1-IMPORT-AGGREGATE).
- **`forge export` of a model that does not calculate said "Export Complete" and nothing else.** The formulas were then written without results, and what a formula column holds is known only from the results (ADR-054): `next: =EDATE(d, 1)` and `y4: =LEFT(next, 4)` were written as `=LEFT(B2, 4)`, 4608 in Excel where Forge, once the model calculates, holds 2026. The export still writes the file and exits 0, now with a warning that names the calculation's error (`Exported, but not checked` in the command; the first entry of `warnings` in the MCP tool, which has a new `warnings` field on the in-memory export too) (roadmap T1-EXPORT-UNCALCULATED).

## [10.0.0-rc.12] - 2026-11-10

Twelfth release candidate, for wrong answers in `forge export` and `forge import` found while making dates real dates in Excel (ADR-054, below). Under docs/STABILITY.md that restarts the two-week clock: the stable release is no earlier than 2026-11-24. It is also the first release with `forge report`, the starter model, dates as real dates in Excel, and installation with Homebrew or cargo-binstall; the README described the first three before they were published. Known and not fixed: text that is a number is read as a number where Excel reads text (roadmap T1-TEXT-NUMBERS), which restarts the clock again when it is fixed.

### Fixed
Found while making dates real dates in Excel (ADR-054). Each was a wrong answer under docs/STABILITY.md, so the next release candidate restarts the two-week clock.
- **Formulas over a date column gave other answers in Excel than in Forge.** `forge export` wrote a date as text, and Excel does not read text as Forge reads a date. With four dates in `t.d`: `=IF(d > DATE(2026, 6, 1), 1, 0)` was 0, 0, 1, 0 in Forge and 1, 1, 1, 1 in Gnumeric and LibreOffice (text is greater than any number there); `=MIN(t.d)`, `=MAX(t.d)` and `=SUM(t.d)` were the day numbers in Forge and 0 in both; `=COUNT(t.d)` 4 and 0; `=YEAR(MAX(t.d))` 2026 and 1899; `=SUMPRODUCT((t.d > DATE(2026, 2, 1)) * t.v)` 90 and 100; `=IF(EDATE(d, 0) = d, 1, 0)` 1 and 0. Dates are now written as dates, and all of these agree.
- **`+` joined text**: `"5" + 1` was `"51"` (Excel: 6), a date plus a day was `"2026-01-311"` (Excel: the next day), and `forge export` wrote both as `+`. `+` now adds, as in Excel: text that is a number or a date is that number, and other text is `#VALUE!` with a message that names `&` and `CONCAT`.
- **A date was not always a date in Forge's own calculation.** `MAX(d, DATE(2026, 6, 1))` in a row ignored the date `d` (so did `MIN`, `SUM` and `AVERAGE`), and `COUNT(d, e, n)` counted only the number, though the same functions over a column counted dates. `COUNTIF(t.d, ">2026-02-01")` and the other criteria with `>`, `<`, `>=`, `<=` matched no date. `d = DATE(2026, 1, 31)` was FALSE for that date. A date is now its day number wherever a number is read, and equal to it.
- **`TEXT` with a format it did not know gave a wrong string**: `TEXT(d, "yyyy")` was `"46053"`, `TEXT(1234.5, "#,##0.00")` was `"1234.50"`, `TEXT(1.2345, "0.000")` was `"1.234"` (Excel: `1.235`). `TEXT` now reads a defined part of Excel's format codes (digits `0` and `#`, a point, `,` between digits, `%`, `E+00`, literals, and dates with `yyyy`, `mmm`, `dddd`...), checked on 51 formats against Gnumeric and LibreOffice; any other code is an error that says which part is not read.
- **`forge import` read a date cell as text of its day number** (`"46053"`), dropped a date in a scalar's cell, and wrote 0 for a date in a column of numbers. A date cell is a date now, and a date-time or a time is Excel's number.
- **`forge import` read a formula over dates held as text as Forge reads dates.** In a workbook with `2026-01-31` in text cells, `=IF(A2 > DATE(2026, 6, 1), 1, 0)` is 1 in every row in Gnumeric and LibreOffice (text is greater than any number, which is Excel's rule too). It was imported as `=IF(d > DATE(2026, 6, 1), 1, 0)`, which Forge calculates as 0, 1, 1 for January, July and December. It is now imported as the values the workbook holds, with a warning.

### Added
- **Dates are dates in Excel** (T3-EXPORT-DATES, ADR-054). A column in which every value is a date from 1900-03-01 on, typed in or calculated (`EDATE(d, 1)`, a period column, `TODAY()`), is written as date cells: charts, filters and pivots see dates. Each formula reads a date the way Forge reads it there: the cell where a number is read; the date's text where text is read (`=LEFT(d, 4)` is written `=LEFT(TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + DAY(A2), "0000-00-00"), 4)`, which gives `2026` in any language of Excel, as `TEXT(A2, "yyyy-mm-dd")` does not); `DATE(2026, 6, 1)` for a date written in the formula, also in a criterion (`">" & DATE(2026, 2, 1)`). A date read in a way that has no rule is written as values with a warning, never guessed. Months (`2026-01`), dates before 1900-03-01 and columns that mix dates with other text (`n/a` in some rows) stay text; a formula that reads a number from such a column (`YEAR(maturity)`, `maturity > DATE(2026, 6, 1)`, `MAX(loans.maturity)`) is written as its values with a warning, because Excel reads text there, and one that reads its text (`maturity = "n/a"`, `LEFT(maturity, 4)`) stays a formula. 68 new forge-e2e-gnumeric cases (`edge_real_dates.yaml`), with expected values from the same calculation in Python, are recalculated by Gnumeric (66) and LibreOffice (2). Not checked in Excel.
- **`&` joins text**, as in Excel: `=name & "-" & d`. It binds less than `+` and more than a comparison.
- **`forge import` reads a workbook's dates and the formulas over them.** A date cell comes in as `2026-01-31`, whatever format Excel showed it in. A formula is read only if it is the same calculation in Forge: Forge's own exported forms come back as the formulas they were (`=LEFT(d, 4)`, `=d > "2026-06-01"`, `=COUNTIF(t.d, ">2026-02-01")`), `=A2 + 30` shown as a date comes in as the number it is, and a workbook's own `=LEFT(A2, 4)` on a date cell (`4605` in Excel, `2026` in Forge) is imported as its values, with a warning. So is a formula that reads a number from dates held as text (`2026-01-31` in a text cell, as every Forge before this one wrote them): `=IF(A2 > DATE(2026, 6, 1), 1, 0)` is 1 in every row in a spreadsheet, where text is greater than any number, and was imported as a comparison of dates. A column that only reads the row above comes back as `PREV(value, first)`, as it was written (part of T3-IMPORT-PREV).
- **Install with Homebrew or cargo-binstall** (T3-DIST). This repository is a Homebrew tap: `brew tap mollendorff-ai/forge https://github.com/mollendorff-ai/forge` then `brew install mollendorff-ai/forge/forge` installs the prebuilt binary of the release on macOS and Linux. `Formula/forge.rb` is written by `scripts/homebrew-formula.sh` from the release's checksums, and the Release workflow rewrites and commits it after each release. `cargo binstall mollendorff-forge` downloads the release's archive instead of building, from the first release after rc.11 (crates.io carries the metadata from then on). A new Install workflow runs `brew install` (macOS, Linux) and `cargo binstall` (macOS, Linux, Windows) and checks that `forge --version` names the version: on a pull request that changes the packaging, from the formula and metadata of the pull request; after each release, as a user would, from the tap and from crates.io.
- **`forge report`** (T2-REPORT): a calculated model's scalars side by side, one row per group and one column per key, so comparing options needs no script. Groups with the same keys share a table, others get their own, in file order; inputs come before formulas. `--group`, `--keys`, `--no-inputs`, and `--format table|csv|json|markdown`: Markdown is a pipe table to paste into a document, CSV and JSON keep full precision. In a table, numbers have two decimals and thousands separators, and a number under 1 keeps four significant digits (a rate of 0.0479 is not shown as 0.05). `report` reads the values `forge calculate` wrote: it never calculates or writes the file, and a formula without a value is shown as `—` and named in a note on standard error. docs/REPORT.md. It is one of the commands docs/STABILITY.md keeps within 10.x.
- **`examples/options/compare-options.yaml`** (T2-COMPARE-EXAMPLE): five invented rental units with the same keys, measured against a take-home pay, for the flow `forge calculate` then `forge report --format markdown`. Its numbers go through `calculate` and `report` in `tests/demo_examples.rs` and equal the same calculation in Python.
- **A first model to start from** (T2-FIRST-MODEL): `forge examples starter` (and the MCP `forge_examples` tool, name `starter`) is a model with a group of scalars written `{formula: "=..."}` and a table with bare `"=..."` column formulas, each with a one-line comment saying why; it calculates as it is. docs/EXAMPLES.md opens with "Your first model": the two rules every first model breaks (`_forge_version` is the format version, not Forge's; a formula in a group of scalars is a mapping), then the starter, whose output the doc test checks. The MCP server's instructions say the same in one sentence.

### Changed
- **`forge report` shows whole numbers without decimals.** A column whose values are all whole prints `1,700`, `3`, `0` in `table` and `markdown`; one fractional value in a column keeps the decimals for every cell of it, so a column never mixes `3` and `3.50`. An input is shown as written where the usual rules would round it (`0.14975`, not `0.1498`). `csv` and `json` are unchanged. `--no-inputs` and `--keys` say in their help that they exclude each other, and `--help` and docs/REPORT.md say that `--keys` narrows a wide table. No hint is printed for a table wider than the terminal: the width is not known without a new dependency.
- **The starter says that a column cannot reduce a column** (T2-FIRST-MODEL). A fresh agent given only `forge examples starter` and asked for a five-plan comparison failed its first run: it put `MIN(plans.total_cost)` in a table column ("aggregations should be in scalars section"). The starter now has a column that reads a scalar total (`share_of_revenue: "=revenue / totals.revenue"`) and a comment on the rule, and "Your first model" has it as a third rule. Three fresh agents given the new starter and three different tasks (five car loans, a six-product shop, four job offers) each wrote a model that calculated on the first run.
- An unsupported `_forge_version` now ends with the line to write: `` write `_forge_version: "5.1.0"` for a new model (`"5.2.0"` if a table has a period column), or start from `forge examples starter` ``.

## [10.0.0-rc.11] - 2026-11-10

Eleventh release candidate, for two wrong answers in `forge import` (a running balance built in Excel came in as another formula; Excel's `ROW()` and `COLUMN()` were read as Forge's). Under docs/STABILITY.md that restarts the two-week clock: the stable release is no earlier than 2026-11-24. It also adds `PREV`, period columns and model format 5.2.0 (ADR-053).

### Fixed
- **`forge import` took the formula of the first data row for the whole column.** A running balance built in Excel (`=A2`, then `=B2+A3`, `=B3+A4`: 100, 150, 175) was imported as `balance: =amount` and calculated 100, 50, 25, without a warning. Import now reads every row. A column is a row formula only if every row holds the same formula; a column whose first row holds one formula and every other row another, which may read the row above, comes in as `=IF(ROW() = 1, amount, PREV(balance, 0) + amount)`; any other column of differing formulas is imported as its values, with a warning. This is a wrong answer under docs/STABILITY.md, so the next release candidate restarts the two-week clock.
- **`forge import` read Excel's `ROW()` and `COLUMN()` as Forge's**, which count differently: `=ROW()*A2` in a table gave 40, 90, 160 in Excel and 20, 60, 120 after import. Excel's `ROW()` in a table is now read as `(ROW() + 1)`, and a formula that uses a function Forge defines differently from Excel (`COLUMN`, `ROW` of a reference, `VLOOKUP`, `HLOOKUP`, `OFFSET`, `INDIRECT`, `NOW`, `UNIQUE`, `SORT`, `FILTER`, `SEQUENCE`, `RANDARRAY`) is imported as its value, with a warning. `forge export` already refused to write those; import did not refuse to read them.

### Added
- **Periods and the row above** (T2-TIME, ADR-053). Three things a table over time needed:
  - **`PREV(value, first, [back])`** reads the row above in a row formula: `opening: "=PREV(closing, loan.principal)"`, a running total `=PREV(total, 0) + amount`, growth `=PREV(sales * 1.01, 100)`. `first` is what the first row gets and is required; `back` reads further up. Columns that read each other through `PREV` (an opening and a closing balance) are calculated together, row by row; within a row a cycle is still an error, and so is a cycle through a scalar or another table. A model without `PREV` is calculated in the order it always was: 56 of the 62 outputs of the comparison corpus are byte for byte those of rc.10, the other six being the three examples that changed and three error messages that now list format 5.2.0.
  - **A period column**, `month: {start: 2026-12, count: 300, unit: month}`, is the column of the dates the periods start on (`day`, `week`, `month`, `quarter`, `year`), and gives the table its rows. It is an ordinary date column for `YEAR`, `MONTH` and `INDEX`.
  - **`ROW()`**, the number of the row, is now exported as `(ROW() - 1)` instead of as a value.
- **Model format 5.2.0**: 5.1.0 plus the period column, and nothing else. 5.1.0 and 5.0.0 files are unchanged and stay valid; a file needs 5.2.0 only if a table has a period column, and one that has it under an older version is told so. `forge schema v5.2`, `forge upgrade --to 5.2.0` (a 5.1.0 file only changes its version line). `schema/forge.schema.json` is one schema for editors that checks a file against the schema of the format it names; the VS Code extension (4.1.0) bundles it, and its test validates the examples of both formats and a mistaken period column with yaml-language-server.
- **`forge export` writes `PREV` as cells that read the row above** (`=('loan'!$B$2)` in the first row, `=(G2)` in the next), the way a schedule is built by hand, so it needs nothing Excel 2007 lacks.
- **Three examples**, each checked against the same calculation in Python (`tests/demo_examples.rs`): `examples/mortgage` now holds the loan month by month for 300 months (payment 247 is the last, in June 2047; its interest equals the closed form's, and its balances match a Python loop in months 1, 12, 60, 120, 246 and 247), `examples/periods/monthly_plan.yaml` (growth, seasons, running cash) and `examples/periods/dcf.yaml` (a five-year valuation). Gnumeric and LibreOffice recalculate the three exported workbooks to the same numbers. 14 new forge-e2e-gnumeric cases on `PREV`, `ROW()` and a period column, with expected values worked out by hand, are recalculated by Gnumeric. 175 functions.

### Changed
- The DCF model in the README uses a period column and `PREV`; it calculates to the same numbers as before, in the base case, the `bull` scenario and the sensitivity table.

## [10.0.0-rc.10] - 2026-11-09

Tenth release candidate, for one wrong answer: `forge export` gave a column shorter than its table the table's rows, so `ROWS` and `INDEX` over it gave other results in Excel than in Forge. Under docs/STABILITY.md that restarts the two-week clock: the stable release is no earlier than 2026-11-23. It also writes `LET`, `LAMBDA` called at once, `COUNTUNIQUE` and `TODAY` as Excel formulas, and forge-e2e-gnumeric now recalculates in LibreOffice the 68 cases Gnumeric cannot read.

### Fixed
- **`forge export` gave a column shorter than its table the table's rows.** In `d: {long: [1, 2, 3, 4, 5], short: [7, 8]}`, `ROWS(d.short)` is 2 in Forge and was written as `ROWS('d'!$B$2:$B$6)`, which is 5 in Excel; `INDEX(d.short, ROWS(d.short))` read an empty cell (0 in Gnumeric, 8 in Forge), and the new `COUNTUNIQUE` form counted the empty cells. A column's range now ends at its own last value. Found when LibreOffice counted 8 distinct values in a column of 8 with a repeat (forge-e2e-gnumeric `countunique_small_set`); a new test checks the formula written. This is a wrong answer under docs/STABILITY.md, so the next release candidate restarts the two-week clock.

### Added
- **`forge export` writes `LET`, a `LAMBDA` called where it is written, `COUNTUNIQUE` and `TODAY` as Excel formulas** (T2-EXPORT-LET); they were values, so those cells did not follow their inputs in Excel. `LET` keeps its names, stored as Excel stores them (`_xlpm.x`). `LAMBDA(p, r, n, p * (1 + r)^n)(1000, 0.05, 10)` is written as the `LET` that computes the same (the values first, then the body), which Excel 2021 can also read; a name Excel refuses (`r`, `c`, `x1`), one used twice in the formula, or one that is also a value the formula reads gets `_` added (`r_`), and a `LET` that is a whole value or calculation of another is merged into it. `COUNTUNIQUE` of a column in a scalar is `ROWS(UNIQUE(range))` for numbers and an `EXACT` count for text, since Excel's `UNIQUE` ignores case and Forge does not. `TODAY()` is written where its result is a number; a table column of `TODAY()`, which is text in Forge, stays values. `forge import` reads all of them back (a `LAMBDA` as its `LET`, the two `COUNTUNIQUE` forms as `COUNTUNIQUE`).
- **forge-e2e-gnumeric recalculates in LibreOffice what Gnumeric cannot read.** A case with a `libreoffice` key (the reason) is recalculated by LibreOffice 24.8 or later, run with a profile that recalculates every formula when the file is loaded. 68 cases moved there and pass: the 32 `LET`, `LAMBDA` and `COUNTUNIQUE` cases, 24 `DATEDIF`, 4 `XLOOKUP`, 5 `ISFORMULA`, a comparison at 15 digits and two financial results where Gnumeric differs from Excel. The 4 `TODAY` cases are now recalculated by Gnumeric. Of the 40 cases checked against Forge only, 4 remain: `PRICEDISC` and `ACCRINT` results checked by hand in Excel, where LibreOffice 26.2 agrees with Gnumeric and not with Excel. `test_today_year` expected 2026, so it would have failed from 2027; it checks a range of years now. The Validation workflow installs LibreOffice from noble-backports (Ubuntu 24.04 has 24.2, without `LET`).

## [10.0.0-rc.9] - 2026-11-09

Ninth release candidate: new functions, commands and editor support since rc.8, and no wrong answer, so the two-week clock in docs/STABILITY.md keeps running from rc.8 (stable no earlier than 2026-11-23). Highlights: `SUMPRODUCT`, table columns read from included files (`@prices.list.per_kg`), error messages that say what is wrong and where, a schema that reads a model the way Forge does, a VS Code extension that works without a server, and worked examples (mortgage, household budget) checked against independent calculations.

### Added
- **A security policy** (`SECURITY.md`): how to report a vulnerability privately (security@mollendorff.ai or GitHub's private reporting), which versions get fixes (the latest release only), what to expect (a reply within 14 days, best effort) and what is in scope. GitHub now shows it under the repository's Security tab.
- **`SUMPRODUCT`** (T2-SUMPRODUCT): `=SUMPRODUCT(orders.qty, orders.price)` multiplies 1 to 255 arrays element by element and adds up, the way Excel does: text in an array counts as 0, and arrays of different lengths are an error that names both lengths (`#VALUE!` in Excel). It also takes one array, or a computed one: `SUMPRODUCT((orders.region = "N") * orders.qty * orders.price)`. `forge export` writes it as `SUMPRODUCT` over the columns' ranges, so it follows its inputs in Excel; Gnumeric recalculates the five new forge-e2e-gnumeric cases (two, one and three arrays, a text column, a condition times columns) and they match. 174 functions. A unit test that expected it to be unknown is now one that checks its result.
- **Table columns from included files** (T2-INCLUDE-COLUMNS): `@prices.list.per_kg` reads the column `per_kg` of the table `list` of the file included `as: prices`, with its formula columns calculated, so a price list or a rate curve can live in a file of its own. In a row formula it pairs row by row with the formula's own table; a column of another length is an error that names both files, both lengths and what to use instead (`INDEX(@prices.list.per_kg, n)` reads one row whatever the lengths). `forge export` writes the included table to its sheet (`prices.list`) with its formulas, and a formula that reads one of its columns as a reference to that sheet (the same row, or the whole column in an aggregate), so changing a price in Excel changes the results; they were values. `forge import` puts the table back in the included file instead of turning it into a table of the main model (`pricesprices`), and keeps an existing included file only if its tables, as well as its scalars, calculate to the workbook's values. `forge audit` follows such a column into its file. Six new forge-e2e-gnumeric cases (an aggregate of an included column and of an included formula column, a row formula reading one, `INDEX`, `INDEX`/`MATCH` on an included text column, a column times an included column) are recalculated by Gnumeric and pass, as do the other 1,341.

### Changed
- **A model that does not fit its format says what is wrong, where** (T2-SCHEMA-MESSAGES). A misspelt `formla:` used to give `{"payment":{"formla":"=principal * 2"},"principal":450000,...} is not valid under any of the schemas listed in the 'anyOf' keyword`; it now gives `'loan.payment.formla': there is no key 'formla' here. Did you mean 'formula'?` and the keys a scalar has. Each problem is one line with its key path and what is expected: a text where a number belongs, a column that mixes numbers and text, a formula without its `=`, a number in a table of lists, a value outside its range or its list of choices, a misspelt section (`_includs`) or scenario key (`probabilty`), and a bare formula where a scalar belongs, with how to write it. At most ten are listed. A 1.0.0 model with tables gets its own message first instead of the schema's.
- **The 5.1.0 schema reads a model the way Forge does** (ADR-051): each top-level mapping is one scalar, a table or a group of scalars by the parser's rules, in its order, and is checked only as that, instead of passing if any reading fitted. Editors using yaml-language-server now mark the misspelt key, not the valid scalar beside it (the extension's test checks this). Compared with the previous schema on 20,945 models (every model of this repository and the two validation repositories, as they are and with 400 mutations each: misspelt and deleted keys, text, lists, numbers, booleans and empty values in place of values, mixed lists, formulas without `=`), the verdict is the same for 20,939. The other 6 were accepted before and are errors now, each because Forge read it differently from the reading the schema had accepted (next entry). The 5.0.0 schema is unchanged; Forge's messages for it pick the reading that got furthest, as above.

### Fixed
- The VS Code extension highlighted `: =` inside quoted text as a formula (`why: "found in cases: =SUM(a, b) fails"`): the rule for unquoted formulas also ran inside quoted strings. Each kind of string now has its own injection grammar, and a quote escaped inside a string does not start a formula. Five exact checks cover it, and the grammar test, which found it in the roadmap, only treats a line as a formula where a YAML value starts.
- **Two kinds of 5.1.0 model lost part of themselves without a word.** `single: {value: 3, doubled: {formula: "=value * 2"}}` was accepted by the schema as a group, and read by Forge as one scalar, so `doubled` was dropped; `max_amount: {formula: 3}` gave no scalar at all. (A third kind, `{year: {formula: "=1"}, revenue: "=..."}`, passed the schema as a table but Forge already refused it as a group with a bare formula; the schema now agrees.) The first two are errors now, from the schema, and reading a mapping as one scalar also refuses a key it does not have, a `value` that is not a number and a `formula` that is not text, whatever the format. No number came out wrong: what was dropped was missing from the results, and a formula that used it failed.

### Changed
- **The VS Code extension works without a server, and the Zed extension is gone** (T2-EDITORS). Both started a `forge-lsp` binary that was removed in 2025 (ADR-005), so neither worked. `editors/vscode` is now declarative, with no code: it injects formula highlighting into VS Code's own YAML grammar, so any YAML value that starts with `=` shows its functions, names, `@include` values, numbers and text, and the file keeps everything VS Code's YAML support does for it; and it applies the 5.1.0 schema to `*.forge.yaml` files through Red Hat's YAML extension. A new CI job tokenizes every YAML file of the repository with VS Code's YAML grammar (from a pinned commit), with and without the injection: nothing outside a formula changes, every one of the 703 formula lines is recognised and every piece of a formula gets a scope. The same job validates every example with yaml-language-server 2.0.0 against the bundled schema (no diagnostics; a model with a misspelt key and a text value gets one on each line) and packages the extension with `vsce`. A Zed extension can only highlight formulas in a language of its own, which would lose Zed's YAML language server, so Zed users get the schema through Zed's settings instead (schema/README.md).
- **The README opens with what the examples answer**: the extra mortgage payment that saves 80,000 of interest, the price that gives the bagel shop an 80% chance of a profitable year with what drives it, and where the household's October went, each with the command's real output. The tornado in the README was an illustration with made-up numbers; it is the bagel model's now, and a test checks its five swings against the Python model, as another checks the mortgage's goal seek against SciPy. A new "Editors" section says what each editor gets. `schema/README.md` was rewritten: it pointed editors at the 5.0.0 schema, promised formula highlighting from the YAML extension, and documented a `forge validate-schema` command and a `--skip-schema-validation` flag that do not exist.

### Fixed
- **`forge calculate --help` and `forge validate --help` described includes wrongly**: an `includes:` section (a schema error; it is `_includes:`), a calculation that "updates ALL files in the chain" (only the file given is written), and a validation that fails if "any included file has stale values" (only the files given are checked). They now say what happens and how to check an included file (`forge validate model.yaml costs.yaml`). `forge watch --help` said it watches the included files; it watches every `.yaml` file in the model's folder.

### Added
- **Two more example models of the kind people have** (T2-DEMOS), built through the MCP tools, each with a README and a test against an outside calculation. `examples/mortgage`: 450,000 at 4.79% compounded semi-annually over 25 years, and 300 more a month; the payment (2,563.69), the 247 payments, the last one (42.25), the interest saved (64,596.88) and the first year's interest and principal match a month-by-month amortisation loop in Python, and the exported workbook recalculated by Gnumeric gives the same values. `examples/household`: a monthly budget and what was spent, for `forge variance`; the totals, directions and the eight alerts are asserted. With `examples/bagel` (a small business's first year with an included costs file), these are listed in the README. Each calculates in under a second, also in a debug build.

### Changed
- **`forge variance` takes the group into account when it decides whether higher is better**. Building the household example showed that `income.salary` was marked better lower (from the word "salary"), so a pay rise was unfavourable, and `income.side_work` had no direction. Everything under `expenses`, `costs`, `spending` and similar groups is now better lower, a salary, wage or interest under `income`, `revenue` or similar is better higher, and any other name under them takes the group's direction when its own words say nothing. An explicit `better:` still comes first. FEATURES.md gives the order.
- The variance table is as wide as the longest name; a long name pushed its row's columns out of line.
- The MCP `forge_variance` tool, given no actual model, said "Either file_path or content is required"; it now names `actual_path or actual_content` (and the same for the budget).

### Fixed
- **`forge audit` stopped at the first table column and showed included values as "Unknown"** (T2-AUDIT). On the bagel model, `audit year.profit` showed one line, `months.profit`. It now follows every formula down to the inputs, resolving names the way the calculator does (bare names in a row formula are columns of the same table; a scalar formula's own group first), and shows calculated values (columns as `12 rows: first … last`). Values of included files show their value, formula and file, and are followed inside the file and into the files it includes. Function names such as `NPV` were listed as unknown dependencies; they are no longer dependencies. A node that repeats is expanded once. A table column can be audited (`months.profit`), a stale value in the file is reported, and a model that does not calculate says why. Every formula scalar of every example now audits without an unresolved name.
- **`forge export --help`, `forge import --help` and `forge schema --help` described Forge as it was in 2025**: export "only works with v1.0.0 array models", import keeps formulas "as Excel syntax" until a "Phase 4.3", and schema listed two versions. They now describe what the commands do.

### Changed
- **`forge export` writes Forge's own variance and break-even functions as live Excel formulas** (T2-EXPORT-FORGE-FUNCTIONS): `VARIANCE`, `VARIANCE_PCT`, `VARIANCE_STATUS`, `BREAKEVEN_UNITS` and `BREAKEVEN_REVENUE` become the Excel expression that computes the same, so changing a price or a budget in Excel changes the result. They were written as frozen values. Where Forge gives an error (a margin of zero or less), Excel gives #N/A. The 23 forge-e2e-gnumeric cases that skipped Gnumeric for them are now recalculated by Gnumeric, with 11 new edge cases (zero and negative budgets, the threshold boundary, `"cost"`, a margin above 1); all agree. The examples recalculate with 0 mismatches in an independent engine.

### Added
- **`forge simulate --seek "P(year.profit > 0) = 0.8" --vary price_per_dozen --min 14 --max 24`** (T2-SIM-MORE) finds the value of one input at which an output meets a threshold with a given probability: on the bagel model, a price of 18.32 a dozen for the year to make money in 80% of runs. Every value tried sees the same draws, and bisection finds where the probability first reaches the goal; a goal not crossed in the range is an error that gives the probability at each end. Checked against numpy: with profit linear in the price, the answer is just above the 800th lowest of the 1,000 runs' break-even prices. The MCP tool takes `seek`, `vary`, `min` and `max`.
- **A table column as a simulation output** (`variable: months.profit`): one result per row, printed as a table with each row's mean, P10, P50, P90 and thresholds. It was an error ("has no calculated value"). On the bagel model, November, January and February lose money in every run.
- **`expected_shortfall: [5, 10]`**: the mean of the worst 5% and 10% of runs (the highest results when the variable has `better: lower`).
- A correlation between an input of an included file and one of the model is tested (it worked; the rank correlation that results is 0.58 for 0.6, as the Gaussian copula gives).

### Fixed
- An output that names nothing in the model is an error that says so before the simulation runs, instead of failing at the first iteration with "has no calculated value". FEATURES.md said `iterations` could be 1 in the file; the schema requires at least 100 (`-n` accepts any count).

### Changed
- **`forge simulate` is about 11 times faster** (T2-SIM-SPEED): 5,000 runs of the bagel model take 0.55 seconds instead of 6.3 (median of five runs each), with byte-identical results for the same seed. The formulas are parsed, checked and ordered once for the whole simulation (`CalcPlan`, shared by every iteration and keyed by a fingerprint of the model's names and formulas, so a different model never reuses it); the values a formula can read are kept up to date as cells are calculated instead of being rebuilt for every formula and copied for every row; and name lookups during evaluation use a fixed fast hash. Every calculation benefits a little; the output of `calculate`, `tornado`, `scenarios`, `sensitivity`, `goal-seek` and `break-even` on every example and test-data model is unchanged byte for byte.
- Library: `EvalContext.scalars` and `.tables` are `NameMap`s (a `HashMap` with `foldhash`'s fixed hasher) instead of std `HashMap`s, and `ArrayCalculator::new` is no longer `const`.

### Added
- **`forge simulate` says what drives each output** (T1-SCEN-SIM). Every sampled input is ranked by its Spearman rank correlation with each output, printed under the output and returned in JSON, YAML, the Excel workbook and the MCP tool. On the bagel model, opening demand drives the year's profit most (+0.84) and the uncertain flour price least (-0.09). FEATURES.md had promised this as `sensitivity: true`, which was an error.
- **Several thresholds per output**: `thresholds: ["> 0", "> 20000"]`, next to the single `threshold`, reported in the order written.
- **`forge simulate --scenario name`** (and `scenario` in the MCP tool) applies a scenario's overrides first; an override of an `MC.*` input fixes it.
- **`MC.*` inputs in an included file**, sampled as `@costs.ingredients.flour_per_kg`. They were an "Unknown function" error. `examples/bagel/costs_risk.yaml` makes the flour price and the wage uncertain and reads the other costs from `costs.yaml`.
- Checked outside Forge: on `examples/bagel/bagel_simulate.yaml`, a numpy re-implementation of the model gives Forge's outputs from Forge's own input samples to 1e-10, and numpy and `scipy.stats.spearmanr` give the thresholds and drivers Forge reports (asserted in `tests/bagel_example.rs`).

### Fixed
- **Outputs and thresholds of `forge simulate` came out in an order that could change between runs** (hash maps) in the YAML output and the workbook; they follow the configuration now.
- **The Monte Carlo section of FEATURES.md described settings that are errors** (`thresholds: [0, 100000]` as numbers, `sensitivity: true`, `histogram: true`, `bins`), bare `=MC.Normal(...)` strings, a `forge monte-carlo` command, scenarios with `MC.*` formulas inside them (a schema error), and an unsourced performance table. It was rewritten from the code with an example whose output is real. The `forge simulate --help` example had the same bare strings and called Latin hypercube sampling "5x faster"; docs/MCP.md offered a `random` sampling that does not exist.

### Changed
- **The project's own description is true again** (T1-PROJECT-TRUTH, T1-USE-AGAIN). Every page in docs/architecture was checked against the code. The pages that describe a design Forge no longer has (01 to 05, and the architecture half of 00) carry a dated note saying what changed and where to look; 30 ADRs got a dated note, and 11 a corrected status (five testing ADRs were never built; ADR-031 is the license in force, not superseded). The API page described a server open to every origin with no authentication; its configuration and security sections were rewritten from the code. `.asimov/project.yaml` lists the stack from Cargo.toml, and each convention says what enforces it: `tests/conventions.rs` checks file length and `partial_cmp().unwrap()`, and a new pull request template asks for the rest (changelog entry, a failing test for a wrong answer, an example with outside numbers for a new command). `src/mcp/server.rs` was over the 1,500-line limit; its tests moved to `server_tests.rs`. `make test-integration` ran a test that did not exist, and tests/README.md described a repository that was split in two.

## [10.0.0-rc.8] - 2026-11-08

Eighth release candidate, for two wrong answers found while making the Gnumeric check honest: `POWER(0, 0)` and `POW(0, 0)` gave 1 instead of #NUM!, and `ADDRESS` gave addresses Excel does not (`$A$0` for row 0, `R2C3` for R1C1 relative forms, no sheet name). Under docs/STABILITY.md that restarts the two-week clock: the stable release is no earlier than 2026-11-23. The export also writes 12 more functions as Excel formulas, and forge-e2e-gnumeric now fails any case Gnumeric did not calculate unless it says why.

### Fixed
- **`POWER(0, 0)` and `POW(0, 0)` gave 1.** Excel gives #NUM!, and so did Forge's own `0^0`. The functions now compute exactly like `^`: 0^0 and a negative base with a fractional exponent are #NUM!, and 0 to a negative power is #DIV/0! (`POWER(0, -1)` was #NUM!).
- **`ADDRESS` gave addresses Excel does not.** A row outside 1 to 1,048,576 gave text such as `$A$0`, and an `abs_num` outside 1 to 4 was read as 1; both are #VALUE! in Excel and now in Forge. In R1C1 style, `abs_num` 2 and 3 gave `R2C3` instead of `R2C[3]` and `R[2]C3`. The fifth argument, the sheet name, was ignored; it now gives `Sheet1!$A$1` (quoted when the name needs it).
- **67 forge-e2e-gnumeric cases were never calculated by Gnumeric** (T1-E2E-UNJUDGED). `forge export` wrote them as values, so Gnumeric read Forge's own number back and the case passed. `AVG`, `POW`, `E()`, `STDEV.S`, `STDEV.P`, `VAR.S`, `VAR.P`, `RANK.EQ`, `ADDRESS`, `RAND`, `RANDBETWEEN` and `COLUMNS(table)` are now exported as Excel formulas, and Gnumeric's results agree with Forge in all 67. The other 59 (`LET`, `LAMBDA`, `COUNTUNIQUE`, `TODAY`, `VARIANCE*`, `BREAKEVEN_*`) are still written as values, so each now carries a `gnumeric_skip` with the reason, and the harness fails any case written as a value without one.

## [10.0.0-rc.7] - 2026-11-08

Seventh release candidate. Multi-document files now work as one model (ADR-052), values from an included file stay live in the Excel export and come back as an include on import, and every example in docs/EXAMPLES.md runs, with its printed output checked by a test. None of these fixes a wrong number from Forge's calculations: the bugs were errors, missing output, broken imported files, frozen Excel cells and invented numbers in the docs. The stable release must still be a candidate published for two weeks, so the date stays no earlier than 2026-11-22.

### Fixed
- **Values from an included file were frozen in the Excel export** (T1-EXPORT-INCLUDES). A formula that read `@costs.ingredients.flour_per_kg` was written as its number, and the included file's own formulas as numbers too, so changing the flour price in Excel changed nothing. The formula now references the cell on the include's sheet (`'costs.Scalars'!$B$2`) and the included file's formulas are formulas on that sheet: in the bagel export, setting the flour price to 1.70 in the workbook gives a year profit of -16,943.27, exactly what `forge calculate` gives with 1.70 in costs.yaml (checked with an independent spreadsheet engine; the unchanged export recalculates with 0 mismatches in 123 formula cells). `forge import` turns that sheet back into `costs.yaml` and `@costs` references, instead of a scalar group named `costsscalars` with dotted names; the bagel import calculates to the same numbers as the original. An existing `costs.yaml` beside the import is kept when it calculates to the sheet's values and the import stops, writing nothing, when it does not.
- **`docs/EXAMPLES.md` showed invented outputs, and most of its models did not run.** The Monte Carlo, decision-tree, tornado and bootstrap sections printed placeholder numbers (`45678.91`, `245678.90`) as Forge's output and drew conclusions from them ("73% probability of positive NPV"; it is 100%). Every Monte Carlo model used settings that do not exist (`thresholds:` lists, `sensitivity: true`, `MC.Correlated`, distributions in table columns); the SaaS example used `COUNTIF(x, > 15000)` for `">15000"`; the Quick Start claimed `calculate` replaces table formulas with numbers; the decision tree counted the R&D cost twice and called a tie a win; the tornado model made revenue growth cancel out exactly while the text named it the top driver; and one example ran `forge monte-carlo`, which does not exist. All models now run, every output block is what Forge prints, the conclusions follow from it, and each section has a check by hand.
- **`monte_carlo` ignored `percentiles`**: an output always showed P5 to P95, so a requested P1 or P99 never appeared. The requested ones are now added. A percentile above 100, or a `threshold` Forge cannot read (it was silently skipped), is now an error.
- **Formulas in multi-document files could not refer to any table or scalar group** (ADR-052). Names were stored as `document.name`, but formulas were left as written, so `=SUM(sales.tax)` and even `=totals.tax * 2` in the same document were unknown. The documents of a file now share one namespace: a formula uses any document's tables and scalars by their usual names. A name defined in two documents is an error naming both, and a formula that starts with a document label says what to write instead.
- **`forge calculate` did not write results into multi-document files.** It now does, document by document, with the same in-place editing and checks as for one file.
- **`forge import --split-files` wrote files whose formulas could not work** when one part used another's table or scalars. It now refuses before writing anything and lists the formulas; a self-contained model is still split.
- **`forge import --split-files` and `--multi-doc` wrote files that did not validate** for any workbook with a table: they declared `_forge_version: "1.0.0"`, which allows no tables. They now declare 5.1.0. With `--multi-doc` the documents share one namespace (ADR-052, above), so formulas across them work.

### Added
- **forge-e2e-gnumeric checks included values** (`tests/edge/edge_includes.yaml`): Gnumeric recalculates formulas that read an included file, and the export-import round trip calculates the same. The harness now also reports cases that `forge export` wrote as values, which Gnumeric only read back: 126 of the 1,324 passing cases (Forge-only functions such as `VARIANCE` and `BREAKEVEN_UNITS`, `LAMBDA`, and names Excel cannot resolve). They were counted as checked by Gnumeric; the roadmap has them (T1-E2E-UNJUDGED).
- **`tests/doc_examples.rs`** runs every model in docs/EXAMPLES.md with the command its sections call for, and checks every number in the output block after it against the actual result at the precision shown (16 models, 109 numbers); it also checks the real-options and Bayesian tables against their example files. A planted wrong number fails it.

### Changed
- **Result names in multi-document models no longer start with the document's `_name`** (`totals.tax`, not `summary.totals.tax`); `_name` is a label. Dotted table names, which only came from that prefix, no longer arise.
- `forge import --multi-doc` of the bagel example calculates to exactly the numbers of the single-file import (tested).
- **`forge import` writes model format 5.1.0** (ADR-051): inputs as plain numbers, formulas as `{formula, value}` with no `value: null` or `formula: null`, and whole numbers as `100` instead of `100.0`. Every calculable example (including the bagel models) still round-trips through Excel to the same numbers.

## [10.0.0-rc.6] - 2026-11-08

Sixth release candidate. It adds model format 5.1.0 (ADR-051): inputs as plain numbers, formulas without `value: null`, and results written into the file next to their formulas without touching anything else. In rc.5, `forge calculate` deleted the comments of every file it wrote. No wrong answer was found since rc.5, but the stable release should be the candidate that carries this format, so its two weeks start from here (no earlier than 2026-11-22, the same day as before).

### Added
- **Model format 5.1.0: the short form (ADR-051).** An input can be a plain number (`price: 16`) and a formula scalar a mapping with only `formula:`, so a model no longer needs `value: null` or `formula: null` anywhere. The long form stays valid in 5.1.0 and 5.0.0. `forge upgrade` (now defaulting to 5.1.0) converts a 5.0.0 model in place, keeping its comments, and refuses to write if the converted file would not read as the same model. `forge schema v5.1` prints the new schema. All files in `examples/` are converted; every command gives byte-identical results on them before and after (58 outputs compared, plus the Excel export cell by cell). `test-data/` and the validation repositories stay at 5.0.0, so the long form keeps being tested.
- **ADR-051** records the decision: one file with formulas and their results, like Excel; format 5.1.0 because the change is backward compatible; `_forge_version` keeps its name and is documented as the model format version, independent of the tool version.

### Fixed
- **`forge calculate` damaged the file it wrote to.** It serialized the whole YAML again, which deleted every comment, removed quotes and turned `16` into `16.0`. It now writes only the `value:` of formula scalars, editing the text in place, and checks that nothing else changed before saving. It says how many values it updated, and does not rewrite the file (or make a `.bak`) when nothing changed. It also no longer overwrites a table column named `value` with numbers.
- **`forge upgrade` deleted comments** in the same way; converting to 5.1.0 now keeps them.
- **A group was read as a table or as scalars depending on the order of its keys.** A table whose first entry was a column with metadata (`y: {formula: ..., unit: ...}`) could be read as a group of scalars, dropping its data columns. Any list now makes it a table.
- **Decision-tree paths and the order of scenario errors changed between runs** (hash maps), against STABILITY.md's "same input, same output". They now follow the file.
- **Two examples in docs/EXAMPLES.md did not run** (a scenario model used names only its scenarios defined; a bootstrap model's formulas read the bootstrap settings), and their output blocks were invented numbers that drew the wrong conclusion. Both now run, and show real output with a hand check. Other invented output blocks remain and are on the roadmap (T1-EXAMPLES-OUTPUT).
- Clear errors for the likely mistakes: a plain number in a 5.0.0 file says to use 5.1.0; a bare formula string in a group of scalars says to write `{formula: ...}`; an unknown `_forge_version` says it is the model format, not the Forge version.

### Removed
- `writer::update_yaml_file`, `writer::update_scalars`, `cli::needs_schema_upgrade` and `cli::auto_upgrade_schema`. They rewrote whole files (losing comments), and nothing called them; nothing now changes a file's format on its own.

## [10.0.0-rc.5] - 2026-11-08

Fifth release candidate. `forge variance` in rc.4 called cost overruns favorable (a wrong answer; first entry under Fixed), so the two weeks before the stable release start again from this candidate. Every analysis command has now been checked once on a real model against an outside calculation (`examples/bagel/`), and all of them stay supported (ADR-050).

### Fixed
- **`forge variance` called cost overruns favorable (wrong answer).** Whether a difference was good was guessed from three words in the name (`cost`, `expense`, `cogs`), so rent, wages, fees and hours over budget were reported as favorable. Forge now uses a `better: lower | higher` field on the scalar, then a wider list of words that clearly mean a cost or a result, and otherwise says the direction is unknown (`is_favorable: null`, "No direction") instead of guessing. Values exactly on budget are "On target" and no longer counted as favorable.
- **`forge variance` percentages had the wrong sign against a negative budget.** A first-year NPV going from -95,580 to -123,259 showed as +29%. The percentage is now of the size of the budget, so it is -29%. `VARIANCE_PCT` in formulas changes the same way (see Changed).
- **`forge variance` compared a scalar missing from one file with 0.** It is now listed under `not_compared` instead.
- **`forge compare` and `forge real-options` printed and returned results in a different order on each run** (hash maps), against STABILITY.md's "same input, same output". Results are now in model order (compare) and by name (real options).
- **MCP `forge_bootstrap` returned every resampled statistic**: 20,000 numbers, about 74,000 tokens, in one reply. It now returns nine percentiles of the same distribution; `forge bootstrap --output` still writes all of them.
- **Decision trees broke exact ties silently**, by name. A decision node whose branches are worth the same now lists the others under `tied_with`, and the CLI says the choice is not made by the numbers.
- **The variance reports said "Generated by Forge v2.3.0".** They now give the real version.
- **The Bayesian example said a node can have only one parent.** Several work (`"rainy, yes": [0.9, 0.1]`); the example and EXAMPLES.md now say so.

### Changed
- **`VARIANCE_PCT(actual, budget)` divides by the size of the budget**, `(actual - budget) / ABS(budget)`, the usual FP&A convention: `VARIANCE_PCT(-120, -100)` is -20% (a bigger loss), not +20%. Results for a positive budget are unchanged.

### Added
- **ADR-050: all analysis engines stay supported** under the STABILITY.md promises; none is marked experimental. The architecture index also lists ADR-047 to ADR-049, which it had missed.
- **`better: higher | lower`** on a scalar, for `forge variance`. Accepted by both schemas.
- **`examples/bagel/` covers every analytics command**: `actual.yaml` (variance), `second_shop.yaml` (decision tree), `wait_option.yaml` (real options), `first_month.yaml` (bootstrap), `slow_week.yaml` (a two-parent Bayesian network). `tests/bagel_example.rs` asserts each headline number against an independent calculation shown in the test (roadmap T1-USE).

## [10.0.0-rc.4] - 2026-11-07

Fourth release candidate. rc.3 could report a scenario's results with a misspelled override silently ignored (a wrong answer; first entry under Fixed), so the two weeks before the stable release start again from this candidate. Also in it: goal seek converges properly, `forge scenarios` shows results, the roadmap is rewritten, and the bagel example with externally checked numbers.

### Added
- **`examples/bagel/`: a 12-month plan for a fictional bagel shop**, with an included costs file, four scenarios and a Monte Carlo version. Its headline numbers are asserted in `tests/bagel_example.rs` against a calculation written independently of Forge.
- **Scenarios can change a value from an included file**: `"@costs.prices.flour": 1.70`. The included file is calculated with the new value.

### Changed
- **CI runs for changes under `tests/` and `examples/`.** The path filter listed only `src/`, so a pull request that added or changed an integration test got no checks.
- **The roadmap (`.asimov/roadmap.yaml`) is rewritten around trust before reach**, with the current state at the top, an acceptance criterion on every item, and the unverified commands named; the README links to it and lists them. `.asimov/project.yaml` now describes the real stack (axum, rmcp, indexmap) and conventions the code follows.

### Fixed
- **A scenario override that named no scalar was ignored (wrong answer).** A misspelled key under a scenario's `scalars:` (`price_per_dozn` for `price_per_dozen`) created a new scalar that nothing read, so `forge scenarios`, `forge calculate --scenario` and MCP `forge_scenarios` reported the base numbers under the scenario's name. It is now an error that suggests the closest name. Tornado had the same bug and was fixed earlier; goal seek, break-even and sensitivity already reject unknown names.
- **Goal seek and break-even said `converged: false` on good answers.** One `tolerance` was used both for the width of the input range and for the error in the output, so a target in the thousands could never be "converged" within 0.0001. `tolerance` is now how close the output must get to the target, and the search continues until it does or the input cannot be split further. The CLI uses the same search as MCP (it had its own copy), and each step calculates the model once instead of twice.
- **`forge scenarios` showed the wrong things.** `--scenario` / MCP `scenario_filter` was ignored; each scenario listed the first five inputs alphabetically, rounded to two decimals (0.026 became 0.03), and not its results; `outputs`, `probability_positive` and `ranges` were always empty. Each scenario now shows its calculated scalars, and every calculated scalar gets an expected value, a range and a probability of being positive.
- **MCP `forge_calculate` on a model with `MC.*` distributions said `Unknown function: MC.PERT`.** It now gives the same message as the CLI: those scalars need `forge simulate`.

## [10.0.0-rc.3] - 2026-11-07

Third release candidate. No wrong answer was found in rc.2. This candidate adds features (include references, inline content in the REST API) and fixes crashes and wrong output order, so the stable release should be this candidate, and its two weeks start from here.

### Added
- **The REST API takes the model as text, and answers with the numbers.** `validate`, `calculate` and `audit` accept `content` (and `includes`) instead of `file_path`, like the MCP tools do, so a client on another machine no longer needs the file on the server. They now return the structured `result` (values, dependency tree, mismatches) instead of only a "completed" message, and `calculate` adds `calculated_content` for inline models and accepts `scenario`. Both servers share one inline-content path, including the check that include paths cannot leave the temporary directory. `file_path` is no longer required in these three requests; the response fields that were there are unchanged.
- **Formulas can read values from included files: `@namespace.name`.** `_includes` loaded other files, and the docs, the test data and `ParsedModel::resolve_namespace_ref` all described `@sources.pricing.unit_price`, but the calculator never resolved it: `@` was a syntax error, and without it the name was an unknown column. Now `=amount * @rates.fx.usd_eur` works in row and scalar formulas, with the CLI and with MCP inline `includes`. Each included file is calculated first, with its own includes, so a value it defines by formula is available. A name the file does not have is an error that names the `_includes` entry it needs, and a failing formula in an included file names the file. A group with the same name as a namespace does not create a false cycle. Only scalars can be read. `forge export` writes a formula that reads an included value as its calculated value and lists it. Documented in FEATURES.md (Values from Other Files) and MCP.md.

### Removed
- **The function registry's `demo` flag.** All 173 definitions said whether a function belonged to a "demo build" that does not exist. The field, `demo_functions`, `count_demo`, `demo_by_category` and `is_demo_function` are gone, `enterprise_functions` and `count_enterprise` became `all_functions` and `count_all`, and the "DEMO/ENTERPRISE" labels in the evaluator comments are removed.
- `ParsedModel::resolve_namespace_ref`, the old include lookup. It read values without calculating them and nothing called it; `@namespace.name` formulas replace it.

### Fixed
- **`forge functions | head` panicked.** A closed pipe made `println!` panic with a backtrace. The command-line commands now end quietly when the reader goes away, like other tools. The MCP and API servers are unchanged.
- **A NaN in the data (`.nan` in YAML) panicked `MEDIAN`, `MIN`, `MAX`, `SMALL`, `LARGE`, `PERCENTILE`, `QUARTILE`, `RANK`, `SORT`, Monte Carlo, bootstrap, Bayesian and decision-tree code.** All sorts and comparisons now use a total order, so the commands give an answer or a clear error instead of a crash.
- **`forge audit` split dotted names.** `summary.total` showed as two unknowns (`summary`, `total`), so the tree for any grouped scalar or table column was wrong. Dotted names, `table.column` and `@namespace.name` now stay whole and resolve to the right scalar or column.
- **The inline examples in `docs/MCP.md` did not run.** They used an older model format (`name:`, `tables:`, `columns:`), so the first call a new user copied failed with `Missing required field: _forge_version`. They now use the 5.0.0 format. A unit test (`test_mcp_doc_inline_examples_run`) runs every inline example in the guide against the server, so the guide and the server cannot drift apart again.
- **`forge export` wrote included files' sheets uncalculated.** A value an included file defines by formula was an empty cell on its sheet (`rates.Scalars`). The included model is now calculated before it is written.

### Changed
- **Tables, columns and scalars keep the order of the model file.** `forge calculate` printed them alphabetically, `forge export` wrote columns and scalar rows alphabetically (so `ebit` came before `revenue`), and `forge import` wrote data columns first, then formula columns. All three now follow the file: the README model prints and exports `year, revenue, gross_profit, opex, ebit, tax, net_income`. Numbers are unchanged; the order is still the same on every run. A data column and a formula column keep their places relative to each other, which needed a recorded order because the two live in separate maps (`Table::column_names`). On export, table sheets still come before scalar sheets. The MCP and JSON results are keyed by name as before; their `columns` list is now in model order. With two or more included files, their sheets could change order between exports (they came from a `HashMap`); they are now sorted by namespace.
- **`forge functions --json` and the MCP `forge_functions` tool no longer return `"edition": "enterprise"`.** There is no such edition. The field is removed; `total` and `categories` are unchanged. The REST API root and the `forge_schema` tool description no longer say "enterprise" either.
- **`docs/architecture/00-OVERVIEW.md`: unsourced figures removed.** The cost per year, CO₂ per formula, tokens per formula, "128 minutes for AI", "2133 tests", "640x faster", "zero bugs", "100% accuracy" and development-velocity numbers had no source in the repository. The overview now points to VALIDATION.md for what is measured, and a dated note says the architecture below predates the release candidates.
- **`forge schema` no longer calls v5 "Full enterprise support"**; it says "Full feature set". Comments that called modules or functions "Enterprise Only" or "only in full build" are corrected: there is one build, and it has everything. The registry's demo/enterprise labels are unchanged.
- **The unused `xlformula_engine` dependency is removed**, and 12 packages with it (among them `pest` and `stacker`). Forge evaluates formulas with its own evaluator; no source file used the crate. The overview no longer lists it.

## [10.0.0-rc.2] - 2026-11-06

Second release candidate. rc.1 could give a wrong answer when a table formula used a calculated scalar (first entry below), so the two weeks before the stable release start again from this candidate.

### Fixed
- **A table formula that used a calculated scalar read its stored value, not the calculated one (wrong answer).** Forge calculated every table before any scalar, so in a table formula such as `=x * assumptions.double`, where `assumptions.double` has a formula, it read whatever value was stored in the file (from an import, a hand edit or an earlier run) or failed with "Unknown column" when there was none. With `double` stored as 999 and calculating to 20, `y` came out as `[999, 1998, 2997]` next to `assumptions.double = 20`. Table columns and scalars are now calculated in one dependency order, cell by cell, and a formula's stored value is never read. A column can use a calculated scalar, a scalar can sum a calculated column, and `share = revenue / summary.total` with `total = SUM(t.revenue)` works without a false cycle. A real cycle through a column and a scalar is reported by name (`formulas t.y, s.k depend on each other`). The output of every example and of the README model is unchanged.
- **One failing formula hid the others.** `forge calculate` stopped at the first error, so a model with three mistakes took three runs to fix. It now calculates every formula that does not use a failed one and reports all failures together, each with its formula, followed by the formulas it could not calculate because they use a failed one (`calc.y (uses calc.x)`). A failed formula gets no value, so nothing can read a number from it; the command still exits 1 and writes nothing, and no values are printed. A single failure keeps the same message as before. The MCP `forge_calculate` tool returns the same list.
- **`forge calculate` showed no table values.** It printed `revenue (5 rows)` and nothing else, the MCP `forge_calculate` result had only column names and counts, and the file keeps formulas for columns, so the only way to see a projection was to export it. Calculate now prints every value of every column, and the MCP and JSON result has `values` for each table: plain arrays of numbers, text or booleans, at full precision. Numbers print at full precision, as scalars always have.
- **Calculation errors name the cell.** An error now says which column or scalar failed and shows its formula: `calc.x: Division by zero (formula: =assumptions.a / 0)` instead of `Eval: Eval error: Division by zero`. Errors in a table name the row, counted from 1 (`projections.ratio row 2: ...`). A circular dependency lists the names in the cycle (`scalars calc.a, calc.b depend on each other`, `calc.a refers to itself`, `columns t.p, t.q depend on each other`) instead of only saying there is one. The error kinds and exit codes are unchanged.
- **Stale text.** `forge functions --help` said Forge supports 58 functions (it has 173) and listed outdated category counts; the help now points to the generated list. The list header said "Forge Enterprise"; there is no such edition. README: removed a leftover validation table with older numbers. ADR-028 is marked not scheduled, since nothing in it is implemented. Links to the private, archived `forge-e2e` repository in seven ADRs now point to forge-e2e-gnumeric and forge-e2e-r.
- **`forge export` dropped `scenarios` without saying so.** Excel has no equivalent, so they are still not written, but the export now lists them as not exported (CLI and MCP `forge_export`), and the README lists it under known limitations. The CLI heading for these warnings is now "Not exported as Excel formulas".

## [10.0.0-rc.1] - 2026-11-06

First release candidate. [docs/STABILITY.md](docs/STABILITY.md) says what the stable release will promise; it follows after two weeks without a report of a wrong answer.

### Fixed
- **`PRICEDISC`, `YIELDDISC` and `ACCRINT` ignored the day-count `basis`** and counted actual days over 360; Excel's default is US 30/360. `ACCRINT` also ignored the coupon schedule. They now follow Excel's definitions for bases 0 to 4, and a basis outside 0 to 4 is #NUM!. Results with the default basis change for most dates.
- **`YEARFRAC`** now applies the US 30/360 end-of-February rules, Excel's actual/actual rule for spans over a year, and gives the same answer whichever date comes first.
- **`forge export`** now writes `IPMT`, `PPMT`, `EFFECT`, `NOMINAL`, `PRICEDISC`, `YIELDDISC`, `ACCRINT` and `REPT` as formulas; before, it wrote their calculated values and listed them as having no Excel equivalent.
- Checked in Excel for iPhone on 2026-11-06: 18 of 18 results match, including six where Gnumeric 1.12 differs (see VALIDATION.md).
- **`FV`, `PV`, `NPER`, `IPMT` and `PPMT` ignored payments at the start of the period.** They accepted Excel's `type` argument (1 = payment at the start of each period) and then computed as if it were 0, so `FV(0.04/12, 120, -200, -5000, 1)` gave 36,904.12 instead of 37,002.29. `type` = 0, the default, was right and is unchanged; `PMT` and `RATE` were right. All six now share one implementation, checked against numpy-financial on 456 combinations and against Gnumeric in forge-e2e-gnumeric (12 new cases).
- **A function with no result now returns #NUM! instead of NaN**, as in Excel (for example `NPER` when the payment never covers the interest).

### Added
- **Bootstrap interval methods**: `method: percentile` (default, as before), `basic` (reverse percentile) or `bca` (bias-corrected and accelerated, using a jackknife for the acceleration). The result and `-o` output name the method. BCa stops with a clear error when it is undefined for the data (all resamples on one side of the estimate, or an acceleration too large). Checked against scipy's `bootstrap` in the unit tests and against R `boot` in forge-e2e-r.
- **docs/STABILITY.md**: what a stable release will and will not promise, and what blocks the first one.
- **Bayesian networks with several parents per node.** A CPT row names one state of each parent, in the order of `parents`, separated by commas (`yes, off: [0.2, 0.8]`); spaces around the commas do not matter. Every combination of parent states needs exactly one row: a missing, duplicated or misnamed row is an error, never a silent probability of 0. Checked against hand calculations (rain-sprinkler-grass, including explaining away and swapped parent order) and against R `bnlearn` on the 3 multi-parent specs in forge-e2e-r. One-parent models are unchanged.
- **Validation workflow**: it now also runs on every pull request that changes `src/`, not only on the weekly schedule. On a pull request it uses the forge-e2e-gnumeric and forge-e2e-r branches with the same name as the Forge branch, when they exist, so a Forge change and its suite change are tested together before either is merged.

### Changed
- **Deterministic output order.** `calculate`, `scenarios`, `decision-tree` and `bayesian` now list tables, columns, scenarios and variables in sorted order, so the same input always gives the same output. Scenario weighted sums no longer differ in the last digits between runs.
- **`simulate`** prints its input variables, outputs and thresholds in name order too, so the same seed gives identical output on every run (apart from the execution time).
- **`forge validate` on Monte Carlo models** says plainly that validate cannot evaluate distributions and points to `forge simulate`, instead of an unrelated error.
- **`examples/quota_forecast.yaml`**: forecast values updated to the calculated ones; the example now validates (covered by a test).
- **YAML library**: `serde_yaml_ng` is replaced by `yaml_serde`, the YAML organization's maintained fork of `serde_yaml`. The old library depended on `unsafe-libyaml`, which is unmaintained (RUSTSEC-2024-0449, the one `cargo audit` warning); `yaml_serde` uses its maintained fork `libyaml-rs`. No code change was needed. Parsing, re-serialization and error messages were compared with the old library on all 99 YAML files in this repo and the two validation suites, plus 62 edge cases (YAML 1.1 booleans, octal and hex, infinities, anchors, merge keys, tags, duplicate keys, bad syntax): identical.
- **Dependencies**: `rmcp` 3 (the MCP server's `ServerInfo` is now `ServerConfig`; protocol output unchanged), `statrs` 0.19, `jsonschema` 0.60, `sha2` 0.11, `base64` 0.23.

## [10.0.0-beta.11] - 2026-11-05

### Changed
- **`forge real-options` result**: `total_option_value` is removed. It added option values that overlap (waiting and expanding depend on the same project), so it double counted. Each option now has a `project_value`, and the result has `best_option` and `project_value_with_options` (the best one). `traditional_npv` is optional and can be set in `real_options`; without it, options held on top of the project have no project value and the decision is `UNDECIDED`. `-o` now writes YAML instead of a Rust debug dump.

### Added
- **Dependabot** (`.github/dependabot.yml`): a weekly pull request for minor and patch updates of Cargo dependencies, one per major version bump, and one for GitHub Actions.
- **Validation workflow** (`.github/workflows/validation.yml`): builds Forge and runs the forge-e2e-gnumeric and forge-e2e-r suites every Monday and on demand. It also runs on pull requests that change its own file or `Cargo.toml` (releases and dependency updates), so the result shows on the PR.
- **Weekly CI** (`.github/workflows/weekly.yml`): `cargo audit` every Monday and on `Cargo.lock` changes, and tests plus strict clippy on the latest stable Rust every Monday.

### Fixed
- **`forge examples <name> --run`** looked for a program called `forge` on the PATH and failed with "No such file or directory" when Forge was run from a build folder or by full path. It now runs the same binary.
- **Arithmetic overflow** returned infinity (`2^1024`, `1E308*10`, `EXP(1000)`, `SUM(1E308, 1E308)` gave `inf`). Like Excel, it is now a `#NUM!` error, for operators and function results alike.
- **`forge calculate` on a Monte Carlo model** failed with `Unknown column: assumptions.revenue_growth` (on `examples/monte-carlo.yaml`), because it cannot evaluate `MC.*` distributions. It now says which scalars use them and to run `forge simulate`.
- **Error messages** were printed in Rust debug form (`Error: Validation("...")`). They are now plain text (`Error: Validation error: ...`); the exit code is still 1.

- **`--output` of `bootstrap`, `tornado`, `decision-tree`, `bayesian` and `scenarios`** wrote a Rust debug dump (`BootstrapResult { ... }`) that no tool could read, although the help says YAML. They now write YAML, or JSON for a `.json` path, like `simulate` and `real-options`. Found while building the forge-e2e-r runner for these commands.
- **`NETWORKDAYS` with a start date after the end date** returned 0. Like Excel, it now counts the same days and returns the result negated (`NETWORKDAYS(Mon 22 Jan, Mon 15 Jan)` is -6). Found by making the forge-e2e-r date validator call Forge instead of comparing hard-coded numbers.
- **Excel compatibility of `^` and boolean comparison**: `0^0` and a negative base with a fractional exponent are now `#NUM!` errors and `0^-1` is `#DIV/0!` (Excel, Gnumeric: same; Forge returned 1, NaN and infinity). `TRUE = 1` and `FALSE = 0` are now FALSE: in Excel and Gnumeric a boolean never equals a number (arithmetic still coerces, `TRUE + 1 = 2`). Models that relied on `IF(flag = 1, ...)` with a boolean `flag` must compare with `flag = TRUE` or use `IF(flag, ...)`.
- **`forge export`**: `^` is written without spaces (`2^10`, not `2 ^ 10`). Excel reads both; Gnumeric 1.12 could not read the spaced form and showed the formula as text.
- **`forge real-options`**: "Project Value" was the summed option values plus a traditional NPV that the CLI never set (always 0), so it equalled "Total Option Value". A defer option is now counted as the project value on its own (it already includes investing today); other options add to `traditional_npv`. The "Trigger" lines are labelled as rules of thumb, and options print in file order.
- **`forge export`**: formulas that referenced other sections came out as broken Excel. A scalar in a row formula became `'assumptions'!operating_margin2`, a column named like a function (`year`) was left as text, and in scalar formulas `projections.total_profit` and same-group names were not translated. Formulas are now translated token by token, with names resolved the way `forge calculate` resolves them: row formulas use same-row cells, scalars are absolute cells (`'assumptions'!$B$3`), and in scalar formulas (or where a function such as `MATCH` reads a whole column) a column is its full range. A table whose columns differ in length used the length of an arbitrary column for its ranges. A formula Excel cannot express with the same meaning is written as its value, with the Forge formula in a cell note and a warning. The model is calculated first, and each formula cell caches Forge's result. Checked by recalculating in LibreOffice: 1,600 of 1,656 formula cells from the forge-e2e-gnumeric models and all calculable cells of the examples agree. The rest are LibreOffice-versus-Excel differences, XLOOKUP (not in LibreOffice 24.2), and one model Forge cannot calculate.
- **`forge import` of exported workbooks**: `Name` / `Value` sheets now become scalar groups again, and references to other sheets come back as `table.column` and `group.name` (the old translator used the current sheet's column letters for every sheet). A short column is no longer padded with zeros. Formulas Forge cannot express are imported as values with a warning. Every forge-e2e-gnumeric model and every example that calculates comes back from Excel with the same numbers.
- **`forge tornado`**: bars were ranked by a made-up score (swing × relative range²) when the inputs were on very different scales, but drawn and printed with the real swing, so the order looked random. They are now ranked by the output swing that is shown, ties by name, so the same model always prints the same diagram. The number after the bar was labelled "±" but is the full low-to-high swing; it is now "swing", with the output at the low and high input beside it.
- **`forge import`**: the YAML it wrote was Forge's internal dump (`!Number` / `!Text` tags, no `_forge_version`), so `forge validate` rejected it. It now writes the same format as the examples, in single-file, `--split-files` and `--multi-doc` modes. Row formulas were also attached to the wrong columns (the formula grid was read as if it started at A1), and a reference to column `E` (`=C2/E2`) was left untranslated because `E` was treated as Euler's constant.

## [10.0.0-beta.10] - 2026-11-05

Version 10.0.0-beta.9 was tagged but never published (the release workflow did not start), so its changes are part of this release.

Fixes for wrong results that came back with no error, one security fix, and
documentation that now says what the project has and has not been checked
against. Found in an independent evaluation on 2026-11-04.

### Security
- **Dependencies**: all 21 `cargo audit` advisories are cleared (rustls, rustls-webpki, aws-lc-sys, h2, rmcp, quick-xml, zip). The Excel libraries moved to `calamine` 0.38 and `rust_xlsxwriter` 0.102.
- **MCP inline includes**: with inline `content`, an `_includes` path that was absolute or contained `..` could write the matching `includes` text to any file the server could write, or make the parser read a YAML file outside its temp directory. Only plain relative paths are accepted now. Earlier versions are affected, so update if you expose `forge mcp` to untrusted model content.
- **REST API (`forge serve`)**: CORS allowed every origin, so any website open in the browser could make a running `forge serve` read or write files, and any `Host` header was accepted (DNS rebinding). Browser requests from other origins are now refused unless listed with `--cors-origin`, a local server rejects foreign `Host` headers, `--token` / `FORGE_API_TOKEN` requires `Authorization: Bearer <token>` on `/api/v1/*`, and listening on a non-loopback address without a token is refused. Update if you run `forge serve`.
- **`forge update`**: downloads were installed without checking them. The archive's SHA-256 must now match the release's `checksums.txt`, downloads fail on an HTTP error instead of saving the error page, and a private temp directory is used. It also looked for asset names no release has, so it could not find an update on any platform; it now uses the published `forge-<target>` names and handles the Windows `.zip`.

### Fixed
- **Bayesian networks**: a node with two parents, which the inference does not support, gave wrong probabilities with no error. It is now rejected, and so is a CPT row that does not match a parent state. `examples/bayesian.yaml` used both and failed to load; it is now a one-parent chain with results checked against a hand enumeration, and README, `docs/FEATURES.md` and `docs/EXAMPLES.md` show the same working network with queries as `--query` / `--evidence` options.
- **Releases**: the release workflow now starts after the version tag is created. Tags pushed by CI used to leave it idle, so no binaries or crates.io package were published.
- **Array arithmetic**: an array in arithmetic, a comparison or a function that expects one number was turned into its length, so `=SUM(a * b)` gave 9 instead of 140. Operators now work element by element. Column lengths that do not match, or a column where one number is expected (`PMT`, `ROUND`, `TEXT` and others), are errors. `IF`, `AND`, `OR`, `XOR` and `NOT` accept arrays. A scalar formula that returns several values is an error.
- **IRR, XIRR, RATE**: these returned the last guess whether or not it had converged (`=IRR` of all-positive flows gave 5,778,119). They now find a rate or return an error. `IRR(values, guess)` no longer counts the guess as a cash flow, and `RATE` honours its `type` argument.
- **Schema**: valid models were rejected when a column formula started with `MAX(` or similar, or a column held dates or formulas. Five of the ten examples failed `forge validate`. Row formulas such as `=MAX(0, x)` now run row by row. `real_options`, `bootstrap` and `bayesian_network` sections are accepted.
- **Bare scalar names**: in `=revenue - cogs` inside `budget`, the name could resolve to a scalar of another section, and the result changed from run to run (`examples/variance.yaml`). Names now resolve to the formula's own section first. A name that matches several sections is an error.
- **Tornado**: short input names such as `growth_rate` now resolve to the unique matching scalar instead of producing empty bars. Ambiguous or missing names are errors. Thanks to @rafaeljara-cmyk.
- `examples/scenarios.yaml`: IRR now includes the acquisition cost, and the expected-output comment matches what the model calculates.
- `examples/breakeven.yaml`, `examples/bootstrap.yaml`: a text label stored as a scalar value is now a comment.
- **Monte Carlo `seed`, `sampling` and `correlations`**: a fixed seed gave different results on each run because variables were sampled in hash-map order; `sampling: latin_hypercube` was never used; `correlations` were never applied. Variables are now sampled in name order, uniform draws from the configured method go through each distribution's inverse CDF, and correlations are applied with a Gaussian copula.
- **Monte Carlo failed iterations**: an iteration whose formulas failed, or an output with no value, was recorded as 0. Both now stop the simulation with an error naming the iteration. `examples/monte-carlo.yaml` had every NPV at 0 for this reason; its IRR line (no up-front investment, so no answer) is removed.
- **Unknown keys**: analysis configs (`real_options`, `tornado`, `bootstrap`, `monte_carlo`, `decision_tree`, `bayesian_network`, scenario definitions) ignored keys they did not know, and scalars accepted any extra key. A misspelt key now fails with an error that names it. `examples/real-options.yaml` used `expansion_cost`, which was never read, so the Expand option was priced at $12.0M instead of $7.1M.
- **Decision-tree risk profile**: P(value > 0), best case and worst case used every terminal branch, including ones the optimal policy rejects, with local rather than path probabilities. `examples/decision-tree.yaml` showed 100%, $15M and -$2M instead of 42%, +$8M and -$5M. The risk profile now follows the optimal policy and lists its outcomes (`outcomes` in JSON/YAML output).
- `examples/real-options.yaml`, `examples/tornado.yaml`, `examples/bootstrap.yaml`, `examples/monte-carlo.yaml`, `examples/decision-tree.yaml`: expected-output comments now match results checked against independent calculations.

### Changed
- `forge serve --host <non-loopback>` now needs a token, and cross-origin browser apps need `--cors-origin`.
- A model or config with a key Forge does not recognise is now an error. Seeded Monte Carlo results differ from earlier versions, which were not reproducible.
- README, CLI help and crate description no longer claim validation or compliance that the repository does not show. A "Status and known limitations" section lists open problems.
- Clippy errors on Rust 1.97 fixed, so the Lint job passes.

## [10.0.0-beta.8] - 2026-03-14

### Changed
- **Dependency updates**: All direct dependencies brought to latest versions
  - `rmcp` 0.16 → 1.2 (MCP SDK major bump; adapted to non-exhaustive `ServerInfo`/`Implementation` builders)
  - `rust_xlsxwriter` 0.93 → 0.94, `calamine` 0.33 → 0.34, `jsonschema` 0.42 → 0.45
  - `clap` 4.5 → 4.6, `tokio` 1.49 → 1.50, `chrono` 0.4.43 → 0.4.44
  - `tempfile` 3.25 → 3.27, `anyhow` 1.0.101 → 1.0.102, `uuid` 1.21 → 1.22
  - `tracing-subscriber` 0.3.22 → 0.3.23, `assert_cmd` 2.1 → 2.2

## [10.0.0-beta.7] - 2026-03-10

### Added
- **Inline Excel export for sandboxed clients**: `forge_export` with `excel_path` omitted returns the workbook as a base64-encoded string in `excel_base64`, so Claude.ai, Cursor, and container-based MCP clients can receive Excel files without host filesystem access
- `ExcelExporter::export_to_buffer()` — in-memory workbook generation via `save_to_buffer()`
- `base64` v0.22 dependency

### Changed
- `ExportRequest.excel_path` is now optional (`Option<String>`). Existing callers that provide a path are unaffected.

## [10.0.0-beta.6] - 2026-03-10

### Fixed
- **Scenario overrides now reach grouped scalars**: Override keys like `growth_rate` automatically resolve to `assumptions.growth_rate` (or any other group) when no top-level scalar matches. Previously, overrides silently created an orphaned top-level variable while the grouped scalar stayed unchanged. Ambiguous names (same suffix in multiple groups) produce a clear error suggesting the full dotted path.

## [10.0.0-beta.5] - 2026-03-10

### Fixed
- **`forge_scenarios` and `forge_compare` now accept the documented `ScenarioDefinition` format**: Scenario parser detects structured format (`probability` + `description` + `scalars`) and extracts variable overrides from `scalars` only, skipping reserved keys. Previously, `description` (string) and `scalars` (nested object) triggered "must be a number" errors, making it impossible to use the documented format.
- `make install` now works as conventional alias for `make install-forge`

## [10.0.0-beta.4] - 2026-03-07

### Fixed
- **MCP tools work from sandboxed clients**: Tools no longer fail with "No such file or directory" when called from Claude.ai, Cursor, or container-based MCP clients that lack host filesystem access

### Added
- **Inline content mode**: All 16 file-path MCP tools accept `content` parameter as alternative to `file_path`, passing raw YAML directly without writing to disk
- **Inline includes**: New `includes` parameter (namespace → YAML map) resolves `_includes` entries without host filesystem access
- **Calculated content write-back**: `forge_calculate` with `content` + `dry_run: false` returns `calculated_content` field with computed YAML
- **Variance inline support**: `budget_content`/`actual_content` alternatives to `budget_path`/`actual_path`
- ADR-049: MCP Inline Content for Sandboxed Clients
- `tempfile` promoted from dev-dependency to runtime dependency

### Unchanged
- All 20 MCP tools maintain identical names and behavior for `file_path` callers
- `*_core()` function layer (ADR-047) is completely unchanged
- Parser, calculation engine, and CLI are unmodified
- `forge_import` remains file-based only (Excel I/O)

## [10.0.0-beta.3] - 2026-02-22

### Changed
- **MCP server migrated to rmcp** (Anthropic's official Rust MCP SDK)
  - Replaced 1,115 lines of hand-rolled JSON-RPC with rmcp derive macros
  - 20 tool definitions now use `#[tool]` attribute with typed request structs
  - Automatic JSON schema generation via `schemars` (replaces manual `json!({})` construction)
  - Server entry point is now async (tokio runtime)
  - ~722 net lines of code eliminated

### Added
- `src/mcp/types.rs` -- 20 typed request structs with automatic schema generation
- ADR-048: rmcp Migration decision record

### Unchanged
- All 20 MCP tools maintain identical names, parameters, and behavior
- `*_core()` function layer (ADR-047) is completely unchanged
- `forge mcp` CLI command works the same way
- CI MCP smoke test validates 20 tools

## [10.0.0-beta.2] - 2026-02-22

### Added
- **MCP integration guide** (`docs/MCP.md`): Setup for Claude Desktop/Code, 20-tool reference, workflows
- **Function reference** (`docs/FUNCTIONS.md`): Auto-generated reference for all 173 functions
- **MCP smoke test in CI**: Validates JSON-RPC protocol compliance and 20-tool count
- **Coverage CI job**: `cargo-llvm-cov` with dynamic badge (enforces ADR-004)
- **Dynamic badges**: Test count, coverage, and function count auto-updated by CI
- **Auto-generate FUNCTIONS.md**: CI commits updated reference on every push to main

### Fixed
- **CI clippy `use_self`**: Replace recursive type names with `Self` in enum/struct definitions
- **CI coverage build**: Remove `#[cfg(not(coverage))]` from `Path` import so `*_core()` functions compile under `cargo-llvm-cov`

### Changed
- **README MCP section**: Updated from 10 to 20 tools, removed outdated "CLI-only" note
- **README badges**: Static → dynamic gist-based shields.io endpoints

## [10.0.0-beta.1] - 2026-02-22

### Fixed

- **MCP stdout pollution**: Extracted `*_core()` functions from all CLI commands to eliminate `println!()` in JSON-RPC transport. MCP server now calls core functions that return structured result types, keeping the stdin/stdout protocol clean. (ADR-047)

### Added

- **7 MCP analysis tools**: `forge_simulate`, `forge_scenarios`, `forge_decision_tree`, `forge_real_options`, `forge_tornado`, `forge_bootstrap`, `forge_bayesian` — all 7 prediction engines now accessible to AI agents via MCP
- **3 MCP discovery tools**: `forge_schema`, `forge_functions`, `forge_examples` — AI agents can now query available functions, JSON schemas, and runnable examples
- **ADR-047**: Dual CLI/MCP Output Architecture documenting the core extraction pattern

### Changed

- **MCP tools return structured JSON**: All 20 MCP tools now return typed, serializable result structs instead of formatted text, enabling programmatic use by AI agents
- **MCP tool count**: 10 tools → 20 tools (10 existing + 7 analysis + 3 discovery)

## [10.0.0-alpha.12] - 2026-02-16

### Open Source Release

- **License**: MIT OR Apache-2.0 (standard Rust dual license)
- **Documentation**: Updated ADRs, README, CONTRIBUTING, editor extensions
- **Codebase cleanup**: Simplified project.yaml, roadmap, and source comments

### Code Quality (FOSS-004)

- **Fixed 1566 clippy pedantic/nursery/cargo warnings** across 180+ files — zero warnings remain
- Moved lint configuration from 20 Makefile `-A` flags to `Cargo.toml` `[lints.clippy]` section
- Pre-commit hook now enforces pedantic linting via `make lint`
- Added `# Errors`, `# Panics` doc sections to all public functions
- Added `#[must_use]` to pure functions throughout the codebase
- Replaced `push_str(&format!(...))` with `write!`/`writeln!` for string building
- Replaced `as f64` with `f64::from()` where lossless conversion exists
- Added underscore separators to numeric literals for readability
- Used `mul_add()` for fused multiply-add operations
- Documented all `#[allow(clippy::...)]` exceptions with invariant rationale

## [10.0.0-alpha.11] - 2026-02-16

### Changed

- **BREAKING**: Consolidated 3 binaries into single `forge` CLI
  - `forge-mcp` → `forge mcp` subcommand
  - `forge-server` → `forge serve` subcommand (with `--host`, `--port` args)
  - Simpler installation, smaller disk footprint
- Removed `(enterprise only)` from all `--help` text (13 occurrences)
- Updated MCP config: `"command": "forge", "args": ["mcp"]`
- Updated CI/CD workflows for single binary (UPX, archives, checks)
- Updated documentation: FEATURES.md, ADRs (005, 006, 012, 08), CHANGELOG_ARCHIVE

## [10.0.0-alpha.10] - 2026-02-16

### Security

- **bytes** 1.11.0 → 1.11.1: Fix integer overflow in `BytesMut::reserve`

### Dependencies (Breaking)

- **jsonschema** 0.38 → 0.42: Updated `validator_for` API
- **calamine** 0.32 → 0.33
- **rand** 0.9 → 0.10: Migrated to `RngExt` trait, updated RNG construction
- **rand_distr** 0.5 → 0.6
- **rust_xlsxwriter** 0.92 → 0.93

### Dependencies (Compatible)

- 87 packages updated via `cargo update` (anyhow, clap, chrono, tokio, etc.)

## [10.0.0-alpha.9] - 2026-02-16

### Changed

- **Makefile**: Removed legacy `install-system`, `install-user`, `install` targets
- **Makefile**: `uninstall` now only handles `~/.cargo/bin`
- **project.yaml**: Updated `install_path` references to `~/.cargo/bin`
- Standardized all install paths on `~/.cargo/bin` (single location)

## [10.0.0-alpha.8] - 2026-01-24

### Changed

- **Install location**: `make install-forge` now installs to `~/.cargo/bin/` instead of `~/bin/`
  - `~/.cargo/bin` is the default Rust bin directory, automatically in PATH for Rust users
  - No need to manually add directory to PATH

## [10.0.0-alpha.7] - 2026-01-24

### Codebase Cleanup

Major cleanup removing orphaned files, consolidating documentation, and fixing organizational issues.

### Deleted (29 files)

- **Documentation**: `docs/INSTALLATION.md`, `docs/VERSION_HISTORY.md`, `FP&A_TEST_COVERAGE_AUDIT.md`
- **ADRs**: `ADR-003-EDITOR-EXTENSIONS.md` (superseded by ADR-005)
- **Schemas**: `forge-v1.0.schema.json.deprecated`, `.asimov/protocols.json`
- **Scripts**: `bin/release.sh`, `bin/session-end.sh`, `references.yaml`
- **Examples**: 4 orphaned .rs debug scripts
- **Test data**: 6 redundant test files, 11 files consolidated into 2

### Renamed/Moved (14 files)

- `ADR-004-XLFORMULA-EQUIVALENCE.md` → `ADR-011-XLFORMULA-EQUIVALENCE.md` (fix duplicate number)
- `ADR-024-SELF-UPDATE-REMOVAL.md` → `ADR-024-SELF-UPDATE.md` (fix misleading title)
- Design docs converted to ADRs: `ADR-033-EXCEL-EXPORT`, `ADR-034-EXCEL-IMPORT`, `ADR-035-RICH-METADATA`
- `test-data/v1.0/` → `test-data/examples/` (contents are v5.0.0, not v1.0.0)
- `test-data/v4_*.yaml` → `test-data/advanced/`
- `test-data/quota_forecast.yaml` → `examples/`

### Updated (14 files)

- Fixed ADR cross-references (ADR-012, ADR-015, ADR-030)
- Updated `00-OVERVIEW.md` stats (60→173 functions, 183→2133 tests)
- Fixed `.markdownlint.json` duplicate keys
- Updated `schema/README.md` to document both v1.0.0 and v5.0.0 schemas
- Removed unused `async-trait` dependency
- Fixed clippy warnings in `schema.rs` and `update.rs`

### Consolidated

- 8 function test files → `test_all_functions.yaml`
- 3 IF test files → `test_if_function.yaml`
- Archived CHANGELOG v7.x and earlier → `docs/CHANGELOG_ARCHIVE.md` (2567→662 lines)

## [10.0.0-alpha.6] - 2026-01-24

### Rebranding: RoyalBit to Mollendorff AI

Complete organizational rebrand to disassociate from cryptocurrency scammers who hijacked the RoyalBit name.

### Changed

- **Crate renamed**: `royalbit-forge` → `mollendorff-forge`
- **GitHub repository**: `royalbit/forge` → `mollendorff-ai/forge`
- **Website**: `royalbit.ca/forge` → `mollendorff.ai/forge`
- **Author email**: `admin@royalbit.ca` → `admin@mollendorff.ai`
- **All source files**: Updated `use royalbit_forge` → `use mollendorff_forge`
- **Schema $id URLs**: Updated to `mollendorff-ai/forge`
- **Documentation**: All ADRs, README, FEATURES.md updated
- **Editor extensions**: Zed and VSCode extensions updated
- **Config files**: .cargo/config.toml, rustfmt.toml, audit.toml
- **.asimov files**: project.yaml, warmup.json updated

### Why Rebrand?

The "RoyalBit" name (company founded 2006) was hijacked by unrelated cryptocurrency scammers:

- **UK FCA Warning (Oct 2024)**: Official warning about "Royalbit Miners" - unauthorized firm
- **Fraudulent domains**: royalbit.ltd (trust score 38/100), royalbit.top, royal-bit.club
- **HYIP Ponzi schemes**: Offering impossible returns (155-580% in days)
- **Sources**: [FCA Warning](https://www.fca.org.uk/news/warnings/royalbit-miners), [Scam Detector](https://www.scam-detector.com/validator/royalbit-ltd-review/)

## [10.0.0-alpha.5] - 2026-01-03

### Changed

- **Self-update command restored** per ADR-024
  - `forge update` now functional against GitHub releases
  - Valid now that forge is public on GitHub

## [10.0.0-alpha.4] - 2026-01-02

### CLI Documentation: schema + examples commands

Two new CLI commands for improved discoverability and self-documentation.

### Added

- **`forge schema` command** - Display JSON schemas for model validation
  - `forge schema --list` - List available versions (v1.0.0, v5.0.0)
  - `forge schema v1` - Output v1.0.0 schema (scalar-only models)
  - `forge schema v5` - Output v5.0.0 schema (arrays, tables, advanced features)
  - Pipeable: `forge schema v5 > schema.json` for IDE integration

- **`forge examples` command** - Show runnable YAML examples
  - `forge examples` - List all 9 available examples
  - `forge examples <name>` - Display example YAML with comments
  - `forge examples <name> --run` - Display and execute example
  - `forge examples --json` - Machine-readable list for tooling

- **9 Example YAML Files** (`examples/` directory)
  - `monte-carlo.yaml` - Probabilistic simulation with distributions
  - `scenarios.yaml` - Probability-weighted scenario analysis
  - `decision-tree.yaml` - Sequential decisions with backward induction
  - `real-options.yaml` - Option pricing for managerial flexibility
  - `tornado.yaml` - One-at-a-time sensitivity analysis
  - `bootstrap.yaml` - Non-parametric confidence intervals
  - `bayesian.yaml` - Probabilistic graphical models
  - `variance.yaml` - Budget vs actual with VARIANCE functions
  - `breakeven.yaml` - Break-even with BREAKEVEN functions

- **ADR-032** - Documents schema/examples command design decisions

### Technical

- Schemas and examples embedded at compile-time via `include_str!()`
- Zero network dependency, works offline
- Examples guaranteed to match binary version
- 7 new unit tests for schema/examples commands

## [10.0.0-alpha.3] - 2025-12-30

### CI/CD, crates.io, and Multi-Arch Releases

This release establishes the full CI/CD pipeline and multi-platform distribution.

### Added

- **GitHub Actions CI** - Automated test, lint, build on every push
- **GitHub Actions Release** - Multi-arch builds triggered on version tags
- **crates.io publishing** - `mollendorff-forge` published automatically on release
- **README badges** - CI status, crates.io version, license badge
- **forge-e2e CI/CD** - Same pipeline for E2E validation tool

### Release Artifacts (5 platforms)

- `forge-x86_64-unknown-linux-musl.tar.gz` - Linux x86_64 (static musl)
- `forge-aarch64-unknown-linux-musl.tar.gz` - Linux ARM64 (static musl)
- `forge-x86_64-apple-darwin.tar.gz` - macOS Intel
- `forge-aarch64-apple-darwin.tar.gz` - macOS ARM (Apple Silicon)
- `forge-x86_64-pc-windows-msvc.zip` - Windows x86_64

### Fixed

- **proc-macro build failure** - Removed `+crt-static` from GNU targets in `.cargo/config.toml`
  - CI tests run on GNU/glibc (dynamic linking for proc-macros)
  - Release builds use musl targets (fully static)
- **forge-lsp archive error** - Removed non-existent binary from release workflow

### Binary Contents

Each release archive contains:
- `forge` - Main CLI tool
- `forge mcp` - MCP server for Claude Desktop/IDEs (was `forge-mcp`)
- `forge serve` - REST API server (was `forge-server`)

## [10.0.0-alpha.2] - 2025-12-29

### Documentation and README Overhaul

- **README.md** - Complete rewrite highlighting technical capabilities
- **FEATURES.md** - Updated function labels and descriptions
- **MARKET_ANALYSIS.md** - Updated competitive analysis
- **ADR-031** - License architecture decision record
- **Editor extensions** - Updated VSCode and Zed README files

## [10.0.0-alpha.1] - 2025-12-29

### Documentation Overhaul for Public Release

- **README.md** - Rewritten for open source release
- **FEATURES.md** - Updated function descriptions
- **VERSION_HISTORY.md** - Updated with accurate stats

## [10.0.0-alpha.0] - 2025-12-29

### BREAKING: Unified Single Binary

Forge is now a single binary with all 173 functions. Previous feature-gated builds consolidated.

### Removed

- Feature-gated build variants and Cargo.toml feature flags
- ~330 cfg attributes for conditional compilation
- Conditional stub functions in statistical.rs, financial.rs
- Conditional Makefile build targets

### Changed

- Single binary: `forge` (6.3MB) with all 173 functions
- Simplified CLI help
- Updated version to 10.0.0-alpha.0

### Stats

- 1297 tests passing
- 47 files changed, 84 insertions, 659 deletions
- Zero feature gates in codebase

## [9.9.6] - 2025-12-29

### Fixed

- **FORGE-011**: ISERROR now detects NA() as error value
  - Location: `src/core/array_calculator/evaluator/info.rs:18-28`
  - IFERROR now catches NA values like Excel

### Verified

- **FORGE-010**: INVALID - Could not reproduce, arrays load correctly

## [9.9.5] - 2025-12-28

### Changed

- **Test consolidation complete**: All unit tests moved inline per Rust idiom
  - Eliminated `src/core/array_calculator/tests/` directory (40+ files)
  - Eliminated `src/cli/commands/tests/` directory (20+ files)
  - Tests now inline in evaluator files using `#[cfg(test)] mod tests`
  - Integration/E2E tests remain in `../forge-e2e/`

### Evaluators Updated

- `evaluator/math.rs`: math, math_edge_cases, numeric_edge_cases
- `evaluator/trig.rs`: trig tests
- `evaluator/text.rs`: text, text_edge_cases, string_edge_cases
- `evaluator/logical.rs`: logical, logical_edge_cases, comparison_edge_cases
- `evaluator/advanced.rs`: advanced, advanced_function_edge_cases
- `evaluator/aggregation.rs`: aggregation tests
- `evaluator/array.rs`: array, array_function_edge_cases
- `evaluator/conditional.rs`: conditional, conditional_function_edge_cases
- `evaluator/forge.rs`: forge tests
- `evaluator/dates.rs`: date tests
- `evaluator/lookup.rs`: lookup tests

### Test Results

- Unit tests: 1496 passed (consolidated from 2006 - duplicates removed)
- Test coverage: 100% (173/173 functions)
- Zero warnings
- Zero tests/ directories in src/

## [9.9.4] - 2025-12-28

### Added

- **HLOOKUP tests**: 9 comprehensive tests for horizontal lookup function
  - `test_hlookup_exact_match` - exact match with FALSE range_lookup
  - `test_hlookup_range_match` - approximate match finding largest value <= lookup
  - `test_hlookup_default_range_lookup` - default TRUE behavior
  - `test_hlookup_value_not_found` - error handling
  - `test_hlookup_text_exact_match` - text value lookups
  - `test_hlookup_first_element`, `test_hlookup_last_element` - boundary tests
  - `test_hlookup_single_element` - single element array
  - `test_hlookup_range_lookup_boundary` - exact boundary values
  - File: `src/core/array_calculator/tests/lookup/lookup_advanced.rs`

### Verified

- **Monte Carlo tests**: 57 tests confirmed in `src/monte_carlo/*.rs` (inline pattern)
- **Information function tests**: 14 tests confirmed in `src/core/array_calculator/evaluator/info.rs`

### Test Results

- Unit tests: 1965 passed (was 1956, +9 HLOOKUP)
- Test coverage: 100% (173/173 functions)
- All gaps closed

### Notes

- Swarm analysis initially reported 16 untested functions
- Investigation revealed MC and Information functions were already tested inline (Rust pattern)
- Only HLOOKUP was actually missing dedicated tests

## [9.9.3] - 2025-12-21

### Fixed

- **FORGE-003**: DATEDIF Y and YD calculation errors (CRITICAL, 30 tests)
  - Y unit: Now counts only complete years (checks anniversary date)
  - YD unit: Calculates days since last anniversary correctly
  - MD unit: Uses actual days in previous month, not fixed 30
  - YM unit: Adjusts for incomplete months

- **FORGE-004**: COLUMNS(table) returns 1 instead of column count (7 tests)
  - COLUMNS now checks if argument is a table reference and returns column count
  - File: `src/core/array_calculator/evaluator/lookup.rs`

- **FORGE-005**: Table validation rejects valid test data (10 tests)
  - Deferred column length validation to calculation time
  - Only validates when row formulas are present (row-wise operations)
  - Tables with independent columns (used as separate arrays) now load correctly

- **TRIM function**: Now collapses multiple internal spaces to single space (Excel behavior)
  - Was only removing leading/trailing spaces
  - File: `src/core/array_calculator/evaluator/text.rs`

### Test Results

- E2E tests: 602 passed, 40 failed (was: 569 passed, 49 failed)
- Fixed 33 test cases
- Remaining 40 failures are forge-e2e test file issues:
  - Test files using undefined functions (D, GCD, FACT)
  - Test files with wrong argument counts (XIRR, PERCENTILE, COUNTUNIQUE)
  - Features not supported by `forge calculate` (scenarios, MC functions)
  - Expected behavior differences (floating point epsilon comparison)

### Notes

- FORGE-001 (Boolean equality with numbers) was already working correctly
- Unit tests: All 1956 tests pass

## [9.9.2] - 2025-12-17

### Added

- **FORGE-EXPORT-001**: Excel export for v5.0.0 scalar models (CRITICAL)
  - Scalar groups now export to separate worksheets (e.g., `utilities`, `scenario_probs`, `analysis`)
  - Each scalar group becomes its own worksheet with Name/Value columns
  - Cross-group formula references translated to Excel syntax: `scenario_probs.p_aligned` → `'scenario_probs'!B2`
  - Monte Carlo formulas (`MC.*`) export as calculated values with original formula in cell comment
  - Scalars without dots (e.g., `tax_rate`) go to default "Scalars" worksheet

### Changed

- `ExcelExporter::export_scalars()` now creates grouped worksheets instead of single "Scalars" sheet
- Added `ScalarLocation` struct to track worksheet and row for each scalar
- Added `translate_grouped_scalar_formula()` for cross-worksheet references

### Impact

- Unblocked DANEEL publication - all game theory models can now export to Excel
- Models affected: game-theory-asi-race.yaml, game-theory-asi-race-mc.yaml, game-theory-asi-bridge.yaml, alignment-bayesian-network.yaml, asi-decision-tree.yaml, asimov-real-options.yaml

## [9.9.1] - 2025-12-17

### Fixed

- **FORGE-MC-001**: Monte Carlo dependent formula evaluation broken (CRITICAL)
  - `forge simulate` sampled MC.* functions correctly but didn't propagate values through dependent formulas
  - All downstream calculations returned 0.0 instead of computed values
  - Fix: Changed simulate command to use `run_with_evaluator()` instead of `run()`
  - Each iteration now: substitutes sampled values → runs ArrayCalculator → extracts computed outputs
  - Added regression test

### Impact

- Unblocked DANEEL paper probabilistic analysis
- All Monte Carlo models with dependent calculations now work correctly

## [9.8.0] - 2025-12-17

### Added

- **ADR-027**: E2E Test Migration Strategy
- **MIGRATION_INVENTORY.md**: Complete test file inventory

### Changed

- **E2E Test Migration to forge-e2e**: Completed full migration using 8 parallel agents
  - Phase 1 (4 agents): Documentation & ADRs
  - Phase 2 (4 agents): Test file migration
  - Phase 3: Cleanup & validation

### Migration Summary

| Category | Files | Tests | Destination |
|----------|-------|-------|-------------|
| Roundtrip | 10 | 59 | forge-e2e/tests/e2e/roundtrip/ |
| Edge Cases | 9 | 143 | forge-e2e/tests/e2e/edge/ |
| E2E CLI | 7 | 70 | forge-e2e/tests/ |
| YAML Data | 34 | - | forge-e2e/tests/e2e/ |

### forge-e2e ADRs Created

- ADR-001: Testing Philosophy (unit vs e2e vs roundtrip)
- ADR-002: External Validation Engines (Gnumeric, R, Python)
- ADR-003: Edge Case Discovery Process
- ADR-004: Statistical Function Validation

### Result

- forge unit tests: 1,643 passing
- forge-e2e: 272+ tests migrated
- Context window now manageable for Claude

## [9.7.0] - 2025-12-17

### Verified

- **BUG-010 to BUG-013**: Confirmed already fixed by v9.6.0 changes
  - BUG-010: Boolean-number comparison in IF (`=IF(TRUE = 1, 1, 0)`) - works
  - BUG-011: String literal comparison in IF (`=IF("ABC" = "abc", 1, 0)`) - works
  - BUG-012: TRIM internal spaces consistent (`=LEN(TRIM("  a  b  "))` = 4) - works
  - BUG-013: `0^0` returns 1 (Excel convention) - works

### Added

- ADR-026: FPGA/HFT Acceleration (deferred post-capitalization)
- Performance optimization milestones to roadmap (SIMD, Rayon, GPU, Algorithmic)

### Changed

- Cleaned up roadmap: removed completed items, all history in CHANGELOG.md
- All 13 bugs (BUG-001 through BUG-013) now resolved

## [9.6.1] - 2025-12-17

### Fixed

- **Release asset naming**: Fixed Makefile to use expected naming convention
  - Binaries now correctly renamed before GitHub release upload

## [9.6.0] - 2025-12-17

### BUG-003 to BUG-009 Fixes - Edge Cases

Fixed multiple bugs discovered by E2E testing.

### Fixed

- **BUG-003**: TRUE/FALSE boolean literals now recognized in formulas
- **BUG-004**: Boolean vs Number comparison works (TRUE = 1, FALSE = 0)
- **BUG-005**: DATE rollover for invalid day params (e.g., Feb 29 in non-leap year → Mar 1)
- **BUG-006**: Verified ISERROR already implemented (no changes needed)
- **BUG-007**: EOMONTH function now available
- **BUG-008**: & concatenation operator added to tokenizer and evaluator
- **BUG-009**: DATE() now returns Excel serial number (not text string)

### Added

- `Token::Boolean(bool)` to tokenizer for TRUE/FALSE literals
- `Expr::Boolean(bool)` to parser AST
- `&` operator support for string concatenation
- Day overflow/underflow handling in DATE function
- Edge case test YAMLs

### Changed

- DATE() returns `Value::Number` (Excel serial) instead of `Value::Text`
- `values_equal()` handles Boolean vs Number comparisons
- String comparison remains case-insensitive (correct Excel behavior)

## [9.5.0] - 2025-12-17

### BUG-002 Fix - DATE Subtraction Now Works

Fixed date subtraction returning "Left operand must be a number" error.

### Fixed

- **DATE subtraction**: `=DATE(2024,12,31) - DATE(2024,1,1)` now returns `365`
- All date arithmetic operations now work correctly

### Changed

- `Value::as_number()`: Now coerces date strings (YYYY-MM-DD) to Excel serial numbers
- Added tests for date subtraction (leap year, non-leap year scenarios)

### Root Cause

The `as_number()` method didn't recognize date strings. DATE() returns "2024-06-15" (text) but binary operators require numbers. Fixed by adding date string → Excel serial coercion in `as_number()`.

## [9.4.0] - 2025-12-16

### BUG-001 Fix - Calculate Engine Missing Functions

Fixed mismatched feature gates that caused some functions to be listed but not evaluable.

### Fixed

- **Trig functions**: SIN, COS, TAN, ASIN, ACOS, ATAN now work in calculate
- **Math functions**: EXP, LN, LOG10, INT, SIGN, TRUNC, PI now work in calculate

### Changed

- `evaluator/math.rs`: Removed incorrect feature gates from math functions
- `evaluator/mod.rs`: Trig module always included
- `evaluator/trig.rs`: Corrected function availability

### Root Cause

Function registry listed functions as available but evaluator had mismatched feature gates, causing functions to appear in `forge functions` but fail in `forge calculate`.

## [9.3.0] - 2025-12-16

### Build Simplification - Full-Featured Default

Changed build system so default build includes all features.

### Changed

- **Default build is full-featured** - `cargo build` produces complete binary
- **Tests run everything by default** - `cargo test` covers all ~2700 tests
- Updated ~489 cfg attributes across the codebase
- Updated Makefile build targets
- Updated Cargo.toml binary definitions

### Added

- **ADR-025**: Build simplification architecture decision record

### Rationale

- Improves developer experience (no feature flags needed)
- Ensures complete test coverage by default
- Simplifies CI/CD pipeline

## [9.2.0] - 2025-12-16

### Self-Update Command Removal - Dead Code Cleanup

Removed the non-functional `forge update` command.

### Removed

- `src/update.rs` (28KB) - Update checking and binary replacement logic
- `tests/update_tests.rs` (4KB) - Unit tests for update module
- `Update` command from CLI
- 3 integration tests for update command

### Changed

- Updated README.md - removed update from commands list
- Updated docs/cli/README.md - removed update section

### Added

- **ADR-024**: Self-Update Removal architecture decision record

### Rationale

The `forge update` command pointed to a non-existent release endpoint. ~32KB of dead code removed. (Restored in v10.0.0-alpha.5 after GitHub releases were set up.)

## [9.1.0] - 2025-12-15

### CLI Commands for Prediction Methods

Added CLI commands for all prediction analysis methods.

### Added

- `scenarios` command - probability-weighted scenario analysis
- `decision-tree` command - backward induction solver
- `real-options` command - Black-Scholes and Binomial Tree pricing
- `tornado` command - sensitivity visualization
- `bootstrap` command - non-parametric confidence intervals
- `bayesian` command - Bayesian network inference

### Changed

- Updated --help header with current stats (2703 tests)
- Updated documentation with Monte Carlo and prediction methods

## [9.0.0] - 2025-12-15

### Bayesian Networks - Causal Probabilistic Modeling

Module for probabilistic graphical models with belief propagation.

### Added

- **Bayesian Networks module** (`src/bayesian/`)
  - Directed acyclic graphs (DAG) with conditional probability tables
  - Variable elimination inference (exact inference)
  - Evidence propagation and belief updating
  - pgmpy-validated calculations
- **ADR-023**: Bayesian Networks architecture decision record

### Features

- Discrete nodes with finite states
- Conditional probability tables (CPTs)
- Forward and backward reasoning
- Most likely explanation (MPE)
- YAML/JSON export of results

## [8.7.0] - 2025-12-15

### Bootstrap Resampling - Non-Parametric Confidence Intervals

Module for statistical inference without distribution assumptions.

### Added

- **Bootstrap module** (`src/bootstrap/`)
  - Resampling with replacement
  - Percentile confidence intervals
  - BCa (bias-corrected accelerated) method
  - Multiple statistics: mean, median, std, var, percentile
- **ADR-022**: Bootstrap Resampling architecture decision record

## [8.6.0] - 2025-12-15

### Tornado Diagrams - Sensitivity Visualization

Module for one-at-a-time sensitivity analysis.

### Added

- **Tornado module** (`src/tornado/`)
  - Input range sensitivity calculation
  - Ranked impact visualization
  - JSON/CSV export for charting
  - R sensitivity package validated
- **ADR-021**: Tornado Diagrams architecture decision record

## [8.5.0] - 2025-12-15

### Real Options Analysis - Valuing Managerial Flexibility

Module for options-based project valuation.

### Added

- **Real Options module** (`src/real_options/`)
  - Black-Scholes closed-form pricing
  - Binomial Tree (Cox-Ross-Rubinstein) for American options
  - Greeks: delta, gamma, vega, theta, rho
  - Option types: defer, expand, contract, abandon, switch, compound
  - QuantLib-validated calculations
- **ADR-020**: Real Options architecture decision record

## [8.4.0] - 2025-12-15

### Decision Trees - Sequential Decision Modeling

Module for backward induction analysis.

### Added

- **Decision Trees module** (`src/decision_trees/`)
  - Backward induction solver
  - Node types: Decision, Chance, Terminal
  - Optimal path identification
  - DOT export for Graphviz visualization
  - SciPy/NumPy validated
- **ADR-019**: Decision Trees architecture decision record

## [8.3.0] - 2025-12-15

### Scenario Analysis - Discrete Branching

Module for Base/Bull/Bear analysis with probability weights.

### Added

- **Scenarios module** (`src/scenarios/`)
  - Probability-weighted expected value calculation
  - Discrete mutually exclusive outcomes
  - Per-scenario and aggregate reporting
  - R weighted.mean() validated
- **ADR-018**: Scenario Analysis architecture decision record

### Stats for v8.3.0-v9.0.0

| Module | Tests | Status |
|--------|-------|--------|
| Scenario Analysis | 18 | Pass |
| Decision Trees | 15 | Pass |
| Real Options | 32 | Pass |
| Tornado Diagrams | 19 | Pass |
| Bootstrap | 21 | Pass |
| Bayesian Networks | 23 | Pass |
| **Total New Tests** | **128** | Pass |

---

For versions prior to v8.0.0, see [Changelog Archive](docs/CHANGELOG_ARCHIVE.md)
