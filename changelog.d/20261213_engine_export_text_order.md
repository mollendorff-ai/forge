### Changed

- **`forge export` writes `<`, `>`, `<=` and `>=` on text as formulas, where
  it wrote their values with a warning.** Forge orders text as Excel does
  since E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER, so a column of words or of
  codes kept as text (`"02139"`) compares the same in the workbook. A
  column that holds a date among other text (`n/a` among dates), and text
  made in the formula, are still written as values: Forge orders a date as
  its day number and Excel as text.
