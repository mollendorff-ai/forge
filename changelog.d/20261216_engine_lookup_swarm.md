### Fixed

- **XMATCH and XLOOKUP's next smaller and next larger take every item in Excel's order of types.** `XMATCH(10, {1,"z",TRUE}, 1)` is 2 (the next larger is the text "z") and `XMATCH(FALSE, {1,"a",TRUE}, -1)` is 2; both were #N/A, as only items of the lookup value's kind were looked at.
  <!-- test: closest_match_takes_every_type_in_excels_order -->
- **XLOOKUP of a row against a column's values is #VALUE!, as in Excel.** `XLOOKUP(4, {1,2,4,7,9}, {4;1;9;2;7})` paired the third item of a row with the third of a column and gave 9.
  <!-- test: a_row_against_a_column_is_a_value_error -->
- **ROWS and COLUMNS of `OFFSET` of a LET name bound to a row give its shape.** `LET(x, {1,2,3}, ROWS(OFFSET(x, 0, 0)))` is 1 and its COLUMNS 3; they were 3 and 1.
  <!-- test: a_bound_row_keeps_its_columns -->
