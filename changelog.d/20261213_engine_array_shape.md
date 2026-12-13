### Fixed

- **An array keeps its rows and columns.** A row constant `{1,2,3}` is one
  row of three, `SEQUENCE(2, 3)` and `RANDARRAY(3, 2)` are tables of rows
  and columns, and a row stays a row after an operator or a `LET` name:
  `ROWS({1,2,3})` is 1 (it was 3), `COLUMNS({1,2,3})` 3 (it was 1),
  `ROWS(SEQUENCE(2, 3))` 2 (it was 6), `COLUMNS(SEQUENCE(1, 4))` 4 (it was 1)
  and `ROWS(RANDARRAY(3, 2))` 3 (it was 6), as in Excel.
  <!-- test: rows_and_columns_tell_a_row_from_a_column -->
- **`SEQUENCE` fills its first row first: `INDEX(SEQUENCE(2, 3), 2, 1)` is 4
  and `INDEX(SEQUENCE(2, 3), 1, 3)` 3, as in Excel.** They were 2 and 1.
  <!-- test: sequence_fills_its_first_row_first -->
- **`INDEX(array, row, column)` reads the column of a row however it arrives:
  `INDEX({1,2,3} * 2, 1, 3)` is 6, `INDEX(-{1,2,3}, 1, 2)` -2 and
  `LET(x, {1,2,3}, INDEX(x, 1, 3))` 3, as in Excel.** They were #REF!.
  Given one number, `INDEX` of a table of more rows and columns gives its
  whole row, as Excel's INDEX page says.
  <!-- test: index_reads_the_column_of_a_row_however_it_arrives -->
- **`UNIQUE` and `SORT` work by rows, as in Excel: `SUM(UNIQUE({1,2,1}))` is
  4 and `INDEX(SORT({3,1,2}), 1)` 3, since a row constant is one row.** They
  were 3 and 1. `SORT`'s `sort_index` picks the column the rows are sorted
  by, and one past the array's columns is #VALUE!.
  <!-- test: unique_of_a_row_is_the_row_whole -->
- **`FILTER` with an include as wide as the array keeps its columns:
  `COLUMNS(FILTER({1,2,3,4}, {1,0,1,0}))` is 2, as in Excel.** It was 1. An
  include that is neither a column of the array's rows nor a row of its
  columns is #VALUE!, as in Excel, where Forge paired the items it could.
  <!-- test: filter_of_a_row_by_a_row_keeps_columns -->
- **`SUMPRODUCT({1,2,3}, {1;2;3})` is #VALUE!, as in Excel: its arrays must
  have the same rows and columns.** It was 14.
  <!-- test: sumproduct_refuses_a_row_by_a_column -->
- **`SORT` sorts text, logical values and empty cells, and keeps every
  row: numbers first, then text without regard to case, then FALSE and
  TRUE, then empty cells, as measured in Excel.**
  `SORT({"b";2;TRUE;1;"a";FALSE})` is 1, 2, a, b, FALSE, TRUE (it was 0, 1,
  1, 2), `ROWS(SORT(t))` of the text b, a, B, c is 4 (it was 0) and of 1,
  empty, 3, empty 4 (it was 2).
  <!-- test: sort_orders_numbers_then_text_then_logical_values -->
- **`UNIQUE` gives an empty cell back as 0: `COUNTA(UNIQUE(t.v))` of 1,
  empty, 1, 2 is 3, as in Excel, where a formula never gives an empty
  cell.** It was 2.
  <!-- test: unique_gives_an_empty_cell_back_as_zero -->
- **Two arrays of as many items in other shapes do not pair up:
  `SUM(SEQUENCE(2, 3) * SEQUENCE(3, 2))` is #N/A, as in Excel.** It was 91.
  An array of one row (or column) is repeated along a table of as many
  columns (or rows), as in Excel: `SUM(SEQUENCE(2, 3) * {1,0,1})` is 14.
  <!-- test: a_table_against_another_of_other_rows_is_an_error -->
- **A row and a column make a table under an operator, as in Excel:
  `SUM({1,2,3} + {10;20;30})` is 198 (11 12 13 / 21 22 23 / 31 32 33).** It
  was 66: Forge paired them item by item.
  <!-- test: a_row_and_a_column_make_a_table -->
