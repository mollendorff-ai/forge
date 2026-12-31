# ADR-095: A Data Column of More than One Kind

**Status:** Accepted (2026-12-16) by the features lane; the maintainer may revise it. Built: roadmap F-MIXED-DATA-COLUMN
**Date:** 2026-12-16
**For:** roadmap F-MIXED-DATA-COLUMN, which unblocks E-RANGE-NUMERIC-TEXT (engine). It extends ADR-054 (what a column holds) and ADR-059 with its two addenda (an empty cell; a formula column of more than one kind), and changes none of their decisions
**Written by:** Claude Opus 5.5 (features lane), from the roadmap item, the code and Excel's SUM, COUNT and COUNTA pages

---

## Context

A sheet column often holds a note among its numbers: `n/a`, 100, 200. Excel sums it to 300, counts 2 numbers (COUNT) and 3 values (COUNTA). A Forge model cannot hold that column:

```yaml
d:
  v: ['n/a', 100, 200]
```

```text
Column 'v' row 1: Expected Text, found Number
```

`forge import` therefore bends such a column to one kind, by its first cell: a column that starts with text makes its numbers the text `"100"` and `"200"`, a column that starts with a number makes its text 0 (with a warning), and a column that starts with a logical value makes its numbers FALSE. Today `SUM` reads numeric text as a number, so the first gives 300; but Excel's SUM, COUNT and AVERAGE pages say text in a range is left out, numeric text included, and E-RANGE-NUMERIC-TEXT (engine) cannot make Forge do so while the importer turns a sheet's numbers into text: the sum would fall from 300 to 0, a wrong answer in silence. The second already gives a wrong answer: COUNT 3 and AVERAGE 100 where Excel gives 2 and 150.

