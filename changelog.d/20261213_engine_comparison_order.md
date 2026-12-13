### Fixed

- **`<`, `>`, `<=` and `>=` put a logical value above every number, as
  Excel does: `TRUE > 100` and `FALSE > 1E300` are TRUE.** Both were FALSE,
  as Forge read TRUE as 1 and FALSE as 0; the exported workbook said TRUE.
  <!-- test: a_logical_value_is_above_every_number -->
- **`<`, `>`, `<=` and `>=` keep text as text, as Excel does: `"2" > 2` is
  TRUE, `"10" < "9"` is TRUE and `"a" < "B"` is TRUE.** Text that spelled a
  number was ordered as that number, so a column of codes kept as text
  (`"02139"`, `"10001"`, `"9"`) gave `zip > "1"` TRUE for all three where
  Excel gives FALSE, TRUE, TRUE; other text was refused. Every number is
  below every text, every text below FALSE, and FALSE below TRUE; two texts
  compare by their letters without case; a date is still its day number,
  and an empty cell is 0 beside a number, "" beside text and FALSE beside a
  logical value. <!-- test: a_column_of_codes_kept_as_text -->
