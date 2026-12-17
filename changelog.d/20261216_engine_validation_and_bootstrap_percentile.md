### Fixed

- **`forge bootstrap` takes `percentile_value: 0` and `100`, and says when it is missing or not used.** `statistic: percentile` with `percentile_value: 0` or `100` was refused as outside 0 to 100, though they are the minimum and the maximum (1 and 9 on 1, 2, 4, 9, as `PERCENTILE.INC` and R's `quantile(type = 7)`); `statistic: percentile` with no `percentile_value` gave the median in silence, and `percentile_value` with another statistic did nothing. Both are now refused with a message.
  <!-- test: percentile_value_0_and_100_are_the_minimum_and_the_maximum -->
  <!-- test: a_percentile_value_that_is_missing_out_of_range_or_unused_is_refused -->

### Changed

- **The R comparison runs the specs of `forge scenarios`, `forge variance` and `forge break-even`, and fails a spec file that loads no test.** Three files held no `tests:` and ran nothing, in silence. The games comparison draws games of 7 to 10 strategies a side against Gambit in the Monday run.
