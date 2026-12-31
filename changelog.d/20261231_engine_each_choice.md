### Fixed

- **CHOOSE, IFS and SWITCH work item by item over an array, as in Excel:
  `=SUM(CHOOSE({1,2}, 5, 6))`, `=SUM(IFS({TRUE,FALSE}, 5, TRUE, 6))` and
  `=SUM(SWITCH({1,2}, 1, 5, 2, 6))` are 11.** Forge refused each.
  <!-- test: choose_ifs_and_switch_work_item_by_item -->
- **IF pairs a row with a column as a grid, as in Excel:
  `=SUM(IF({TRUE,FALSE}, 1, {10;11}))` is 23.** Forge gave one row, 12. An
  item past a shorter array is `#N/A`, which IFERROR can answer for alone;
  Forge refused the formula.
  <!-- test: if_pairs_a_row_with_a_column -->
