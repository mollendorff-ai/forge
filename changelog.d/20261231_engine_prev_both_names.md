### Fixed

- **A column read as `m.sales` in its row and as `sales` in `PREV` is one
  column.** `stock: "=m.sales * 2 - PREV(sales, 0)"`, with `sales` reading
  `PREV(stock, 10)`, stopped with `Row 0 out of bounds`, and with
  `IFERROR(m.sales, 0)` gave 0, -11, -2, 8 for 11, 2, -8, -9: the column was
  calculated before the one it reads. Written with either name in both
  places, it was right.
  <!-- test: a_column_read_by_both_its_names_is_one_column -->
