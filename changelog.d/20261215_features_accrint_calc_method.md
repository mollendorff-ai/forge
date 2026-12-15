### Fixed

- **`ACCRINT` takes its eighth argument, `calc_method`, as Excel does.** `ACCRINT(DATE(2008,4,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, TRUE)` is 7.222222222 and was the error "requires 6-7 arguments"; FALSE accrues from the first interest date once settlement is past it.
  <!-- test: test_accrint_calc_method -->
