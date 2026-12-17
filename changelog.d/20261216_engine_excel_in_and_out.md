### Fixed

- **`forge import` keeps an empty cell among logical values empty.** A
  sheet column TRUE, (empty), FALSE was imported as TRUE, FALSE, FALSE, so
  `ISBLANK` of the empty cell was FALSE, `COUNTA` 3 and
  `COUNTIF(..., FALSE)` 2, where Excel gives TRUE, 2 and 1, and
  `forge export` wrote the cell back as FALSE. The column is now mixed, its
  empty cell null, in model format 5.7.0, which reads `[true, null, false]`
  (ADR-095's addendum); an earlier format is told so.
  <!-- test: an_empty_cell_among_logical_values_stays_empty -->
  <!-- test: validation/gnumeric/tests/functions/empty_logical_cell.yaml -->
- **`forge export` writes an uncertain column of an included table as its
  plan values with its formula in a note and a line in the export's list.**
  It was written as plain numbers with neither, so a reader took it for
  fixed inputs; and when the main model did not calculate, a formula that
  read the column was cached as 0. A column `s: '=MC.Normal(1, 0.1)'` in an
  included file is now 1, 1, and `m: '=s * n'` over n 1, 2 is 1, 2, at any
  depth of include.
  <!-- test: an_included_uncertain_column_is_written_at_plan_with_its_note -->
  <!-- test: a_nested_uncertain_column_is_at_plan_too -->
