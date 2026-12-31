### Fixed

- **The month of day 0 is January 1900 to `EOMONTH`.** `=EOMONTH(0, 0)` is 31
  and `=EOMONTH(0, 1)` 59; they were 0 and 31, though `YEAR(0)` and
  `MONTH(0)` already gave January 1900.
  <!-- test: the_month_of_day_0_is_january_1900 -->
- **An empty cell is day 0 to every date function, as in Excel.** `EOMONTH`,
  `EDATE`, `WEEKDAY`, `WEEKNUM`, `ISOWEEKNUM`, `DAYS`, `DAYS360`, `YEARFRAC`
  and `DATEDIF` refused one with `Expected date string or serial number`;
  `YEAR`, `WORKDAY` and `NETWORKDAYS` already read it so.
  <!-- test: an_empty_cell_is_day_0_to_each_date_function -->
