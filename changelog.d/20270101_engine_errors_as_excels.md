### Fixed

- **`ISNA` and `IFNA` read the error, not the text in its message.**
  `ISNA(VALUE("#N/A"))` was TRUE and is FALSE, and `IFNA(VALUE("#N/A"), -999)`
  was -999 and is `VALUE`'s own error.
  <!-- test: a_text_that_reads_na_is_no_na_error -->
- **`IFERROR` answers for an error in the data of `LARGE`, `IRR`, `CORREL` and
  24 other functions of a whole array.** `IFERROR(LARGE(1/{1,0}, 1), -9)` was
  refused and is -9.
  <!-- test: a_function_of_a_whole_array_gives_its_items_error -->
- **A date as `DAYS360`'s method is TRUE**, the European count, as in
  LibreOffice; it was an error.
  <!-- test: a_date_as_the_method_is_true -->
- **`IFERROR` refuses what Excel answers and Forge does not.** Around
  `INDIRECT` of a sheet's cells (`INDIRECT("C1")`, `INDIRECT("A:A")`), `ROW` or `COLUMN` of a scalar, day 60 (`WEEKDAY(60)`,
  `EDATE(60, 1)`), and an `IF` over a `SEQUENCE` of a column it gave its
  fallback in silence; the formula is now refused, with the reason.
  <!-- test: what_excel_answers_is_not_read_as_an_error -->
- **`IFERROR(NPV(1/{10,0}, 110), 0)` is refused**, where one rate in error made
  the whole call the fallback; Excel works each rate.
  <!-- test: an_error_beside_the_range_is_not_the_answer_of_the_call -->
