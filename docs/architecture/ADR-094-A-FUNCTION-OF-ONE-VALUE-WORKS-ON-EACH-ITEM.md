# ADR-094: A Function of One Value Given an Array Works on Each Item

**Status:** Accepted (2026-12-12) by the engine lane; the maintainer may revise it. Built: roadmap E-TEXT-FUNCTIONS-OF-AN-ARRAY and E-NUMBER-FUNCTIONS-OF-AN-ARRAY (`src/core/array_calculator/evaluator/each_item.rs`). The limit of decision 5 is ADR-093's.
**Date:** 2026-12-15 (the rule is of 2026-12-12)
**For:** roadmap A-ADR-FUNCTIONS-OF-ONE-VALUE; the engine items above and `validation/gnumeric/tests/functions/functions_of_an_array.yaml`
**Written by:** Claude Sonnet 5.5, from the module's own documentation and the two items' `built:` lines

---

## Context

In Excel a function whose arguments are each one value (`LEN`, `UPPER`, `MOD`, `ROUND`, `SIN`) works on each item of an array it is given: `LEN({"ab";"c"})` is `{2;1}` and `MOD({1;2;3}, 2)` is `{1;0;1}`. Forge read such an array as one text, its printed form (`LEN` of eight letters was 24), or refused it (`MOD requires numbers`). `LEN({"hello"})` was 7, the length of `[hello]`.

The wrong answers came silently, from the first step of a formula that builds an array (`SUM(LEN(d.t))`, `SUMPRODUCT(--(UPPER(d.t) = "B"))`). One rule had to cover every function of one value, or each family would choose its own.

## Decision

1. **One rule, in one file.** A function in the list of `of_one_value` (`each_item.rs`) is given an array and answers the array of its results, each item worked alone. The list is the text functions (`LEN`, `LEFT`, `RIGHT`, `MID`, `UPPER`, `LOWER`, `TRIM`, `REPT`, `CONCATENATE`, `TEXT`, `VALUE`, `FIND`, `SEARCH`, `REPLACE`, `SUBSTITUTE`), the functions of one number (`ABS`, `SQRT`, `POWER`, `MOD`, `ROUND`, `INT`, `LN`, `LOG` and the others of `math/`), the angles of `trig.rs`, and what each value is (`ISNUMBER`, `ISTEXT`, `ISBLANK`, `N` and the others of `info.rs`). A function that reads a range whole (`SUM`, `COUNTIF`, `SUMIFS`) is not on it: ADR-058 decides which of its arguments is a column.
2. **Arrays pair up item by item.** Two arrays of more than one item must be of one length, and are paired as `+` pairs them; two lengths are `#VALUE!`, where Excel gives `#N/A` past the shorter (an error item, which decision 5 explains). An array of one item is that item. One value goes with each item.
3. **Each argument is evaluated once.** The dispatch evaluates the arguments, then calls the function on each item with the values already found, given by the address of the argument's node (`EvalContext::given`). A `ROUND` of a `ROUND` does not double its work at each level, and an empty cell stays an empty cell.
4. **An array of no items is `#CALC!`**, and a `FILTER` that keeps nothing says so; the `IS` functions answer FALSE to it. `CONCATENATE` gives one text per item, as Excel's does, where Forge's `CONCAT` joins them.
5. **The limit: an item in error fails the whole formula, naming the item.** Forge had no error value inside an array, so `SQRT({4;-1})` is `SQRT of negative number (item 2 of 2)`, as `1/{1;0}` already was. What reads an error as an answer (`ISNUMBER`, `ISTEXT`, `ISBLANK`, `ISLOGICAL`, `TYPE`, `IFERROR`, `IFNA`) would read the whole array as one error and answer wrongly in silence (`SUM(IFERROR(SQRT({4;-1}), 0))` gave 0 for the whole array), so they refuse an item's error (`each_item::refused`) until an item can hold one. That is roadmap E-ERROR-IN-AN-ITEM, and ADR-093.
6. **A row and a column** are paired item by item, as `+` pairs them, where Excel makes a grid (`SUM({7,8,9}+{2;3;4})` is 33, Excel's 99). The shape of an array is E-ROW-AND-COLUMN-SHAPE's, and ADR-064's addendum.

## Alternatives

- **Each function handles an array itself.** Seventy functions and as many ways to pair two lengths or to treat an error. Rejected: the rule is the same for all.
- **Evaluate the whole call again for each item.** The simplest to write and the cost of a nested call doubles at each level; an empty cell would read as 0 or as an empty text after the second pass. Rejected for decision 3.
- **Refuse an array where the function takes one value.** It is what Forge did for `MOD`, and Excel does not.
- **Give `#N/A` past the shorter array.** Needs an error that an item can hold. Waits for ADR-093.

## Consequences

- `SUM(LEN(d.t))` and the others are right; each case's figure comes from Gnumeric 1.12, LibreOffice 26.2 (where Gnumeric gives an array constant's first item only) or a hand calculation, in `functions_of_an_array.yaml` and in `validation/sweep/arrayf.py` for the functions `forge export` writes as values.
- A new function of one value is added to `of_one_value`, and nowhere else.
- Until an item can hold an error, a formula that reads an error item as an answer is refused with a message, not answered.

