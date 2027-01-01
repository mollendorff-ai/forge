# ADR-054: A Date Is a Date

**Status:** Accepted
**Date:** 2026-11-10
**Decided by:** the maintainer asked for date columns as real dates in Excel (roadmap T3-EXPORT-DATES) and left the design to Claude; the design is Claude Fable 5.2's

---

## Context

In a Forge model a date is the text `2026-01-31`. `forge export` wrote it to the workbook as that text. The roadmap item asked for real dates, for charts, filters and pivots, and warned about one thing: `LEFT(month, 4)` is `2026` in Forge and would be `4605` on Excel's day number.

Measuring before changing anything showed that text was not a safe place to stay. With dates as text in the workbook, these formulas gave one answer in Forge and another in both Gnumeric and LibreOffice, with no warning (`d` is a column of four dates, `v` of numbers):

| Formula | Forge | Excel, dates as text |
| --- | --- | --- |
| `=IF(d > DATE(2026, 6, 1), 1, 0)` | 0, 0, 1, 0 | 1, 1, 1, 1 (text is "greater" than any number) |
| `=IF(EDATE(d, 0) = d, 1, 0)` | 1, 1, 1, 1 | 0, 0, 0, 0 |
| `=MIN(t.d)`, `=MAX(t.d)`, `=SUM(t.d)` | the day numbers | 0 |
| `=COUNT(t.d)` | 4 | 0 |
| `=YEAR(MAX(t.d))` | 2026 | 1899 |
| `=SUMPRODUCT((t.d > DATE(2026, 2, 1)) * t.v)` | 90 | 100 |

A column calculated with `EDATE(d, 1)` was the text `2026-02-28` in Forge and the number 46081 in the workbook, shown as a number.

Forge itself was of two minds. A date was a number in `MAX(t.d)` over a column and ignored in `MAX(d, DATE(2026, 6, 1))` in a row; `COUNT(d, e, n)` counted only the number; `COUNTIF(t.d, ">2026-02-01")` counted nothing; `d = DATE(2026, 1, 31)` was FALSE for that very date; `TEXT(d, "yyyy")` was `"46053"`; and `d + 1` was `"2026-01-311"`, because `+` joined text whenever one side was text (`"5" + 1` was `"51"`, where Excel gives 6).

## Decision

1. **A date is a date.** In a model it is written `2026-01-31`, and that is its text. Wherever a formula reads a number, it is its day number, the days since 1899-12-30, which is Excel's number for every date from 1900-03-01 on. This was already so in arithmetic, in `<` and `>`, in the date functions and in aggregates over a column. It is now so everywhere:
   - `=` and `<>`: a date equals its day number (`d = DATE(2026, 1, 31)`). Other text is never equal to a number, as in Excel (`"5" = 5` is FALSE).
   - A single date in an aggregate counts as a number: `MAX(d, DATE(2026, 6, 1))`, `MIN`, `SUM`, `AVERAGE`, `COUNT(d, e, n)`.
   - A criterion compares dates: `COUNTIF(t.d, ">2026-02-01")`, `SUMIFS(t.v, t.d, ">=2026-02-01", t.d, "<=2026-02-28")`.

2. **`+` adds and `&` joins, as in Excel.** `"5" + 1` is 6, a date plus 1 is the next day's number, and text that is neither a number nor a date is `#VALUE!` with a message that names `&` and `CONCAT`. `&` is new in Forge formulas; it binds less than `+` and more than a comparison.

3. **`TEXT(value, format)` reads Excel's format codes**, a defined part of them: digits `0` and `#`, a point, `,` between digits, `%`, `E+00`, literals (also between digits, `0000-00-00`), and dates (`yyyy`, `mmm`, `dddd`...). Any other code (sections with `;`, times, fractions) is an error that says so. A format Forge does not know must not come out as a wrong string, as `"#,##0.00"` did (`1234.50`).

4. **A column of dates is written to the workbook as dates**: the day number, with the number format `yyyy-mm-dd`. A column is one of dates when every value is a full date from 1900-03-01 on, whether typed in or calculated (`EDATE(d, 1)`, a period column). A column of months (`2026-01`), of earlier dates, or of dates mixed with other text stays text, as before.

