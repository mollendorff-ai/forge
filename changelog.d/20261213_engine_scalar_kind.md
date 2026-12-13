### Fixed

- **A scalar whose formula gives TRUE, FALSE or a number in quotes keeps
  it, as a cell of Excel does.** With `hit: =sales > 100`, `=IF(hit = TRUE,
  1, 0)` is 1, `SUM(hit, 10)` is 10, `COUNT(hit)` is 0 and `ISLOGICAL(hit)`
  TRUE; with `code: ="5"`, `code = "5"` and `ISTEXT(code)` are TRUE. Forge
  held the scalar as 1 or 5 and gave 0, 0, 11, 1, FALSE and FALSE, where the
  exported workbook gave Excel's answers. Arithmetic still reads TRUE as 1
  and "5" as 5. `forge calculate` prints TRUE or FALSE and its JSON is
  `true` or `false` (or the text); the model file keeps 1 or 0, as its
  format has no logical value. <!-- test: a_scalar_keeps_its_logical_value_and_its_text -->
- **A scalar that holds TRUE, given as a criterion, meets the TRUE cells:**
  `COUNTIF(t.b2, want)` with `want: =TRUE` over `[TRUE, 1, FALSE, 0, TRUE]`
  is 2, as in Excel. It was 1, the number 1 only; SUMIF and the other
  conditional functions alike.
  <!-- test: a_scalar_that_holds_true_as_a_criterion_meets_the_true_cells -->
