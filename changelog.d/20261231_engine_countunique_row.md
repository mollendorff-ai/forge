### Fixed

- **`COUNTUNIQUE`, `VARP` and `STDEVP` read the whole column in a table's
  formula, as `COUNTA` and `VAR.P` do, and so do the holidays of `NETWORKDAYS`
  and `WORKDAY`.** Each read the row's one value: `=COUNTUNIQUE(k)` was 1 and
  `=VARP(k)` 0 in every row, and `=NETWORKDAYS(start, end, holidays)` took off
  one holiday where three fell between. A list of holidays in a table of
  another length was refused and is now read. `COUNTUNIQUE` in a table's
  formula is exported as a formula, `ROWS(UNIQUE(range))`.
  <!-- test: a_row_formula_counts_the_column_and_its_holidays -->
