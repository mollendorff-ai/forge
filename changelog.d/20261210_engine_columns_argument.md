### Fixed

- **`COLUMNS` works out its argument, as `ROWS` does.** `COLUMNS(1/0)` and
  `COLUMNS(NA())` gave 1, and `COLUMNS(UNKNOWNFN(1))` and
  `COLUMNS(UNIQUE({1,2,1}, TRUE))` passed `forge calculate` and
  `forge validate`, so a typo inside `COLUMNS` was never reported. The
  argument's error is now the answer (`#DIV/0!`, `#N/A`), and a refusal or an
  unknown function is reported as anywhere else, as in Excel and LibreOffice.
  <!-- test: columns_works_out_its_argument -->
  <!-- test: validation/gnumeric/tests/functions/lookup.yaml -->
