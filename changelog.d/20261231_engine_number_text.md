### Fixed

- **Text that `VALUE` reads is that number in every argument, and after a
  minus or before a percent sign**, as it was already in `"50%" + 1`:
  `=ROUND("1,000.4", 0)` is 1000, `=SQRT("$16")` 4 and `=-"50%"` -0.5, where
  most functions refused the text. `NORM.DIST` and `NORM.S.DIST` take `"TRUE"`
  for their flag. <!-- test: text_as_value_reads_it_is_a_number_in_every_argument -->
- **An empty cell given as a criterion is 0, as Excel's `COUNTIFS` page says**,
  where it met the empty cells, and `YEAR`, `MONTH`, `DAY` and the other date
  functions read an empty cell as day 0, where they refused it.
  <!-- test: each_scalar_gives_its_figure -->
