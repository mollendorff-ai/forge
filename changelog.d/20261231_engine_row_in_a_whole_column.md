### Fixed

- **`ROW()` is the formula's row inside an argument read as a whole column.**
  In a row formula it was 1 in every row there: a running total written
  `=SUM(OFFSET(n, 0, 0, ROW()))` over 3, 1 and 2 gave 3, 3, 3 and now gives 3,
  4, 6, and `=SUM(n * ROW())` gave 6 in every row and now gives 6, 12, 18, as
  LibreOffice calculates the exported workbook.
  <!-- test: row_is_the_formulas_row_inside_a_whole_column -->
