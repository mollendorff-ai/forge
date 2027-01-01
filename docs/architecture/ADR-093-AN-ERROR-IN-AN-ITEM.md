# ADR-093: An Error in One Item of an Array Stays in Its Item

**Status:** Accepted (2026-12-15) by the engine lane; the maintainer may revise it. Built: `Value::Error`, made by the functions that work item by item and by the operators, read item by item by the IS functions, `IFERROR` and `IFNA`, and met as the formula's error by everything else (roadmap E-ERROR-IN-AN-ITEM)
**Date:** 2026-12-15
**For:** roadmap E-ERROR-IN-AN-ITEM; `src/core/array_calculator/evaluator/error_item.rs`

---

## Context

In Excel an array can hold an error in one item: `SQRT({4;-1})` is `{2;#NUM!}`, `1/{1;0}` is `{1;#DIV/0!}`, and `FIND("B", {"b";"B"})` is `{#VALUE!;1}`. A function that reads an error as an answer reads it in that item alone: `IFERROR(SQRT({4;-1}), 0)` is `{2;0}`, and `SUMPRODUCT(--ISNUMBER(SEARCH(x, range)))`, the usual way to count the cells that hold a text, counts the items where `SEARCH` found it.

Forge had no error value inside an array. An item whose result was an error failed the whole argument, so a function that reads an error as an answer read the whole array as one error: `IFERROR(1/{1;0}, 0)` gave 0, one value, in silence (Excel `{1;0}`, SUM 1). E-TEXT-FUNCTIONS-OF-AN-ARRAY (2026-12-12) tagged an item's error and had the IS functions, `TYPE`, `IFERROR` and `IFNA` refuse it, so the silent answer became a refusal, and `SUMPRODUCT(--ISNUMBER(FIND("B", UPPER(d.t))))` could not be written.

## Decision

1. **An item's error is a value: `Value::Error`.** It holds the error's message, as an evaluation's error does. Only an item of an array holds one; a formula's value, a cell, a scalar and a column never do.

2. **The functions that work item by item and the operators keep it in its item.** A function of one value given an array (`each_item.rs`: `LEN`, `SQRT`, `FIND`, `MOD` and the rest) gives each item its own result, an error included, and reads an item in error as that error, so `LEN(SQRT({4;-1}))` is `{1;#NUM!}`. An operator over arrays does the same, the left item's error first (`{4;-1}^0.5`, `1/{1;0;2}+1`). Arrays given to such a function pair up by row and column, as the operators pair them: an array of one row or one column is repeated along the other's, so `MOD({7;8;9}, {2,3})` is three rows of two, and past an array's rows or columns an item is `#N/A`, as in Excel, where Forge refused two lengths and paired a row with a column item by item.

3. **Only what reads an error as an answer, or picks an item without reading it, sees the item.** The IS functions (`ISNUMBER`, `ISTEXT`, `ISNONTEXT`, `ISLOGICAL`, `ISBLANK`, `ISERROR`, `ISNA`, and `ISERR`, new here) and `IFERROR` and `IFNA` work item by item; `TYPE` of an array is 64, whatever its items hold; `COUNT` skips an item in error, which is no number, and `COUNTA` counts it, as Excel's pages say; `IF` keeps each item's error, of its condition (text that is no logical value is `#VALUE!` in its item, where Forge read it as FALSE) or of the branch it chooses; `NOT` of an array does the same; `INDEX` picks an item in error as any other, and is that error if it picks it; `ROWS` and `COLUMNS` count it; `MATCH` of several values looks each up alone, its `#N/A` in its item; and what hands a value on keeps its items' errors: `CHOOSE`'s choice, `LET`'s result, a `LAMBDA`'s call, `IFS`'s and `SWITCH`'s result. Each evaluates its argument through `error_item::holding`.

4. **Everything else meets the first item in error as the formula's error.** `evaluate` turns an array that holds an error into that error, naming the item (`SQRT of negative number (item 2 of 2)`), unless its caller asked to hold it. So `SUM`, `AVERAGE`, `MAX`, `SUMPRODUCT`, `FILTER`, `SORT`, a value `LET` binds, a lookup's table and a cell meet the error, as Excel's `SUM` of an array holding one is that error, and no function can skip an item in error as it skips text.