5. **A formula reads each date the way Forge reads it there:**

   | Where | Forge | Workbook |
   | --- | --- | --- |
   | a number is read | `=YEAR(d)`, `=e - d`, `=d + 1`, `=IF(e > d, 1, 0)` | the cell: `=YEAR(A2)` |
   | text is read | `=LEFT(d, 4)`, `=name & "-" & d`, `=ISNUMBER(d)` | `=LEFT(TEXT(YEAR(A2)*10000+MONTH(A2)*100+DAY(A2), "0000-00-00"), 4)` |
   | a date is written in the formula | `=IF(d > "2026-06-01", 1, 0)` | `=IF(A2 > DATE(2026, 6, 1), 1, 0)` |
   | a criterion | `=COUNTIF(t.d, ">2026-02-01")` | `=COUNTIF(range, ">" & DATE(2026, 2, 1))` |
   | a value is passed on | `=IF(v > 15, d, "2000-01-01")` | what the reader of the result reads: `=IF(C2 > 15, A2, DATE(2000, 1, 1))` |

   The text of a date is written with `TEXT(..., "0000-00-00")` over the year, month and day, not with `TEXT(A2, "yyyy-mm-dd")`: Excel reads date codes in the language it runs in (`aaaa-mm-jj` in French), and a workbook must give the same answer in Montreal as in Toronto. For the same reason a date in a criterion is its day number, not text for Excel to parse.

   A formula column that holds dates in Forge must give dates in the workbook, so its formula's outermost value must be a date (a date column, `EDATE`, `IF` of dates, `PREV`...). `=UPPER(d)` holds date text made by a text function: it is written as values.

6. **Text that holds a date is not read as a number in the workbook.** A column that is `n/a` in some rows and a date in others, or holds a date before 1900-03-01, stays text. Forge reads each date in it as its day number where a number is read (decision 1); Excel reads text there: greater than any number, skipped by `MAX` and `SUM`, equal to no number. So a formula that reads a number from such a column (`YEAR(maturity)`, `maturity > DATE(2026, 6, 1)`, `maturity = DATE(2026, 1, 31)`, `MAX(loans.maturity)`, a criterion with a date or a comparison) is written as its values, with a warning. One that reads its text is the same in both and stays a formula: `maturity = "n/a"`, `maturity = "2026-01-31"`, `LEFT(maturity, 4)`, `COUNTIF(loans.maturity, "n/a")`, `MATCH("2026-12-01", loans.maturity, 0)`.

   **Amended 2026-11-10 (roadmap T1-TEXT-NUMBERS): the same holds for any text with a digit in it.** A text column of numbers (`"5"`, `"1,200"`), of months (`2026-01`) or of codes is read as a number its own way by each: in a column Forge reads `"5"` as 5 where Excel reads text (`SUM` 7 and 0 over `["5", "apple", "2", "x"]`, `COUNTIF(">3")` 1 and 0), and Excel turns into a number text Forge does not (`"5%"`, `"2026-01"`). A column with a digit in some row is treated as above: a formula that reads a number from it is written as values, one that reads its text stays live. Two more rules close the rest:
   - **Ordering text is not written live**: `<`, `>`, `<=` or `>=` with text on either side. Excel puts any text above every number and orders text by its letters; Forge stops with an error, so under `IFERROR` the two give different answers (`IFERROR(IF(s > 3, 1, 0), -1)` is -1 for `apple` in Forge and 1 in Excel).
   - **Text made in a formula is not read as a number** (`LEFT(name, 2) * 1`): what it holds is known only once calculated. `VALUE(LEFT(name, 2))` says what is meant and stays a formula.

   A column of words (no digit in any row) reads the same in both: as a number it is nothing in `SUM` and `SUMPRODUCT`, and an error in arithmetic. Those formulas stay live. Forge's own calculation is not changed by this: the decision is about the workbook, which must never compute something else without saying so. Whether Forge itself should read `"5"` in a column as Excel does is a separate question, not decided here.

7. **A place with no rule is written as values, with a warning.** The rules cover what both engines confirm (the list is in `src/excel/workbook_refs/dates/mod.rs`). A date read any other way (`SUMPRODUCT(t.d, t.v)`, a date looked up in text, a date inside a `LAMBDA`, a formula column that gives dates in some rows and numbers in others) is not guessed.

