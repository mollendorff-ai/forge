# 16 - Known risks and debt

What is known and not fixed, in one place: each risk with its effect, the lane and roadmap item that own it, and the day it was last read against the code or the source that shows it. The pages before this one found most of them ([12](12-SECURITY.md#gaps-found), [13](13-LIMITS.md#gaps-found), [14](14-CROSSCUTTING.md#gaps-found), [15](15-USER-PATHS.md#gaps-found)); the rest were spread over the roadmaps, `clippy.toml` and [docs/SESSIONS.md](../SESSIONS.md).

A risk with an item is fixed by that item, in its lane. A risk marked _accepted_ was decided and is left as it is, for the reason given; it is here so that the decision is read again, not forgotten. Each release reads this page ([MAINTAINING.md](../MAINTAINING.md#making-a-release), step 4): a row whose item is done goes to [Closed](#closed), and a date older than the last release means the row is read again. `validation/repo/src/risks.rs` fails first when an open row names an item that is in no roadmap, or one that is done in a row not marked accepted.

Read on 2026-12-08, on `main` at c67a2f43, for release 10.0.0-rc.45, and again after it at 27cb2da4 and, for the audit lane's findings, at 77b232c4; read again on 2026-12-09 at d6e9b514 for release 10.0.0-rc.46, which fixes typed `TRUE` and quoted numbers in a function's arguments (no row named them) and leaves the row of a range's booleans and numeric text open; read again on 2026-12-09 at c6770713 for release 10.0.0-rc.47, which closes the rows of `INDEX`'s column argument and of a range's booleans (numeric text in a range stays open, E-RANGE-NUMERIC-TEXT) and adds the warning on `MC.Lognormal`; read again on 2026-12-09 at 30348c1a for release 10.0.0-rc.48, which fixes a `LET` or `LAMBDA` name bound to a typed value (no row named it) and leaves every row above open; read again on 2026-12-16 at bbb02351 for release 10.0.0-rc.51, which moves no row and dates the two measured ones (the tool list, 27,979 bytes, and the WebAssembly module, 2,395,768 bytes gzipped). Most rows were filed from the investigator sessions of 2026-12-07, which checked Forge's answers against Excel, LibreOffice, Gnumeric, R, scipy, QuantLib and exact solutions; each item holds its figures. Read again on 2026-12-19 for rc.52, which moves no row: every row is dated after rc.50, and the measured ones (the tool list, the WebAssembly module) are not measured again, since `the_tool_list_stays_short` and the module ceiling of ADR-070 hold them in CI.

## Using Forge

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| `--root` is a limit on what a request names, not a sandbox | A process that changes links inside the root while a request runs can reach past it; the check runs before the command (`src/path_root.rs`) | accepted ([12](12-SECURITY.md#threats-and-what-stops-each)): give no untrusted process write access inside the root | 2026-12-11 |
| `forge_export` and `forge_import` write over any file inside the root | A request, or an agent misled by a document it read, can replace a file that is not a model | engine, E-EXPORT-IMPORT-TARGETS | 2026-12-11 |
| Neither server has a timeout or a rate limit | A slow request runs to its end, and so does one whose client has gone | accepted: a proxy in front ([13](13-LIMITS.md)) | 2026-12-11 |
| `forge serve` has no TLS | Its token crosses the network in clear | accepted: a TLS proxy in front ([08](08-API-SERVER-ARCHITECTURE.md)) | 2026-12-11 |
| A Bayesian network's inference takes nearly the cube of its nodes | 43 s for a chain of 2,000 | engine, E-BAYESIAN-COST | 2026-12-11 |
| `forge import` takes the square of a workbook's rows | 30 s for 100,000 rows; no limit on a workbook's size | engine, E-IMPORT-QUADRATIC | 2026-12-11 |
| `forge import` reads a workbook in the 1904 date system as if it were 1900 | Every date is 1,462 days early, with no warning; differences of dates come out right, so the model looks fine | engine, E-IMPORT-1904-DATES | 2026-12-11 |
| `forge import` drops a column's empty cells at the bottom | The table it writes has columns of different lengths, and `forge validate` refuses it | engine, E-IMPORT-TRAILING-EMPTY-CELLS | 2026-12-11 |
| `forge import` keeps a formula whose result is text as a formula | It says the formula was kept, and the model it writes does not calculate | engine, E-IMPORT-TEXT-FORMULAS | 2026-12-11 |
| `forge bayesian` answers evidence that cannot happen | It prints a posterior of zeros and a most likely state, where a named query refuses | engine, E-BAYESIAN-IMPOSSIBLE-EVIDENCE | 2026-12-11 |
| Scenario probabilities within 0.001 of 1 are used as written | A chance of profit of 100.09%, and an input that is 3,000 in every scenario expected at 3,002.7 | engine, E-SCENARIO-PROBABILITIES-NORMALISED | 2026-12-11 |
| Switch and compound real options are refused | A flexibility of either kind cannot be valued until they take the inputs a valuation needs | features, F-REAL-OPTIONS-SWITCH-COMPOUND-INPUTS | 2026-12-11 |
| The value of information prints an input the runs cannot tell from zero as 0, and gives Latin hypercube plain Monte Carlo's standard error | An input worth 262 reads as worthless at 5,000 runs; the standard error is about seven times too large | features, F-VALUE-OF-INFORMATION-UNSURE-ZERO; engine, E-VOI-SE-LATIN-HYPERCUBE | 2026-12-11 |
| A break-even stops within 0.0001 of the output, not at the input's precision, and `forge insights` gives a step output's bisection midpoint | An acquisition's break-even of 49.61 where the root is 49.5845; a status said to reach 0 at 5% away where it does at 3.81% | engine, E-BREAK-EVEN-TOLERANCE, E-INSIGHTS-STEP-OUTPUTS | 2026-12-11 |
| `forge variance` and `forge compare` leave out included scalars, and variance treats a budget of 0.0001 or less as zero | The one input that changed has no line; a small budget is n/m, and an alert at the threshold depends on binary noise | engine, E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE, E-VARIANCE-SMALL-BUDGETS-AND-THRESHOLD | 2026-12-11 |
| A YAML file Forge writes leaves `yes`, `no`, `on` and `off` unquoted | YAML 1.1 readers (PyYAML) read the bagel's states as booleans | engine, E-YAML-OUTPUT-OLD-BOOLEANS | 2026-12-11 |
| Messages that name the wrong thing or nothing | An empty column 'mixes' no kinds; a scalar with no value is an 'Unknown name'; a tornado end's error names neither input nor end; a scenario or `--vary` that names a formula replaces it in silence; `-0.0%` | engine, E-EMPTY-COLUMN-MESSAGE, E-EMPTY-SCALAR-MESSAGE, E-ANALYSIS-MESSAGES-NAME-THE-PLACE, E-NEGATIVE-ZERO-AND-PRECISION | 2026-12-11 |

## Answers that differ from a spreadsheet

Each is a figure Forge gives where Excel, LibreOffice and Gnumeric agree on another, or a refusal where they calculate. The workbook `forge export` writes calculates Excel's figure, so the model and its workbook disagree.

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| A failed cell has no value, so `IFERROR` and `ISERROR` in another cell cannot catch it | A ratio in one cell and its guard in another leave the model with no answer, where the workbook `forge export` writes calculates | features, F-ERROR-VALUES-ACROSS-CELLS | 2026-12-11 |
| `FILTER`, `SORT`, `SUM` and comparisons give a number where Excel gives an error or another order | A `FILTER` that matches nothing sums to 0 (`#CALC!`); `SUM(1, "x")` is 1 (`#VALUE!`); `FILTER`'s `if_empty` and `SORT`'s order are refused | engine, E-EXCEL-ERRORS-FILTER-SORT-TYPES; features, F-FILTER-SORT-UNIQUE-ARGUMENTS | 2026-12-11 |
| Twenty-five Excel functions are unknown to Forge, among them `AVERAGEA`, `RANK.AVG`, `LOOKUP`, `SUMSQ` and `CEILING.MATH` | A model cannot use one, and a workbook that does is not imported with that formula | features, F-MORE-EXCEL-FUNCTIONS | 2026-12-11 |

## Checks that rest on review

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| Nothing holds forge-wasm's `TOOLS` to the MCP tools | A tool added to one way in and not the other goes unseen ([14](14-CROSSCUTTING.md#one-engine-behind-four-ways-in)) | engine, E-WASM-TOOLS-HELD | 2026-12-11 |
| Nothing fails when a `static` or cache that outlives a call is added | Two calls with the same files could give different answers, in a server or in Studio's worker | engine, E-NO-GLOBAL-STATE | 2026-12-11 |
| No test calculates, exports and imports a model with Unicode names end to end | A regression in one step breaks `hypothèses.coût_unitaire` with every unit test green | engine, E-UNICODE-NAMES-TESTED | 2026-12-11 |
| No spec tests a Monte Carlo sampler, its Latin hypercube draws or its correlations alone | A sampler that drifts passes while the results built on it stay within the R specs' tolerance; checked by hand against scipy on 2026-12-07 | engine, E-SAMPLER-GOODNESS-OF-FIT | 2026-12-11 |
| The Bayesian networks are compared with R by sampling, within 2 to 5 points | A posterior 3 points wrong passes; the engine was exact by hand to 5.6e-16 | engine, E-BAYESIAN-EXACT | 2026-12-11 |
| Real options are compared on price only, and expected shortfall, `simulate --seek` and goal-seek not with R at all | A Greek or a tail figure could drift unseen; each was right by hand against QuantLib and closed forms on 2026-12-07 | engine, E-REAL-OPTIONS-QUANTLIB, E-RISK-METRICS-VS-R | 2026-12-11 |
| No other engine calculates a whole example, and the printed output in `docs/EXAMPLES.md` and the posts is not run | A cross-sheet or included-file error in an exported workbook, or an output block gone stale (four were), goes unseen | engine, E-EXAMPLES-IN-LIBREOFFICE, E-RUN-EXAMPLES-AND-POSTS | 2026-12-11 |
| Full coverage does not show that an answer is right, and a test may assert Forge's own figure | The sixteen findings of E-WRONG-ANSWER-TEST-RULE were all in code at 100%; the tests already written are not known to take their figures from outside Forge, and the check on a new fix sees only that its test exists | engine, E-TEST-FIGURES-SOURCED | 2026-12-11 |
| `validation/games` judges a population's stability at a tie by the first difference alone | The suite fails Forge where Forge is right (seed 202641: s62, s68) | engine, E-GAMES-STABLE-AT-A-TIE | 2026-12-11 |

## Ceilings close to their limit

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| MCP `tools/list` is about 27,979 bytes of the 28,000 `the_tool_list_stays_short` allows (`src/mcp/server.rs`) | A new tool or field fails the test until other text is shortened | whichever lane adds to it, by [the CI page](../SESSIONS-CI.md); no item | 2026-12-16, the debug build of `main` |
| Studio's WebAssembly module is 2,395,768 bytes gzipped of ADR-070's 3,000,000 | Past the ceiling, `ci.yml`'s `forge-wasm` job fails; a library is never replaced for size alone under it (AGENTS.md) | engine, by ADR-070 | 2026-12-16, CI on `main` |

## Dependencies and the build

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| Crates allowed in two versions: getrandom and r-efi (jsonschema, ADR-072), syn 2 and 3, hashbrown 0.14 and 0.17 (yaml-edit through rowan, ADR-075) | A larger build and two copies to audit; each allowance ends when its library stops bringing the duplicate (`clippy.toml`, counted in `validation/repo/src/no_skipping.rs`) | the maintainer; release, T1-NO-SKIPPING | 2026-12-11 |
| A malicious version of a dependency with no advisory yet | It passes `cargo audit`, Dependabot and CodeQL until one is written | accepted ([12](12-SECURITY.md#the-supply-chain)) | 2026-12-11 |
| `install.sh` and `forge update` check only the checksum beside the archive | A tampered release with a matching `checksums.txt` installs; only `gh attestation verify` or `cosign verify-blob`, run by hand, proves the workflow built it | accepted (SECURITY.md) | 2026-12-11 |
| GitHub's shortage of macOS arm64 runners | Install jobs are cancelled with no steps and no log | accepted, E-INSTALL-MACOS-QUEUE: re-run the job ([the CI page](../SESSIONS-CI.md)) | 2026-12-11 |
| A GitHub Actions outage | A push gets no run, or a check stays queued for an hour (2026-12-02) | accepted: wait, never push an empty commit ([the CI page](../SESSIONS-CI.md)) | 2026-12-11 |
| `.well-known/security.txt` expires on 2027-11-26 and no test fails when it passes | Security reports lose their stated address | release, at a release before that date ([MAINTAINING.md](../MAINTAINING.md#making-a-release), step 2) | 2026-12-11 |
| Scorecard's Branch-Protection, Code-Review, CII-Best-Practices and Contributors are settings, not code | A low score the code cannot raise | the maintainer; release, S-SCORECARD-SETTINGS | 2026-12-11 |
| A test of `forge serve`'s export compares two workbooks' sizes, which can differ by a byte (the time each was made) | The pre-commit hook or CI fails once in a while on a change that broke nothing | engine, E-EXPORT-BYTE-COUNT-FLAKE | 2026-12-11 |

## Reaching users and agents

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| An agent with nothing installed never looks for a tool | Forge reaches an agent only once a person installs it or names it ([15](15-USER-PATHS.md#what-the-agent-trials-found)) | manual, decided with M-QUESTION-PAGES-TRIAL | 2026-12-11 |
| The plugin is not yet in Anthropic's plugin directory; the first try failed | Claude Code's users who look there do not find it | features, F-PLUGIN-DIRECTORY | 2026-12-11 |
| Outside listings show an old Forge (LobeHub: the Elastic-2.0 licence) | A reader meets the wrong licence and wording | release, T1-LISTINGS | 2026-12-11 |
| The skill and the docs are read from `main`, the binary is the last release | A flag merged since the release is named where the binary refuses it (`forge schema --summary`, 2026-12-05) | every lane, by [the CI page](../SESSIONS-CI.md); accepted for the skill, which an agent follows as it reads it ([12](12-SECURITY.md#threats-and-what-stops-each)) | 2026-12-11 |

## Closed

A risk leaves the tables above when its item is done, with the day and what closed it. The latest:

| Risk | Closed |
| --- | --- |
| A range's numeric text was counted by `SUM`, `COUNT`, `AVERAGE` and the other aggregates: `SUM` of a column of `x, "3", y` was 3 where Excel's is 0 | 2026-12-17, E-RANGE-NUMERIC-TEXT (#906): a range's numeric text is left out of the aggregates, as in Excel, and an operator reads text as `VALUE` does; the item stays open only for `COUNTIF` of `'01`, `'1` and `'3` against 1 and 3, which waits on the maintainer's Excel |
| The R comparison's specs of scenarios, variance and break-even loaded no test, and reported no failure | 2026-12-16, E-R-SPECS-THAT-RUN-NOTHING: a spec file that loads no test fails the run, and the three files run against R |
| `INDEX(range, 0)` and a column of 0 were refused: `SUM(INDEX(d.v, 0))` where Excel sums the whole column, and `INDEX(t.v, 3, 0)` where Excel gives the third value | 2026-12-13, F-TEXT-ORDER-AND-INDEX-ZERO and F-INDEX-COLUMN-ZERO: a row or column of 0 is the whole column or row, as Microsoft's INDEX page says; `<` on text was #823's |
| `UNIQUE` told case apart, and `SORT` returned nothing for text and logical values and dropped empty cells: `ROWS(SORT(d.g))` of four names was 0 | 2026-12-13, E-UNIQUE-SORT-TEXT: `UNIQUE` compares text without case, and `SORT` keeps every row, numbers first, then text without case, then FALSE and TRUE, then empty cells, as measured in Excel |
| `ROWS`, `COLUMNS` and `SUMPRODUCT` did not tell a row from a column: `ROWS({1,2,3})` was 3 (Excel 1), and `SUMPRODUCT` of a row and a column 14 (`#VALUE!`) | 2026-12-13, E-ROW-AND-COLUMN-SHAPE and E-ARRAY-FUNCTIONS-ON-A-ROW: an array keeps its rows and columns through constants, operators, `SEQUENCE`, `RANDARRAY`, `UNIQUE`, `SORT` and `FILTER`, which `ROWS`, `COLUMNS`, `INDEX` and `SUMPRODUCT` read, and a row and a column make a table under an operator (E-ROW-BY-COLUMN-TABLE) |
| A decision tree took probabilities outside 0 to 1, and dropped the subtree of a branch with both `value:` and `next:` | 2026-12-13, E-DECISION-TREE-INPUT-CHECKS: both are refused, naming `node.branch` |
| A tornado's `steps` and real options' `monte_carlo_iterations` are checked and not used | 2026-12-13, E-UNUSED-ANALYSIS-KEYS: both refused, saying why: `monte_carlo_iterations` whatever its value (`method: monte_carlo` is a tree of 200 steps), and a tornado's `steps` other than 2 (a tornado calculates each input at its low and its high) |
| `TRUE` or `FALSE` compared with a number with `<` or `>` was taken as a number: `TRUE>100` was 0 where Excel and the exported workbook give 1 | 2026-12-13, E-LOGICAL-ABOVE-NUMBERS: `<`, `>`, `<=` and `>=` order every number, then every text, then FALSE, then TRUE, as Excel does; text that spells a number stays text (E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER) |
| `forge export` left empty the cells of an included file with `MC.` inputs, and cached its formulas as 0: the bagel's year profit was 68,978.97 in LibreOffice against 786.32 at plan | 2026-12-13, E-EXPORT-INCLUDE-AT-PLAN: an included file is calculated at plan, so LibreOffice recalculates the bagel's workbook to 786.32; a formula that reads an include of an include is written as its value, with the reason |
| `forge import` wrote an Excel table's structured reference, or a whole column, as a value: `=SUM(SalesTbl[revenue])` became 165, and the model stopped following its inputs | 2026-12-12, F-IMPORT-STRUCTURED-REFERENCES: `Table[col]`, `Table[[#Data],[col]]`, the row forms and a whole column of a table's sheet inside `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `PRODUCT` and `MEDIAN` are read as the table's column; `[#All]`, `[#Headers]`, `[#Totals]`, a bare column and `COUNTA` over a whole column stay values with a warning. An Excel table's totals row is a row of the sheet's table to the importer, so `Table[col]` over such a table stays a value |
| `XMATCH` and `XLOOKUP`'s next smaller or larger read `TRUE` as 1: `XMATCH(1.5, {TRUE, 0.5}, -1)` was 1 where Excel's is 2 | 2026-12-12, E-XMATCH-LOGICAL-AS-NUMBER: the closest match takes only values of the lookup value's kind, a logical is none for a number |
| `XLOOKUP` and `XMATCH` found no next smaller or larger text: all 30 approximate text cases of the sweep gave the not-found value | 2026-12-12, E-XLOOKUP-TEXT-APPROXIMATE: the next smaller or larger text is found, compared without case as `MATCH` does |
| A row formula that gave text in some rows turned its numbers into text and an empty input into an empty text, so `ISNUMBER`, `COUNT`, `MATCH` and `SUMPRODUCT` over the column differed from Excel's | 2026-12-09, E-MIXED-FORMULA-COLUMN: each row keeps the kind of value its formula gave, and an empty input gives 0, as in Excel; a column whose first row is `TRUE` keeps its numbers too, and one whose first row is a number no longer refuses its text |
| `MC.Lognormal` took the value's mean and standard deviation, where R and Excel take the logarithm's, and `MC.Lognormal(4.6, 0.47)` copied from R drew values near 4.6 with no error | 2026-12-09, F-LOGNORMAL-LOG-PARAMETERS-WARNING: `forge validate`, `forge simulate` and the MCP and REST results warn, with the conversion, when the arguments look like a logarithm's |
| `INDEX` ignored its column argument: `INDEX({1,2,3}, 1, 3)` was 1 where Excel's is 3, and a column past the last gave a number, not `#REF!` | 2026-12-09, E-INDEX-COLUMN-ARGUMENT: a row constant is indexed by its column, and a column past the array is `#REF!`, as in Excel |
| A range's `TRUE` and `FALSE` were counted by `SUM`, `COUNT`, `AVERAGE` and the other aggregates: `SUM` of a column of `true, false, true` was 2 where Excel's is 0 | 2026-12-09, E-RANGE-BOOLEANS-AND-TEXT: a column's or an array's logical values are left out by the aggregates, `IRR`, `NPV`, `CORREL` and the conditional ones, and a logical criterion meets logical values only, as in Excel. Numeric text in a range is still counted: E-RANGE-NUMERIC-TEXT |
| No guide lesson brought a workbook in from Excel | 2026-12-08, M-GUIDE-EXCEL: [From a workbook to a model and back](../guide/excel.md), its commands run by the guide check |
| `TRUE` and numeric text typed as an argument were dropped: `NPV(0.1, -1000, TRUE, 500, "700")` was -495.87 where Excel's is -54.50 | 2026-12-08, E-TYPED-LOGICAL-AND-TEXT-ARGS: a logical value or a number in text typed into a value list counts, as in Excel. Those in a column or an array, which Excel leaves out, are still counted: E-RANGE-BOOLEANS-AND-TEXT |
| `forge validate` on a file of games alone warned 'No tables or scalars found' and passed, a game that does not solve included | 2026-12-08, F-VALIDATE-GAMES-ONLY: games and a Bayesian network are a model to check, and the output names them |
| `forge serve`'s five endpoints of their own answered a failure as 200 with `success: true`, and a body with no `Content-Type` as a plain-text 415 | 2026-12-08, F-REST-FAILURES-LOOK-LIKE-SUCCESS: 422 `{success: false, error}` with the MCP tool's message, and the body read as the tools' endpoints read it (ADR-081, addendum of 2026-12-08) |
| A tracked file `json` at the root is a debug print committed by mistake | 2026-12-08, E-STRAY-JSON-FILE: the release lane removed it |
| A decision tree's `--vary` did not say the node's other branches share what the varied one leaves | 2026-12-08, F-TREE-VARY-REST: the printed line names the rest, and `forge_decision_tree`'s description says so |
| A fix for a wrong answer needed no test of the reported case | 2026-12-08, E-WRONG-ANSWER-TEST-RULE: the rule is in AGENTS.md and CONTRIBUTING.md, and `lanes.rs` fails a `### Fixed` entry in `changelog.d/` that names no test that exists |
| `^` grouped right to left: `=2^3^2` was 512 in Forge and 64 in Excel and in the workbook `forge export` writes | 2026-12-08, E-POWER-LEFT-TO-RIGHT: `^` groups left to right, and the printer of `forge export`'s date rewrite keeps a power on its right in parentheses |
| XNPV and XIRR kept the fraction of a date: 123.7145 where Excel's whole days give 123.6735 | 2026-12-08, E-XNPV-WHOLE-DAYS: each date is truncated to its day, as in Excel and LibreOffice |
| A decision tree, or a Bayesian network's order, was walked by recursion: a chain of 5,000 nodes ended `forge serve` and `forge mcp` with a stack overflow | 2026-12-07, E-DEEP-TREE-STACK: the walks keep a stack of their own; chance nodes nested more than 1,000 deep are refused (`MOST_CHANCE_LEVELS`) |
| `forge serve`'s own endpoints calculated on the runtime's threads, so a slow request held up `/health`, and a body over 2 MB was answered in plain text | 2026-12-07, F-SERVE-SLOW-ENDPOINTS (`off_response`, `too_large`) |
| A page of another origin could call `forge serve`'s tool routes with a `text/plain` body | 2026-12-06, #638 (`listed_origin`) |
| The VS Code extension job failed on a 429 from raw.githubusercontent.com | 2026-12-06, M-VSCODE-GRAMMAR-VENDORED: the grammars are in the repository |
| `install.sh` could not find the latest release on a limited network and named an old one | 2026-11-28, E-INSTALL-LATEST-FALLBACK |
