### Fixed

- **A `LET` or `LAMBDA` name bound to a typed value counts in `SUM`,
  `COUNT`, `NPV` and the other value lists, as the value would typed in
  its place: `LET(x, TRUE, SUM(x, 1))` is 2 and
  `LAMBDA(x, SUM(x, 1))(TRUE)` is 2.** Both were 1, and
  `LET(n, "700", NPV(0.1, -1000, n))` dropped the flow of 700: every name
  was read as a reference to a cell, whose logical values and text are left
  out. A name bound to a reference (`LET(x, INDEX(t.b, 1), SUM(x, 1))`),
  or to an array, is still a reference, and leaves its TRUE out.
  <!-- test: a_let_or_lambda_name_bound_to_a_typed_value_is_typed -->
- **A `LAMBDA` called where it is written hands on what it is given, and
  `IFS` and `SWITCH` are read by the values they can give:
  `SUM(IFS(FALSE, 0, c, TRUE), 1)` is 2 when `c` is a cell.** It was 1: a
  condition, or a value `SWITCH` matches, that was a reference made the
  call's typed result a reference too.
  <!-- test: what_a_name_holds_is_typed_only_where_it_was_typed -->
