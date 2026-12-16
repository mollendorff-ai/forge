### Fixed

- **A serial below 0 is no date, a fraction of a day included: `YEAR(-0.5)`,
  `MONTH(-0.5)`, `DAY(-0.5)` and `EDATE(-0.5, 0)` are refused as `YEAR(-1)`
  is.** The fraction was cut before the sign was read, so -0.5 was taken for
  day 0 and gave 1899, 12, 31 and 0. Excel has no day before day 0,
  1900-01-00 (its DATE page), and a date shown from a negative serial is now
  its number.
  <!-- test: a_serial_below_zero_is_no_date -->
