### Fixed

- **A LAMBDA that hands on date-shaped text reads as text to N, ISNUMBER,
  ISTEXT, ISNONTEXT and TYPE, as in Excel:
  `=N(LAMBDA(x, IF(TRUE, x, 0))("2024-01-15"))` is 0.** Forge read the text as
  the date, 45306.
  <!-- test: a_lambda_body_hands_on_typed_text -->
- **N and the IS functions read what XLOOKUP gave, a match or `if_not_found`,
  by itself: `=N(XLOOKUP(1, {1,2}, {"2024-01-15","x"}, DATE(2024,1,15)))` is
  0.** Forge took a text match for a fallback of the same day, 45306.
  <!-- test: xlookup_hands_on_what_it_gave -->
- **A LAMBDA reads the names of the place it is written in, as in Excel:
  `=LET(a, 1, f, LAMBDA(x, x + a), LAMBDA(a, CHOOSE(1, f)(0))(2))` is 1, and
  `=LAMBDA(x, LAMBDA(y, x + y))(1)(2)` is 3.** Forge read the caller's names:
  it gave 2 for the first and refused the second. A LAMBDA that reads its own
  LET name is now refused, as in Excel; pass it to itself.
  <!-- test: a_lambda_reads_the_names_of_where_it_is_written -->
- **A LAMBDA's parameter bound to an error holds the error:
  `=LAMBDA(x, IFERROR(x, 7))(1/0)` is 7, and a body that never reads the
  parameter is not in error.** Forge refused the call.
  <!-- test: a_lambda_parameter_holds_an_error -->
