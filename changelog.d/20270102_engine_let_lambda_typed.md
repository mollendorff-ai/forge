### Fixed

- **`SUM` counts a `TRUE` typed in the formula that a `LET` or a `LAMBDA` hands
  on through a choice.** `=SUM(LET(x, TRUE, IF(TRUE, x, s.flag)))` was 0 and is 1,
  as in Excel, and a reference to a cell that holds `TRUE`, handed on by a
  `LAMBDA` that a `LAMBDA` gave, is left out, where it was counted. The same holds
  for `COUNT`, `AVERAGE`, `AND` and the other functions that take a list.
  <!-- test: a_let_or_a_lambda_hands_on_what_its_choice_gave -->