8. **`forge import` reads date cells as dates** (a cell with a date format and no time of day, whatever the format), and reads a formula over dates only if it is the same calculation in Forge: if Forge would write that very formula for some Forge formula, that Forge formula is what comes in. So `=LEFT(TEXT(YEAR(A2)*10000+..., "0000-00-00"), 4)` comes back as `=LEFT(d, 4)`, and `=A2 > DATE(2026, 6, 1)` as `=d > "2026-06-01"`. A workbook's own `=LEFT(A2, 4)` on a date cell is `4605` in Excel and would be `2026` in Forge: it is imported as its values, with a warning. `=A2 + 30` shown as a date is a number in Forge, the day number the cell holds. Decision 6 holds on the way in too: a workbook with `2026-01-31` in text cells (every Forge before this one wrote them so) has `=IF(A2 > DATE(2026, 6, 1), 1, 0)` at 1 in every row, and Forge would compare dates. It is imported as its values, with a warning; `=LEFT(A2, 4)` there is the same in both and comes in as a formula.

## Evidence

- **forge-e2e-gnumeric, `tests/edge/edge_real_dates.yaml`**: 68 cases over a date column, a period column and a text column that holds dates in some rows, with expected values from the same calculation in Python (`datetime`). Gnumeric recalculates 66 of them and LibreOffice 2 (`XLOOKUP`, `UNIQUE`). The 1,367 cases that were there pass unchanged.
- **Every rule was written against a measurement**: ten probe models with 469 formula cells, and the three shipped examples with a period column with 1,932 more. Each cell's recalculated value in LibreOffice, and whether it is text or a number, was compared with what Forge cached; Gnumeric recalculated the same workbooks. One cell differs in LibreOffice, and not because of dates: `YEARFRAC` from the last day of February to a 31st (roadmap T1-YEARFRAC-FEB). Five more differ in Gnumeric, and they are Gnumeric 1.12's own: `DATEDIF(..., "D")` (three cells) and `XIRR` on date cells give `#VALUE!` there and Forge's number in LibreOffice, and so does the formula that `COUNTUNIQUE` of a text column is written as (`MMULT` over `EXACT`). On the six of those models that the build before this change calculates (the others use `&`), the same check finds 57 different cells of 165.
- **Text that holds a date** (`n/a`, `2026-01-31`, `2026-12-01`, `none`), with its formulas live as rc.11 wrote them: `IF(maturity > DATE(2026, 6, 1), 1, 0)` is 1 in every row in both engines, and in Forge 0 for January, 1 for December and an error for the other two; `MAX` of the column is 0 in both and December's day number in Forge; `maturity = DATE(2026, 1, 31)` is 0 in every row in both and 1 for January in Forge, now that a date equals its day number.
- **`TEXT`**: 51 formats compared. Forge gives what both engines give in 44, and what one of them gives in 6 more, where the two differ and Forge follows Excel's rule (the digits shown are rounded from 15 significant digits). One is not confirmed by either: `TEXT(-0.001, "0.00")`, where Forge gives `-0.00` and both engines `0.00`.
- **Round trip**: export, import and calculate again gives every value of nine of the probe models and of the three examples back, and the original formulas for all but the ones written as values. The tenth has a formula column that gives a date in some rows and 0 in others, under a first row that is a date: the import says that Forge will not read that column, and Forge does not.
- **A model without dates is not touched**: of the 43 workbooks exported from the examples and the test data, 40 are part for part what the build before this change wrote; the other three are the examples with a period column. The 64 calculation outputs of the comparison corpus are byte for byte what they were.
- **Not checked in Excel.** Gnumeric and LibreOffice stand in for it. Three things would be worth one look in Excel, and are easy on a phone: `=TEXT(-0.001, "0.00")`, `=TEXT(20260131, "0000-00-00")` and `=COUNTIF(A1:A4, ">" & DATE(2026, 2, 1))` over four date cells.

## Alternatives considered

- **Leave dates as text.** It keeps `LEFT(month, 4)` simple and keeps the eight wrong answers above. Rejected.
- **`TEXT(cell, "yyyy-mm-dd")` for the text of a date.** Shorter, and wrong in every Excel that is not English.
- **A date type in Forge**, apart from text. A YAML file has no date type that every editor and diff shows the same way, and every existing model writes dates as text. The text stays; what it means is settled.
- **Excel's meaning for text functions** (`LEFT(d, 4)` as `4605`). It would make the YAML lie: the file shows `2026-01-31`.
- **Keep `+` joining text.** It is not Excel's `+`, the export wrote it as `+`, and a date plus one day is the most common date formula there is. `&` is what Excel users type.
- **Write every unknown place live and hope.** The earlier export did, and that is where the wrong answers came from. A place is live when it has a rule and a test in two engines.
- **Read a workbook's dates by pattern on import** (undo `TEXT(...)`, turn `DATE(...)` into text where it looks right). The import instead asks one question, "would Forge have written this?", which has no heuristics to get wrong.

