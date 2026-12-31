### Fixed

- **A date that a `LET` names and its calculation chooses is a date in the
  workbook too.** `=N(LET(x, DATE(2024,1,15), IF(TRUE, x, 0)))` is 45306 in
  Forge, and `forge export` wrote the date's text in its place, whose `N` is 0
  and whose `TYPE` is 2. The same went for `IFERROR`, `CHOOSE` and `SWITCH`
  in the calculation, and for a date of the model.
  <!-- test: a_date_named_then_chosen_is_a_number_to_n -->
