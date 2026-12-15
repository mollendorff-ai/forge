### Fixed

- **`N(DATE(2023, 12, 31))` is 45291 after `forge export` and `forge import`,
  as before them and in Excel, and `ISNUMBER` and `TYPE` of a `DATE` stay
  TRUE and 1.** `forge import` writes the `DATE(...)` call back, not its text
  `"2023-12-31"`, which these functions read as text (N gave 0).
  <!-- test: a_date_read_as_a_number_stays_one_after_export_and_import -->
