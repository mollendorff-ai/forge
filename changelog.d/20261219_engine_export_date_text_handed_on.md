### Fixed

- **`forge export` keeps date-shaped text handed on by `LET`, `CHOOSE`,
  `IF` or `INDEX` as text where `N`, `ISNUMBER`, `ISTEXT`, `ISNONTEXT`
  or `TYPE` reads it.** `=LET(x, "2024-01-15", N(x))` and
  `=N(CHOOSE(1, "2024-01-15"))` are 0 in Forge, as in Excel, but the
  workbook held `DATE(2024, 1, 15)` there, which recalculates to 45306;
  `=N(INDEX({"2024-01-15","x"}, 1))` was written as a value. Each is now
  written live and gives 0. A call that gives such text in some cases
  and a date or a number in others (`=N(IF(v > 1, "2024-01-15", d))`)
  is written as its values.
  <!-- test: date_text_handed_on_is_text_to_n -->
  <!-- test: validation/gnumeric/tests/functions/information_of_an_array.yaml -->