## Consequences

- **A model that used `+` to join text now stops** with `#VALUE!: + adds numbers; use & or CONCAT to join text`. No test, example or validation case did.
- **`d = DATE(...)` is now TRUE for the same day**, a single date now counts in `MAX`, `MIN`, `SUM`, `AVERAGE` and `COUNT`, and a criterion with `>` or `<` and a date now compares. Each was a wrong answer.
- **`TEXT` with a format outside the list is an error** where it was a string, right or wrong.
- **An exported workbook with dates is not the workbook it was**: date cells, and other formulas over them. Its formulas over text-read dates are longer.
- **Excel shows a formula's date as a date only where Forge's column is one of dates.** `=d + 1` is a number in Forge and in the workbook (46054).
- **Still text in the workbook**: months (`2026-01`), dates before 1900-03-01, and a column that mixes dates with other text. A formula that reads a number from the last two is in the workbook as its values (decision 6). `forge import` cannot give back a mixed column that starts with a date: a YAML column that starts with a date is a column of dates. The import says so.
- **A workbook with dates as text loses formulas on import** that it kept before: `=YEAR(A2)` on the text `2026-01-31` gives 2026 in Excel as in Forge, and is imported as its values all the same, because no rule here says which readings of text Excel shares. A workbook exported by rc.11 or earlier is such a workbook; exporting the model again gives date cells.
- **Times are not read.** A cell with a time of day is imported as Excel's number, and `TEXT` has no `h:mm`. Forge has dates only.
- **A workbook in the 1904 date system** (old Mac files) has its date cells read as the right dates; day numbers calculated in it are 1,462 lower than Forge's.
- Found on the way and not part of this decision (roadmap): `YEARFRAC` from the last day of February to a 31st with basis 0 gives 300/360 where both engines give 301/360; and `forge functions` lists `Y`, `M`, `D`, `YD`, `YM` and `MD`, which are units of `DATEDIF`, not functions.

## Addendum (2026-12-13): a condition reads a date as its day number

For roadmap E-DATE-READ-AS-A-NUMBER (engine), found by the audit lane on 2026-12-09. Written by Claude Opus 5.5, in the engine lane, under the delegation the maintainer gave the lane's coordinator; TYPE, ISNUMBER and ISTEXT of a date are not decided here (E-DATE-TYPE-AND-ISNUMBER waits for the maintainer's Excel), nor N of a date, which another item changes in the evaluator and must change in the export with it.

Decision 1 says that wherever a formula reads a number, a date is its day number. A condition reads a number in Excel: IF's page says a number other than 0 is TRUE, and AND's, OR's and XOR's pages read a range's numbers and leave out its text. A date cell is a number in Excel, so `IF(A2, 1, 2)` is 1 and `AND(A2:A4)` TRUE. Forge read the date's text there: `AND(g.d)` over a column of dates was `#VALUE!`, and decision 5's table sent a condition to the text row, so `forge export` wrote `IF(TEXT(YEAR(A2)*10000+..., "0000-00-00"), 1, 2)`, which is `#VALUE!` in every spreadsheet.

