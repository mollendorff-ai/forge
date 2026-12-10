### Fixed

- **`UNIQUE` keeps a number and the same digits as text apart, as Excel does.**
  `ROWS(UNIQUE({1;"1"}))` gave 1, because 1 and `"1"` were one value to it;
  Excel gives 2 (measured in Excel for iPhone), as its `=` does (`1="1"` is
  FALSE). <!-- test: unique_keeps_a_number_and_its_text_apart -->
