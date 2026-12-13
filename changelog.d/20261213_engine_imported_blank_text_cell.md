### Fixed

- **An empty cell inside a column of text is imported as an empty cell,
  not as the text "".** On a sheet column a, (empty), b,
  `ISBLANK(INDEX(t.name, 2))` was FALSE and `COUNTIF(t.name, "<>")` and
  `COUNTIF(t.name, "*")` were 3, where Excel gives TRUE, 2 and 2, and
  `forge export` wrote the cell back as text. A column of text may now hold
  `null`, an empty cell, in model format 5.7.0, as a column of numbers can
  from 5.3.0 (ADR-059); `forge import` writes 5.7.0 for one, and an earlier
  format is told which one has it.
  <!-- test: an_empty_cell_among_text_stays_empty -->
  <!-- test: validation/gnumeric/tests/functions/empty_text_cell.yaml -->
