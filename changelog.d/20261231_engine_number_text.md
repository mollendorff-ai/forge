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
  <!-- test: value_reads_a_twelve_hour_time_and_a_mixed_fraction -->
- **Text Excel may read a date in and Forge does not (`"1/15/2024"`,
  `"Jan-99"`) is refused, under `IFERROR` too, and `"10-11-12"` is no longer a
  day of the year 10**, whose serial was -689,992. A label with a digit in it
  (`"Total: 5"`, `"Q3"`) is an error `IFERROR` answers for.
  <!-- test: what_may_be_a_date_is_refused -->
- **A date with a time is the number it is, `="2024-01-15 10:30"+0` 45306.4375**,
  where it was #VALUE!, and `HOUR`, `MINUTE` and `SECOND` read it as `VALUE`
  does: `=HOUR("2024-01-15 1:00:30 PM")` was 1 and is 13. `EDATE` and the other
  date functions take a serial written as text (`"45306"`).
  <!-- test: a_date_with_a_time_is_a_number -->
- **`WORKDAY` and `NETWORKDAYS` read an empty cell as day 0**, as a date
  function reads one in LibreOffice, where they refused it.
  <!-- test: an_empty_cell_is_day_0_and_true_is_no_date -->