5. **An error met where Excel may answer is not read as an answer.** When the reader is a cell's formula, or an aggregate whose answer in Excel is the error of any item it reads (`SUM`, `AVERAGE`, `MAX`, `MIN`, `PRODUCT`, `SUMPRODUCT`, `MEDIAN`, the standard deviations and variances, `AND`, `OR`, `XOR`, `NPV`; IF's and NOT's own condition), the error is plain, and `IFERROR(SUM(SQRT({4;-1})), 0)` is 0, as in Excel. Any other reader may answer in Excel where Forge meets the error: `SORT(SQRT({4;-1}))` is `{2;#NUM!}` there. Its error says so (`error_item::unread`), and `IFERROR`, `IFNA`, the IS functions and `TYPE` refuse it rather than read it as an answer, so `SUM(IFERROR(SORT(SQRT({4;-1})), 0))` is refused, where taking the fallback would give 0 for Excel's 2. A reader not yet in decision 3's list is safe by default: an error, never a wrong figure, and moving it into the list is a change of its own. Each function call records what kind of reader it is in the context while it runs (`EvalContext::reader`). Since 2027-01-01 the list of aggregates is longer by 27: `LARGE`, `SMALL`, the percentiles and quartiles, `MODE`, `GEOMEAN`, `VARP`, `STDEVP`, `CORREL`, `SLOPE`, `INTERCEPT`, `RSQ`, `FORECAST`, the covariances, `IRR`, `MIRR`, `XNPV`, `XIRR`, `CONCAT` and `TEXTJOIN`, with their other spellings; `reader` in `error_item.rs` holds it. An argument beside the range such a function reads whole (a rate, a guess, `FORECAST`'s x, `TEXTJOIN`'s second; `beside_the_range`) is one that Excel works item by item and Forge does not, so an item's error there is refused as any other reader's is: `IFERROR(LARGE(1/{1,0}, 1), -999)` is -999, and `IFERROR(NPV(1/{1,0}, 5), -999)` is refused.

6. **One check, where every value passes.** Rather than give every `match` on `Value` an arm for the error, the check is in `evaluate` (and `evaluate_cell` and `evaluate_without_row`, which bypass it), and the readers of decision 3 set a flag that the next evaluation takes. The arms that must name the new variant say what an item's error is there (no number, no text, TYPE 16): three in all.

## Consequences

- The tag of 2026-12-12 and `each_item::refused` are gone; `an_item_in_error_is_refused_where_an_error_would_be_an_answer` became `an_item_in_error_stays_in_its_item`, with Excel's figures.
- `ISERR` is a new function (207 in all).
- An error item reaches no value Forge stores or writes, so the model format, the export and the import are unchanged.
- Every array a formula's evaluation gives is scanned once for an error item where it is read: a cost in step with the array, met on the hot path of `forge simulate` (roadmap E-MONTE-CARLO-SPEED measures it).
- Not done here: `SORT`, `FILTER`, `UNIQUE`, the lookups' arrays and a value `LET` binds meet an item's error rather than hand it on, so `LET(x, SQRT({4;-1}), SUM(IFERROR(x, 0)))` is `#NUM!` and `SUM(IFERROR(SORT(SQRT({4;-1})), 0))` is refused, where Excel gives 2: an error where Excel answers, never a wrong figure (decision 5).

## Evidence

On main 13d1f638 the roadmap item's cases were refused, as `an_item_in_error_is_refused_where_an_error_would_be_an_answer` held, and `IFERROR(1/{1;0}, 0)` was 0; `an_item_in_error_stays_in_its_item` holds Excel's figures, each by hand from Excel's pages. Blind cases (ADR-090): 65 by a fresh agent on Sonnet 5.5 from the roadmap item and Excel's rules alone (`error_item.rs`, `blind_cases_of_an_error_in_an_item`), all passing. A fresh agent's review of the diff found that a function handing a value on (`CHOOSE`, `LET`, a `LAMBDA`'s call) let IFERROR read the whole array as one error (`SUM(IFERROR(CHOOSE(1, SQRT({4;-1})), 0))` was 0, Excel 2) and that two arrays were paired by their places rather than by row and column; decisions 2, 3 and 5 are the fix, held by `arrays_pair_by_row_and_column_and_errors_are_handed_on`.
