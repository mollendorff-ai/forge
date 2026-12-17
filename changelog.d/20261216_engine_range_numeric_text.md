### Fixed

- **Text that reads as a number is left out of `SUM`, `COUNT`, `AVERAGE`
  and the other aggregates, as Excel leaves out any text in a range or an
  array.** On a column `x, "3", y` `SUM` was 3 and is 0, `COUNT` 1 and 0,
  `AVERAGE` 3 and #DIV/0!, `MAX` 3 and 0, `COUNTIF(t, ">2")` 1 and 0;
  `SUM({1,"3",2})` was 6 and is 3, and `SUM(UNIQUE({2;"2";2;3}))` 7 and 5.
  The conditional functions' sum ranges and comparisons leave it out too.
  A date written as text is still its day number, and text typed as an
  argument (`SUM("3", 1)`) or met by an operator (`"3" + 1`) is still read
  as its number. A column a workbook gives as `n/a, 100, 200` keeps its
  numbers as numbers since `forge import` writes it as a column of more
  than one kind (ADR-095), so its sum stays 300.
  <!-- test: numeric_text_in_a_range_is_no_number -->
- **`forge export` writes an aggregate over a column of text with digits
  and no date as a live formula** (`SUM`, `COUNT`, `AVERAGE`, `MAX`, `MIN`
  and the like, and `COUNTIF` with a comparison to a number), now that
  Forge and Excel both leave that text out; it was written as Forge's value.
  <!-- test: validation/gnumeric/tests/functions/range_values.yaml -->
- **Arithmetic reads text as `VALUE` does: `"50%"+1` is 1.5, `"$5"+1` 6
  and `"1,000"+1` 1001, as in Excel.** They were refused. A tab or a
  no-break space around the number is still no number.
  <!-- test: an_operator_reads_text_as_value_does -->
