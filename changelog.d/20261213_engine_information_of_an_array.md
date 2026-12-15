### Fixed

- **ISNUMBER, ISTEXT, ISLOGICAL, ISBLANK and N read each value of an
  array, as Excel does.** `SUMPRODUCT(--ISNUMBER({1,"a",3}))` is 2 and
  `SUM(N({1,2}))` 3; each read the array as one value and gave 0 and 1.
  `INDEX(ISNUMBER({1,2}), 1)` is TRUE and `INDEX(N({1,2}), 1)` 1, as a cell
  of the maintainer's Excel shows. TYPE still reads an array whole (64).
  <!-- test: validation/gnumeric/tests/functions/information_of_an_array.yaml -->
- **N of a date is its day number.** `N(DATE(2024,1,15))` is 45306, and so
  is N of a date input or of a date column's cell; it was 0. `forge export`
  writes it over the date cell, so the workbook gives 45306 too. Text
  typed in the formula is still text: `N("2024-01-15")` is 0, as in Excel.
  <!-- test: n_of_a_date_scalar_and_a_date_column_in_a_model -->
- **ISFORMULA of a LET or LAMBDA name bound to an IF or CHOOSE reads the
  choice once.** With a volatile condition,
  `LET(a, IF(RAND() < 0.5, inputs.calc, inputs.price), ISFORMULA(a))` drew
  the condition a second time, so half the time it answered for the
  other cell.
  <!-- test: a_let_name_bound_to_a_volatile_choice_is_the_reference_it_holds -->
- **A date is a number to ISNUMBER, ISTEXT and TYPE, as in Excel.**
  `ISNUMBER(DATE(2024,1,15))` is TRUE, `ISTEXT` FALSE and `TYPE` 1, as the
  maintainer's Excel gives them, and the same for a date input and a date
  column's cell; they were FALSE, TRUE and 2. `forge export` writes each
  over the date cell. Text typed in the formula, or made by `&` or a text
  function, is still text (`ISTEXT(DATE(2024,1,15) & "")` is TRUE).
  <!-- test: isnumber_istext_and_type_of_a_date_are_the_maintainers_excel -->
- **ISFORMULA of a value written in the formula is refused.** Excel refuses
  `=ISFORMULA(5)` as a formula (the maintainer's Excel for iPhone): it needs
  a reference. Forge gave FALSE; it now stops with `#VALUE!: ISFORMULA
  needs a reference`. A name, a cell or a LET name bound to one work as
  before.
  <!-- test: test_isformula -->

### Added

- **A name that names nothing under IFERROR, IFNA, TYPE or an IS function
  is named.** `=IFERROR(nothing_here, 7)` is still 7, as in Excel (the
  name is the error `#NAME?`, which IFERROR replaces), but `forge
  calculate` and `forge validate` now warn that `nothing_here` names
  nothing, so a misspelt name under `IFERROR(..., 0)` is no longer a silent
  0. calculate's JSON gives the warnings in `warnings`.
- **ISNONTEXT**, TRUE for anything that is not text: a number, a date, a
  logical value, an empty cell or an error, as Excel's ISNONTEXT page says.
  It reads each value of an array, as ISTEXT does. Forge has 206 functions.
