### Fixed

- **`TRUE` and a number in quotes typed into a function's list of values
  count, as in Excel.** `SUM(1, TRUE, "5")` is 7 (it was 1), `SUM(1, TRUE)`
  2, `COUNT(1, TRUE, "5")` 3, and `NPV(0.1, -1000, TRUE, 500, "700")` is
  -54.50, where it was -495.87: the dropped flows moved every later one a
  period earlier. The same holds in `AVERAGE`, `MIN`, `MAX`, `PRODUCT`,
  `MEDIAN`, `STDEV`, `VAR` and the other functions that take a list of
  values. A name or a column is read as before: Excel leaves its logical
  values and text out, which Forge does not yet do for a column or an
  array (roadmap E-RANGE-BOOLEANS-AND-TEXT).
  <!-- test: the_four_cases_of_the_item_give_excels_figures -->
