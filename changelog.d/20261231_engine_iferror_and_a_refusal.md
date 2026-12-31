### Fixed

- **`IFERROR`, `IFNA`, the `IS` functions and `TYPE` no longer answer for what
  only Forge refuses.** `=IFERROR(SUM(INDEX(n, {1,2})), 0)`, a list that `INDEX`
  does not take yet, was 0 with nothing said, where Excel gives the sum; so
  was a date written in a way Forge does not read, `=IFERROR(YEAR("1/15/2024"), 0)`,
  a function Forge does not have, and a call with too few or too many
  arguments. The formula is now refused with the reason. An error Excel gives
  is answered for as before, and a misspelt name keeps its warning.
  <!-- test: a_refusal_of_forges_own_is_no_error_to_answer_for -->