1. **A condition is a place where a number is read.** IF's condition, each condition of IFS, the arguments of AND, OR, XOR and NOT, and a date in a range given to AND, OR or XOR are the date's day number, which is TRUE: a date from 1900-03-01 on is day 61 or later. Decision 5's table gains a row: `=IF(d, 1, 2)`, `=AND(t.d)` in Forge are `=IF(A2, 1, 2)`, `=AND('t'!$A$2:$A$5)` in the workbook. SWITCH already compared its value with each case as `=` does, a date equal to its day number (decision 1); the export now also compares a date with plain text live, since neither engine finds a date equal to text that holds none (`SWITCH(d, "x", 1, 2)` is 2 in both).
2. **Text that may be a date stays where decision 6 puts it.** A condition over a column that mixes dates with other text (`n/a`) is written as its values: Forge reads a date there as TRUE and Excel reads text, which IF refuses and AND leaves out. Text shaped like a date before 1900-03-01 is no date in Forge either, and is left out of AND as text is.
3. **A `DATE` before 1900-03-01 is Excel's serial, and the number it is in Forge.** Excel's day 1 is 1900-01-01 and its 1900 has a 29 February that never was, so `DATE(1900, 1, 1)` is 1, `DATE(1900, 2, 28)` 59, `DATE(1900, 2, 29)` and `DATE(1900, 3, 0)` 60, `DATE(1900, 1, 0)` 0 (Excel shows it as 1900-01-00), and a serial below 0 is `#NUM!`. Forge counted these days from 1899-12-30, a day more (`DATE(1900, 1, 1)` was 2), and read a serial below 61 back a day early (`DAY(1)` was 31); YEAR, MONTH and DAY now read serial 0 as 1900-01-00 and 60 as 1900-02-29, as Excel does. Such a `DATE` is a number in Forge, not date text, so where text is read the workbook has the call itself, not `TEXT(...)` of it: `ISNUMBER(DATE(1900, 1, 1))` is TRUE in both, where the workbook said FALSE. The export knows this only of a `DATE` that reads no cell, which it calculates on its own; a `DATE` of a cell that gives such a day in some row is still written as a date's text there, a limit, as no rule reads a value known only once calculated. Gnumeric 1.12 is no judge for serial 0 and serial 60: it has neither. A weekday before 1900-03-01 is the real calendar's, a documented difference from Excel (ruled by the maintainer 2026-12-17: correctness first, as LibreOffice and Google Sheets answer): `WEEKDAY(0)` is 1, since day 0 is 1899-12-31, a Sunday, where Excel gives 7, and `WEEKDAY(60)` and `EDATE(60, 0)` are `#NUM!`, since day 60 names no day of the calendar, where Excel gives 4 and 60 (`weekdays_before_march_1900_follow_the_real_calendar`, `src/core/array_calculator/evaluator/serial.rs`).
4. **A date written in braces is a date in Forge** (ADR-060), so `AND({"2024-01-15"})` is TRUE, where Excel leaves text in an array out (`#VALUE!`). The export already writes such a constant as its values, so no workbook says otherwise.

Held by the unit tests `a_date_in_a_range_is_its_day_number`, `a_date_of_the_model_as_a_condition_is_true`, `a_condition_reads_a_date_as_its_day_number`, `a_date_before_march_1900_is_the_number_it_is` and `dates_before_march_1900_are_excels_serials`, by 77 blind cases written from Excel's pages by a fresh agent on Sonnet 5.5 (`dates_as_conditions_blind`; the 4 on a `DATE` before 1900-03-01 failed until decision 3), and end to end by the 83 cases of `validation/gnumeric/tests/functions/dates_as_conditions.yaml`, 76 recalculated by Gnumeric 1.12.

## Addendum (2026-12-13): N, ISNUMBER, ISTEXT, ISNONTEXT and TYPE read a date as a number

For roadmap E-DATE-TYPE-AND-ISNUMBER and the N part of E-DATE-READ-AS-A-NUMBER (engine), answered by the maintainer's Excel for iPhone on 2026-12-13: `=ISNUMBER(DATE(2024,1,15))` is TRUE, `=TYPE(DATE(2024,1,15))` 1 and `=ISTEXT(DATE(2024,1,15))` FALSE. Written by Claude Opus 5.5, in the engine lane, under the delegation the maintainer gave the lane's coordinator.

Decision 5's table put `=ISNUMBER(d)` among the places where a date's text is read. Excel holds a date as a number, and these functions answer what a value is, so that row was Forge's own answer, not Excel's.

