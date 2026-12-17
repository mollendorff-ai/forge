### Fixed

- **Text handed on stays text to `N`, `ISNUMBER`, `ISTEXT` and `TYPE`, a
  date's shape or not: `LET(x, "2024-01-15", N(x))` and
  `N(INDEX({"2024-01-15","x"}, 1))` are 0, as in Excel.** They gave 45306,
  the day number. Text typed in the formula, or made by `&` or a text
  function, is now text also when a `LET` name, `IF`, `CHOOSE`, `IFS`,
  `SWITCH`, `INDEX`, `VLOOKUP`, `HLOOKUP`, `XLOOKUP`, `SORT`, `UNIQUE`,
  `FILTER` or a `LAMBDA` parameter hands it on. A date from `DATE`, `EDATE`
  or the model keeps its day number.
  <!-- test: n_of_text_shaped_as_a_date_is_the_maintainers_excel -->
