### Fixed

- **A lookup takes one cell as its range.** `MATCH(7, y, 0)`, `XMATCH`,
  `VLOOKUP`, `HLOOKUP` and `XLOOKUP(7, y, z)` with a single cell `y` were
  refused; the cell is a range of one, as in LibreOffice. A number typed in
  its place, `MATCH(7, 7, 0)`, is still refused, as LibreOffice refuses it.
  <!-- test: a_cell_is_a_range_of_one -->
- **`XLOOKUP` returns the row, or the column, of a table.**
  `=SUM(XLOOKUP(2, t.a, CHOOSE({1,2}, t.a, t.b)))` sums the row found, where a
  return array of several columns was refused. Several values looked up at
  once in such a table are still refused.
  <!-- test: xlookup_gives_the_row_or_the_column_of_a_table -->
- **The value `XLOOKUP` gives when it finds nothing is read as it was typed.**
  `=SUM(XLOOKUP(99, t.a, t.b, TRUE))` was 0 and is 1, and `ISREF` of a typed
  `if_not_found` was TRUE and is FALSE, as in LibreOffice.
  <!-- test: a_fallback_given_is_as_it_was_typed -->
- **A `VLOOKUP` over a `LET` name is exported as its value.** Where the name was
  also a column's, the workbook held a live formula Excel works out
  differently: `=LET(revenue, {7,20,9}, VLOOKUP(20, revenue, 1, FALSE))` is #N/A there.
  <!-- test: lookups_on_one_column_or_row_are_written -->
