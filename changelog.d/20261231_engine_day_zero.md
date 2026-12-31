### Fixed

- **The month of day 0 is January 1900 to `EOMONTH`.** `=EOMONTH(0, 0)` is 31
  and `=EOMONTH(0, 1)` 59; they were 0 and 31, though `YEAR(0)` and
  `MONTH(0)` already gave January 1900. `YEAR("0")` and `MONTH("0")`, the
  same day as text, gave December 1899.
  <!-- test: the_month_of_day_0_is_january_1900 -->
- **An empty cell is day 0 to every date function, as Excel reads it.** `EOMONTH`,
  `EDATE`, `WEEKDAY`, `WEEKNUM`, `ISOWEEKNUM`, `DAYS`, `DAYS360`, `YEARFRAC`
  and `DATEDIF` refused one with `Expected date string or serial number`;
  `YEAR`, `WORKDAY` and `NETWORKDAYS` already read it so. The weekday of day
  0 stays the calendar's, Sunday, where Excel says Saturday (ADR-054).
  <!-- test: an_empty_cell_is_day_0_to_each_date_function -->
