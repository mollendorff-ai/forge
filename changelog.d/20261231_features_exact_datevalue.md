### Added

- **`EXACT` and `DATEVALUE`, as in Excel.** `EXACT(text1, text2)` compares
  case too, which `=` and `UNIQUE` ignore, item by item over arrays.
  `DATEVALUE(date_text)` gives the serial of a date written `YYYY-MM-DD`, from
  1900-01-01 on; a time after it is ignored, and anything else is `#VALUE!`.
