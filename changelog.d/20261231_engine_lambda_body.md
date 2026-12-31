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
- **N, ISNUMBER, ISTEXT and ISNONTEXT read date-shaped text item by item
  through a LET name and a LAMBDA too:
  `=SUM(N(LET(x, IF({TRUE,FALSE}, "2024-01-15", DATE(2024,1,1)), x)))` is
  45292.** Forge read the name as text or not as a whole, and gave 90598.
  <!-- test: typed_text_is_read_item_by_item_through_a_name -->
- **`forge calculate` and `forge validate` warn of a name that names nothing
  in a LET value or a LAMBDA's argument, which may be hidden in the answer.**
  <!-- test: a_name_bound_to_a_name_that_names_nothing_is_found -->
