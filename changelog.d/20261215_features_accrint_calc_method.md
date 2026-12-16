### Fixed

- **`ACCRINT` takes its eighth argument, `calc_method`, as Excel does.** `ACCRINT(DATE(2008,4,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, TRUE)` is 7.222222222 and was the error "requires 6-7 arguments"; FALSE gives the figure of TRUE where Excel was measured (`ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2009,9,1), 0.1, 1000, 2, 0, FALSE)` is 150 in Excel for iOS, as TRUE is).
  <!-- test: test_accrint_calc_method -->
