### Fixed

- **A list of criteria is met one by one, as in Excel.**
  `=SUM(COUNTIF(n, {1,2}))` was 0, with nothing said, and is how many are 1 or
  2; so in `COUNTIFS`, `SUMIF`, `SUMIFS`, `AVERAGEIF`, `AVERAGEIFS`, `MAXIFS`
  and `MINIFS`, and `=SUMPRODUCT(1/COUNTIF(k, k))` counts the different values
  of a column. <!-- test: each_of_several_criteria_is_met_on_its_own -->
- **A date function of a whole column answers for each row**, so
  `=SUMPRODUCT((YEAR(dates)=2024)*amounts)` adds up a year, where it was
  refused; so do the loan functions, straight-line and declining depreciation,
  the normal distribution and `NOT`.
  <!-- test: dates_and_payments_of_a_whole_column -->
- **`LARGE`, `SMALL`, `PERCENTILE`, `QUARTILE`, `RANK` and the index of
  `VLOOKUP` and `HLOOKUP` take a list of places**: `=SUM(LARGE(n, {1,2,3}))` is
  the sum of the three largest, where it was refused.
  <!-- test: each_of_several_places_beside_a_range -->
- **A formula with an array constant is exported as an array formula**, so a
  spreadsheet reads each item: `=SUM(DAYS360(DATE(2024, {1,2}, 1), ...))` read
  the first alone in LibreOffice.
  <!-- test: an_array_constant_is_written_in_an_array_formula -->
