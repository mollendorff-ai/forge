### Fixed

- **`forge export` writes a table's `=SUM(n * 2)` so that a spreadsheet gives
  Forge's figure.** A row formula that works on a column inside a function
  that reads it whole was written as a plain formula, and a spreadsheet reads
  the range in it as the row's own cell: for 3, 1 and 2 the workbook held 12 in
  each row and recalculated to 6, 2 and 4. So did `=SUM(IF(n > 1, n, 0))`,
  `=MAX(LEN(t))`, `=n / SUM(n * 1)` and another table's columns. Each is now an
  array formula of its one cell, as a scalar's formula already was, and
  `forge import` reads the column back as the one formula it was. Export such a
  model again.
  <!-- test: a_row_formula_over_a_range_is_an_array_formula -->
