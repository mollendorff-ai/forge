### Fixed

- **ISNUMBER, ISTEXT, ISLOGICAL, ISBLANK and N read each value of an
  array, as Excel does.** `SUMPRODUCT(--ISNUMBER({1,"a",3}))` is 2 and
  `SUM(N({1,2}))` 3; each read the array as one value and gave 0 and 1.
  `INDEX(ISNUMBER({1,2}), 1)` is TRUE and `INDEX(N({1,2}), 1)` 1, as a cell
  of the maintainer's Excel shows. TYPE still reads an array whole (64).
  <!-- test: each_value_is_read -->
- **N of a date is its day number.** `N(DATE(2024,1,15))` is 45306, and so
  is N of a date input or of a date column's cell; it was 0. Text typed in
  the formula is still text: `N("2024-01-15")` is 0, as in Excel.
  <!-- test: n_of_a_date_scalar_and_a_date_column_in_a_model -->
- **ISFORMULA of a LET or LAMBDA name bound to an IF or CHOOSE reads the
  choice once.** With a volatile condition,
  `LET(a, IF(RAND() < 0.5, inputs.calc, inputs.price), ISFORMULA(a))` drew
  the condition a second time, so half the time it answered for the
  other cell.
  <!-- test: a_let_name_bound_to_a_volatile_choice_is_the_reference_it_holds -->
