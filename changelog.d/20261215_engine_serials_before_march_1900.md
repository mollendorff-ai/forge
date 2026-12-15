### Fixed

- **Every function that reads a date reads a serial below 61 as the day
  `DATE` gives it.** `DATE(1900, 2, 27)` is Excel's serial 58, but DAYS360,
  DATEDIF, YEARFRAC, EDATE, EOMONTH, WEEKDAY, WEEKNUM, ISOWEEKNUM, WORKDAY,
  NETWORKDAYS, the securities functions and `TEXT` read it as the days since
  1899-12-30, a day early: `DAYS360(DATE(2028, 6, 3), DATE(1900, 2, 27),
  FALSE)` was -46177 and is -46176, as LibreOffice and Gnumeric give, and
  `TEXT(1, "yyyy-mm-dd")` was 1899-12-31 and is 1900-01-01. Serial 0 is
  1899-12-31, Excel's 1900-01-00; serial 60, the 29 February 1900 Excel
  counts, is no day of the calendar and `#NUM!` there but in YEAR, MONTH and
  DAY. Days between dates and weekdays are the calendar's, as both engines
  count them (1900-01-01 is a Monday, Excel's Sunday).
  <!-- test: days360_reads_a_date_before_march_1900_as_its_day -->
- **EDATE, EOMONTH and WORKDAY give a day before 1900-03-01 as Excel's
  serial, as `DATE` does.** `EDATE(DATE(1900, 1, 1), 1)` was the text
  1900-01-31 and is 32 (1900-02-01). A day before 1900-01-00, Excel's day
  0, is `#NUM!`, as Gnumeric gives: `EDATE(DATE(1900, 8, 27), -8)` is
  1899-12-27.
  <!-- test: edate_eomonth_and_days_read_serials_before_march_1900 -->
