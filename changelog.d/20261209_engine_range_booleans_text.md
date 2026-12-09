### Fixed

- **A column's or an array's `TRUE`, `FALSE` and text are left out of `SUM`,
  `COUNT`, `AVERAGE` and the other aggregates, as in Excel.** `SUM` of a
  column of `true, false, true` is 0 (it was 2), `COUNT` 0 (3), `AVERAGE` is
  `#DIV/0!` (0.667), `SUM({1,TRUE,2})` 3 (4), and `SUM` of a text column
  holding `"3"` is 0 (3). `SUM(n > 3)` is 0, as Excel's `SUM(A1:A3 > 3)`:
  write `SUM(--(n > 3))` to count. The same holds in `MAX`, `MEDIAN`,
  `STDEV`, `VAR`, `MODE`, `LARGE`, `SMALL`, `PERCENTILE`, `QUARTILE`, `RANK`,
  `GEOMEAN`, `IRR`, `CORREL`, `SLOPE`, and the ranges summed or averaged by
  `SUMIF`, `AVERAGEIF`, `MAXIFS` and the rest. `COUNTIF(col, 1)` no longer
  counts `TRUE`, nor `COUNTIF(col, ">2")` the text `"3"`. A date written as
  text is still its day number, and `TRUE` typed into the list
  (`SUM(1, TRUE)`) still counts.
  <!-- test: a_logical_column_has_no_numbers -->
