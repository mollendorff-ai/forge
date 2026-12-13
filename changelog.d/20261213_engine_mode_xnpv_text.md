### Fixed

- **`MODE` and `MODE.SNGL` read a value typed into them as Excel does.** `=MODE("a", 1, 1)` is `#VALUE!` (it was 1), `=MODE("2", 1, 2)` is 2 and `=MODE(TRUE, 1, 2)` is 1 (both were `#N/A`). A reference's text and logical values stay left out.
  <!-- test: mode_reads_a_typed_value_as_the_other_aggregates_do -->
- **`XNPV` with text typed among its values or dates is `#NUM!`, as Excel gives.** `=XNPV(0.1,{-1000,"600"},{45000,45182})` was -427.85; a date column of a model is read as before.
  <!-- test: xnpv_with_text_among_its_values_or_dates_is_num_error -->
