### Fixed

- **`IRR` of a column of one flow with a guess is #NUM!, as in Excel**, where
  the guess was read as a second flow: `=IRR(t.v, 0.1)` of a column that holds
  -100 alone was -0.999.
  <!-- test: a_guess_after_a_column_of_one_flow_is_no_flow -->
