### Fixed

- **A row formula that gives text in some rows keeps its numbers as numbers,
  as Excel does.** On `n: [4, null, 1, 2]`, `m: '=IF(n > 3, "big", n)'` was
  stored as the text `"big", "", "1", "2"`: `ISNUMBER(INDEX(d.m, 3))` was
  FALSE, `MATCH(1, d.m, 0)` `#N/A` and `COUNT(d.m)` 2. Each row now keeps the
  kind of value its formula gave, and the empty cell gives 0, so the column is
  `big, 0, 1, 2`, and those are TRUE, 3 and 3, as in Gnumeric and LibreOffice.
  A column whose first row gave `TRUE` turned its numbers into true and false
  (`=IF(n > 3, TRUE, n)` summed to 0, where Excel gives 3), and a column whose
  first row gave a number was refused at its first text (`row 2: result is
  not a number`); both now hold each row as it is. `forge export` writes each
  row as its kind, and writes live a formula that reads a column of words and
  numbers. <!-- test: a_text_first_row_keeps_the_other_rows_numbers_as_numbers -->
  <!-- test: validation/gnumeric/tests/functions/mixed_formula_column.yaml -->
