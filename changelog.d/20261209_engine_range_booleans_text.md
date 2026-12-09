### Fixed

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
  <!-- test: a_logical_column_has_no_numbers -->