A formula column of more than one kind already exists: `ColumnValue::Mixed(Vec<CellValue>)` (ADR-059's addendum of 2026-12-10, E-MIXED-FORMULA-COLUMN), each row kept as its kind, read by the evaluator, written by `forge export` cell by cell. Only data cannot be mixed.

## Decision

1. **A data column whose values are of more than one kind is `ColumnValue::Mixed`, from model format 5.7.0.** The kinds are a number, a text and a logical value; each cell keeps its own. A text that starts with `=` is a text, as it is in a column of text; a list or a mapping is no cell, and the column is refused as before. `['n/a', 100, 200]` is read, and `SUM` of it is 300, `COUNT` 2 and `COUNTA` 3, as in Excel. A column whose values are of one kind is read as before, byte for byte (`Number`, `Text`, `Date`, `Boolean`, `Blanks`, `TextBlanks`).
2. **No new format number.** 5.7.0 is the newest format, and ADR-059's addendum of 2026-12-13 added the empty cell among text to it the same way: a file that a 5.7.0 reader refused before is now read, and no file that was read changes. A file of an earlier format with a mixed column is refused with a message that names 5.7.0 and the first row of another kind. The 5.7.0 schema gains `MixedArray` (numbers, strings, logical values and null), offered beside the four arrays of one kind.
3. **`null` in a mixed column is an empty cell**, `CellValue::Empty`, which the evaluator reads as an empty cell among numbers or text is read (ADR-059: ISBLANK TRUE, left out by COUNT and COUNTA, 0 in arithmetic). A formula never gives one, as ADR-059 decision 3 says. Which kinds a column holds is decided by its values that are not null, so `[1, null, 2]` stays `Blanks` and `[a, null]` `TextBlanks`; a column of dates or logical values with an empty cell is still refused, as before.
4. **A text that is a date, `2026-01-15`, written in a mixed column is a text cell that holds a date**, as Forge writes a date everywhere else, and the evaluator reads it as it reads a date's text in a formula column. `forge export` writes it as a date cell, as it does for a mixed formula column.
5. **`forge import` keeps each cell's kind.** A sheet column whose cells hold more than one kind (numbers, text, logical values) is imported as a mixed column, and the model is given 5.7.0. A date is a number here, as Excel holds it: a column of dates and numbers stays numbers, as before, and a date in a mixed column is its day number. Its text would not do: a column of dates and a note (2026-01-15, 2026-02-15, TBD) would be all text, which the parser reads as a column of dates and refuses (found by the review). So a date written in a mixed column comes back from export and import as its day number, and every other cell as it was. An empty cell in it is null. A cell that holds an error (`#N/A`) is its text, as it already is in a column of text, with a warning that names the cells, since a Forge cell holds no error yet (ADR-093). The three bends of the context are gone, and with them the warning "a column of numbers holds text ... imported as 0".
6. **Everything else reads a mixed data column as it reads a mixed formula column:** `forge calculate` and its JSON show each cell as its kind (null for an empty one), `forge export` writes each cell as its kind and leaves an empty one empty, and `forge edit` refuses the column ("values of more than one kind").

## Alternatives

- **A new format, 5.8.0.** A new schema file, a new entry in `FORMATS`, a target for `forge upgrade` and a line in every list of formats, for a change that refuses nothing that was read. Rejected for the precedent of decision 2.
- **Keep one kind per column, and import numbers among text as numbers in a column of numbers, the text as empty cells.** Loses the note, and COUNTA and the export disagree with the sheet.
- **A mixed column only for `forge import`, not written by hand.** The import writes YAML that a person reads and edits; a form that only the importer may write would be refused when edited.
- **`Mixed(Vec<Option<CellValue>>)` for the empty cell.** Every arm that reads a formula's mixed column would handle a `None` a formula never gives; one more `CellValue` is the smaller change, and the compiler stops at each `match`.

## Consequences

- E-RANGE-NUMERIC-TEXT can leave numeric text out of a range: an imported `n/a, 100, 200` keeps 100 and 200 as numbers, so its sum stays 300.
- `forge import` of a column with a note among numbers now gives COUNT and AVERAGE as Excel does, where it gave a 0 for the note.
- A model with a mixed column needs 5.7.0, which reads a top-level `decision:` as a choice (ADR-083): the importer warns of a sheet named Decision, as it does for an empty cell among text.
- What reads a column as numbers alone (the analytics commands, a Monte Carlo input) treats a mixed data column as it treats a mixed formula column.

## Addendum (2026-12-16): an empty cell among logical values

**For:** roadmap E-IMPORTED-BLANK-BOOLEAN-CELL (engine). Decision 3 left a column of logical values with an empty cell refused, so `forge import` made the empty cell of a sheet column TRUE, (empty), FALSE a FALSE: `ISBLANK` of it FALSE, `COUNTA` 3 and `COUNTIF(..., FALSE)` 2, where Excel gives TRUE, 2 and 1.

- **From model format 5.7.0, `[true, null, false]` is a mixed column**: `ColumnValue::Mixed` of `Boolean(true)`, `Empty`, `Boolean(false)`, read, exported and shown as decision 6 says (the empty cell left empty). A column of logical values has no empty cell of its own; a column of one kind with a nullable cell, as `TextBlanks` is for text, was not added, since every reader of a column would need its arm and `Mixed` already holds the empty cell (the alternative `Mixed(Vec<Option<CellValue>>)` was rejected for the same reason).
- **No new format number**, by decision 2's precedent: 5.7.0 now reads a file it refused, and no file it read changes. The schema's `MixedArray` already allows it. An earlier format is told that 5.7.0 has an empty cell among logical values, as it is told for text.
- **`forge import` makes a sheet column of logical values with an empty cell a mixed column**, its empty cell null, and the model 5.7.0. `forge edit` refuses the column, as it does any mixed column.
- A column of dates with an empty cell stays refused in YAML; `forge import` already makes such a sheet column a column of day numbers with an empty cell (ADR-059), whose `ISBLANK` and `COUNTA` are Excel's.
