### Fixed

- **A serial below 0 is no date, a fraction of a day included: `YEAR(-0.5)`,
  `MONTH(-0.5)`, `DAY(-0.5)` and `EDATE(-0.5, 0)` are `#NUM!`, as `YEAR(-1)`
  is.** The fraction was cut before the sign was read, so -0.5 was taken for
  day 0 and gave 1899, 12, 31 and 0. Excel has no day before day 0,
  1900-01-00 (its DATE page), and a date shown from a negative serial is now
  its number. The refusal now names Excel's code, `#NUM!`.
  <!-- test: a_serial_below_zero_is_no_date -->
- **Nothing is after 9999-12-31: `YEAR(2958466)` and `EDATE(2958465, 1)` are
  `#NUM!`.** They gave 10000 and the text +10000-01-31; Excel's last date is
  9999-12-31, serial 2,958,465.
  <!-- test: nothing_is_after_9999_12_31 -->
