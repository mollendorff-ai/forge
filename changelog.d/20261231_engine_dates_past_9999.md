### Fixed

- **Every date function gives `#NUM!` for a day after 9999-12-31, as `YEAR`
  does.** `WEEKDAY(2958466)` was 7, `WEEKNUM` 1, `ISOWEEKNUM` 52, and `DAYS`,
  `DAYS360`, `YEARFRAC`, `DATEDIF`, `NETWORKDAYS` and `WORKDAY` counted on
  days that Excel's calendar does not have.
  <!-- test: no_date_function_reads_a_day_after_9999 -->
