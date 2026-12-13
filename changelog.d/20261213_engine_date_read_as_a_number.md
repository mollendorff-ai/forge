### Fixed

- **AND, OR and XOR read a date in a range as its day number, which is
  TRUE, as Excel reads a date cell.** `AND(g.d)` over a column of dates
  was `#VALUE!` (the dates were read as text and left out); it is TRUE, and
  `XOR(g.d)` over two dates FALSE.
  <!-- test: a_date_in_a_range_is_its_day_number -->
- **`forge export` writes a date read as a condition as the date cell.**
  `IF(d, 1, 2)`, `IFS`, `AND`, `OR`, `XOR` and `NOT` of a date were written
  over the date's text, `IF(TEXT(YEAR(A2)*10000+..., "0000-00-00"), 1, 2)`,
  which is `#VALUE!` in Excel where Forge gives 1; they are `IF(A2, 1, 2)`,
  and a whole date column given to `AND` is its range.
  <!-- test: a_condition_reads_a_date_as_its_day_number -->
- **`forge export` writes a `DATE` before 1900-03-01 as the number it is
  in Forge.** `ISNUMBER(DATE(1900, 1, 1))` is TRUE in Forge and was FALSE
  in the workbook, which read the date's text.
  <!-- test: a_date_before_march_1900_is_the_number_it_is -->
- **`forge export` writes `SWITCH` of a date against plain text live.**
  `SWITCH(d, "x", 1, 2)` was written as its values; it is 2 in Forge and
  in the workbook.
  <!-- test: switch_compares_a_date_with_plain_text -->
- **`DATE` before 1900-03-01 gives Excel's serial, and YEAR, MONTH and DAY
  read a serial below 61 as Excel does.** `DATE(1900, 1, 1)` was 2 and is
  1 (Excel's day 1 is 1900-01-01), `DATE(1900, 2, 28)` 59, `DATE(1900, 2,
  29)` 60 (the 29 February 1900 Excel counts) and `DATE(1900, 1, -1)`
  `#NUM!`; `DAY(1)` was 31 and is 1, `DAY(60)` 29, `YEAR(0)` 1900.
  <!-- test: dates_before_march_1900_are_excels_serials -->
