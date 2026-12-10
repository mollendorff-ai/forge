### Fixed

- **`FILTER` and `SORT` give `#VALUE!` for the arguments Excel refuses.**
  `SUM(FILTER({1;2}, {"a";1}))` gave 2 and `SUM(FILTER({1;2}, {"a";"b"}))`
  gave 0, dropping the rows whose include was text; and `SORT` with a
  `sort_index` of 0 or below sorted by the first column. Text in `include` and
  a `sort_index` below 1 are now `#VALUE!`, as in Excel and LibreOffice. A
  negative second argument no longer sorts descending: it is Excel's
  `sort_index`, which is never negative.
  <!-- test: filter_refuses_text_in_include -->
  <!-- test: sort_refuses_an_index_below_one -->
  <!-- test: validation/gnumeric/tests/functions/array.yaml -->
