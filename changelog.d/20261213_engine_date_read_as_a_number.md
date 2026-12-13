### Fixed

- **AND, OR and XOR read a date in a range as its day number, which is
  TRUE, as Excel reads a date cell.** `AND(g.d)` over a column of dates
  was `#VALUE!` (the dates were read as text and left out); it is TRUE, and
  `XOR(g.d)` over two dates FALSE.
  <!-- test: a_date_in_a_range_is_its_day_number -->
