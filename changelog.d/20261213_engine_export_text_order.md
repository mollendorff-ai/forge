### Changed

- **`forge export` writes `<`, `>`, `<=` and `>=` on plain text as
  formulas, where it wrote their values with a warning.** Forge orders text
  as Excel does since E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER, so a column of
  words or of codes kept as text (`"02139"`), and text written in the
  formula, compare the same in the workbook when each text is ASCII letters,
  digits and spaces. Other text is still written as a value: a date written
  as text, text the formula makes or chooses, and letters beyond plain
  ASCII, which Excel orders by its collation.