1. **A date is a number to N, ISNUMBER, ISTEXT, ISNONTEXT and TYPE.** `N(d)` is its day number (45306 for 2024-01-15), `ISNUMBER(d)` TRUE, `ISTEXT(d)` FALSE, `ISNONTEXT(d)` TRUE and `TYPE(d)` 1, for a date from `DATE`, `EDATE` or `EOMONTH`, a date input and a date column's cell. In the workbook each is written over the date cell (`=ISNUMBER(A2)`), which Gnumeric 1.12 and LibreOffice recalculate to the same figures. The list is `READ_DATES` in `src/excel/workbook_refs/dates/kinds.rs`.
2. **Text that is text stays text, a date's shape or not.** Text typed in the formula (`"2024-01-15"`, or inside an array constant), and text made by `&` or a text function (`TEXT`, `LEFT`, `CONCAT` and their like), is text to these functions, as in Excel: `N("2024-01-15")` is 0, `ISTEXT(DATE(2024,1,15) & "")` TRUE. The export keeps such text as written. Gnumeric 1.12 reads `N("2024-01-15")` as a date (45306), so that case is judged by LibreOffice. Such text stays text when it is handed on (decided by the maintainer 2026-12-16: follow Excel): by a LET name, IF, CHOOSE, IFS, SWITCH, INDEX, VLOOKUP, HLOOKUP, XLOOKUP, SORT, UNIQUE, FILTER or a LAMBDA parameter, so `LET(x, "2024-01-15", N(x))` and `N(INDEX({"2024-01-15","x"}, 1))` are 0, as the maintainer's Excel gives (`n_of_text_shaped_as_a_date_is_the_maintainers_excel`, `src/core/array_calculator/evaluator/info/text.rs`). A date-shaped value held in the model is still a date (decision 3). A lookup is not one of these functions: **date text typed as the value to look up finds its day number** (ruled by the maintainer 2026-12-31: keep Forge's rule), as `=` compares a date (decision 1 of this ADR), so `XLOOKUP("2024-01-15", {45306}, {"hit"}, DATE(2024,1,15))` is `hit`, where Excel finds no number for a text and gives the fallback (`date_text_looked_up_finds_its_day_number`, the same file).
3. **What is not settled here.** A date-shaped text held in the model (`label: "2024-01-15"`, quoted) is a date to Forge, which has no date type in YAML (Alternatives considered: a date type in Forge), where Excel's text cell is text: `ISTEXT(inputs.label)` is FALSE in Forge and TRUE in Excel. **Ruled by the maintainer on 2026-12-14: a date-shaped value in the model, quoted or not, is a date**, as decision 1 says, so `ISTEXT(inputs.label)` is FALSE and `N(inputs.label)` 45306; reading a quoted value as text is an open option for the features lane (F-QUOTED-VALUE-AS-TEXT), not a decision. `forge import` writes a workbook's `DATE(2023,12,31)` as the text `"2023-12-31"` (decision 8), which N and these functions then read as text: `N(DATE(2023,12,31))` is 0 after `forge export` and `forge import`, 45291 in Excel (roadmap E-IMPORTED-DATE-READ-AS-TEXT).

Held by the unit tests `isnumber_istext_and_type_of_a_date_are_the_maintainers_excel`, `a_date_scalar_and_a_date_columns_cell_in_a_model`, `n_of_a_date_is_its_day_number` and `a_date_is_a_number_to_n_and_the_is_functions_and_typed_text_is_text`, by blind cases written from Excel's pages by fresh agents on Sonnet 5.5 (`the_blind_cases_hold`), and by the Gnumeric cases of `validation/gnumeric/tests/functions/information_of_an_array.yaml` and `test_a_date_is_no_text_to_istext` in `edge_real_dates.yaml`.

## Addendum (2026-12-14): Forge orders text as Excel does, and the export writes it live where it is plain

For roadmap A-ADR-054-TEXT-ORDER (the engine's E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER and E-LOGICAL-ABOVE-NUMBERS). Decision 5's rule "Ordering text is not written live" described a Forge that stopped with an error on `<`, `>`, `<=` and `>=` with text. That Forge is gone. The original text is kept.

1. **Forge orders as Excel does** (`excel_kind_order`, `src/core/array_calculator/evaluator/operators.rs`): every number, then every text (by its letters, without case), then FALSE, then TRUE. So `IFERROR(IF(s > 3, 1, 0), -1)` is 1 for `apple` in both, and decision 5's example no longer differs. A date written as text (four, two and two digits, from 1900-03-01) is still its day number (decisions 3 and 4); other text, `"2"` and `"1-2-3"` included, is text. `SORT` uses the same order.
2. **The export writes it live where the text is plain** (`src/excel/workbook_refs/dates/rewrite.rs`): a side that is text of ASCII letters, digits and spaces, written in the formula or a column of it, with a number or a date beside it read as a number. It is still written as values, with a warning, where Forge may order the text otherwise than Excel: a date as text, text the formula makes or chooses (`IF`, `LEFT`, a `LET` name), and letters beyond plain ASCII. Decision 5's line is therefore true only of those cases.

Held by the unit tests `blind_cases_of_the_order_of_kinds` (the evaluator), and `plain_words_are_read_and_ordered_the_same` and `text_forge_may_order_otherwise_is_written_as_values` (the export).

