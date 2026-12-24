### Fixed

- **A LET that hands on date-shaped text reads as text to N, ISNUMBER,
  ISTEXT, ISNONTEXT and TYPE, as in Excel:
  `=N(LET(x, "2024-01-15", IF(TRUE, x, 0)))` is 0, and so it is with IFS,
  CHOOSE, SWITCH, IFERROR and IFNA.** Forge read the text as the date, 45306.
  <!-- test: a_let_calculation_hands_on_typed_text -->
- **A name LET binds to an error holds the error: `=LET(x, NA(), IFNA(x, 7))`
  is 7, and a calculation that never reads the name is not in error.** Forge
  refused the formula as it bound the name.
  <!-- test: a_let_name_holds_an_error -->
