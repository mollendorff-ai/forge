### Fixed

- **`INDEX(range, 0)` is the whole column, and `INDEX(range, row, 0)` is the row's value, as in Excel.** `=SUM(INDEX(d.v, 0))` over 1 to 5 was refused with "row_num 0 must be >= 1"; it is 15.
  <!-- test: column_one_and_a_row_without_a_column -->
