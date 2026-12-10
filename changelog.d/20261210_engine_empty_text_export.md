### Fixed

- **`forge export` writes a text cell that holds `""` as text, not as no
  cell.** A text column with `""` in a row (`t: ['', 'x', 'y']`) was written
  with no cell there, so the workbook read it as empty: `ISBLANK` TRUE and
  `ISTEXT` FALSE in Gnumeric and LibreOffice, where Forge, as Excel's ISBLANK
  page says of a cell that holds text, gives FALSE and TRUE, and `COUNTA` 2
  where Forge gives 3. It is written as the formula `=""`, which every engine
  reads as text of length 0, and `forge import` reads it back as `""`. A
  formula row that gives `""` caches `""` for a viewer that does not
  recalculate, where it showed 0.
  <!-- test: an_empty_text_is_written_as_text -->
  <!-- test: validation/gnumeric/tests/functions/empty_text.yaml -->
- **A text that holds `""` is text to `COUNTIF`, `SUMIF`, `MATCH` and the
  other criteria, as in Excel.** Forge read it as no cell, so that it agreed
  with the workbook `forge export` wrote. On `t: ['', ' a  b ', 'Banana',
  'date', 'x', 'Hello World']`, `COUNTIF(t.t, "*")` is 6 (was 5): Excel's
  COUNTIF page says `*` matches any sequence of characters, the empty one too.
  `MATCH("*", t.t, 0)` is 1 (was 2), `COUNTIF(t.t, "<=b")` 2 (was 1) and
  `COUNTIF(t.t, "<>")` 6 (was 5), as Gnumeric and LibreOffice give on the
  exported workbook.
  <!-- test: an_empty_text_is_text_to_a_criterion -->
  <!-- test: validation/gnumeric/tests/edge/edge_generated.yaml -->
- **`COUNTIF(range, "=")` counts only the empty cells, not a cell that
  holds `""`.** It counted both, as `COUNTIF(range, "")` rightly does;
  Excel for iPhone, measured by the maintainer on 2026-12-10, gives 0 for
  `"="` on a cell that holds `""` among apple, Banana and x, where Forge gave
  1. <!-- test: measured_by_the_maintainers_excel -->
