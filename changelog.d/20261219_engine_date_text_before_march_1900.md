### Fixed

- **Date text before 1900-03-01 is the day `DATE` gives it.** A date
  written as text before 1900-03-01 was read a day late:
  `="1900-01-01" + 0` and `=VALUE("1900-01-01")` gave 2, and
  `="1900-02-28" + 0` gave 60, where `DATE(1900, 1, 1)` is 1 and
  `DATE(1900, 2, 28)` is 59, as Excel's `DATE` page counts. Text now
  reads through the same rule as `DATE`; from 1900-03-01 on nothing
  changes.
  <!-- test: date_text_before_march_1900_is_the_day_date_gives -->
  <!-- test: validation/gnumeric/tests/functions/dates_before_march_1900.yaml -->
