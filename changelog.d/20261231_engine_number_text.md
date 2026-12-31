### Fixed

- **Text that `VALUE` reads is that number in every argument, and after a
  minus or before a percent sign**, as it was already in `"50%" + 1`:
  `=ROUND("1,000.4", 0)` is 1000, `=SQRT("$16")` 4 and `=-"50%"` -0.5, where
  most functions refused the text. `NORM.DIST` and `NORM.S.DIST` take `"TRUE"`
  for their flag. <!-- test: text_as_value_reads_it_is_a_number_in_every_argument -->
- **An empty cell given as a criterion is 0, as Excel's `COUNTIFS` page says**,
  where it met the empty cells, and `YEAR`, `MONTH` and `DAY` read an empty cell
  as day 0, where they refused it.
  <!-- test: each_scalar_gives_its_figure -->
- **`VALUE`, and every argument that takes a number, reads a time of the
  12-hour clock and a mixed fraction**: `="1:00 PM"+0` is 0.541666666666667
  and `="1 1/2"*2` is 3, where both were #VALUE!, and `IFERROR` answered for it.
  Text Excel may read a date in and Forge does not (`"1/15/2024"`) is refused,
  under `IFERROR` too. <!-- test: value_reads_a_twelve_hour_time_and_a_mixed_fraction -->