---

## Addendum (2026-12-17): an item can hold an error

**Status:** Accepted with ADR-093 (2026-12-15); written for roadmap A-ERROR-IN-AN-ITEM-PAGES by Claude Sonnet 5.5.

ADR-093 removes the limit of decision 5. An item of an array holds its error (`Value::Error`), so `SQRT({4;-1})` is `{2;#NUM!}` and no longer fails the whole formula. The IS functions, `IFERROR`, `IFNA`, `TYPE`, `COUNT`, `COUNTA`, `IF`, `INDEX`, `ROWS` and `MATCH` read it there, and `evaluate` turns an array that holds one into the formula's error for every other reader. `each_item::refused` is gone.

Decisions 2 and 6 change with it: arrays given to a function of one value pair up by row and column, as the operators pair them, an array of one row or column is repeated along the other's, and past an array's rows or columns an item is `#N/A`, as in Excel. Two lengths are no longer refused, and a row and a column make a table (ADR-064's addendum). Decisions 1, 3 and 4 hold.

## Addendum (2026-12-31): IF, CHOOSE, IFS and SWITCH choose for each item

**Status:** Accepted with the engine lane's E-CHOOSE-SWITCH-IFS-OF-AN-ARRAY (#963); written for roadmap A-ADR-094-CHOICES by Claude Opus 5.6.

The four functions that choose are not in `of_one_value`: they read their arguments otherwise, and have a file of their own, `src/core/array_calculator/evaluator/each_choice.rs`. The rule is the same. Given an array to choose by, each item is given a result of its own: `SUM(CHOOSE({1,2}, 5, 6))` is 11.

1. **The arrays pair up by row and column**, as the addendum above says. `IF` paired a row with a column by their length, so `SUM(IF({TRUE,FALSE}, 1, {10;11}))` was 12 in silence; it is 23, Excel's. `CHOOSE({1,2}, t.a, t.b)` is a table of two columns.
2. **Every argument is evaluated once**, whichever items choose it. An error in a result that no item is given is no error, and one in a result that is given stays in its item (ADR-093): `SUM(IF(a > 0, 10 / a, 0))` over 0, 1 and 2 is 15.
3. **A result in error as a whole is read again at each row.** A function that refuses a column (`PMT(t.rate, 10, 1000)`) fails as one value, where Excel makes a column of it. Outside a row formula such a result is worked at each row of the columns it reads, and each item is given its own row's.

Held by `choose_ifs_and_switch_work_item_by_item`, `if_pairs_a_row_with_a_column` and `a_column_worked_row_by_row_pairs_as_a_column`.
