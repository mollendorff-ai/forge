### Fixed

- **An error in one item of an array stays in its item, as in Excel.**
  `SUM(IFERROR(1/{1;0}, 0))` is 1 (it was 0: IFERROR read the whole array
  as one error), `SUM(IFERROR(SQRT({4;-1}), 0))` is 2, and
  `SUMPRODUCT(--ISNUMBER(FIND("B", UPPER(d.t))))`, the usual way to count
  the cells that hold a text, counts them, where Forge refused it. The IS
  functions, IFERROR, IFNA, COUNT, COUNTA, IF, INDEX and ROWS read an
  item's error there, MATCH of several values keeps each one's #N/A in its
  item, and CHOOSE, LET, a LAMBDA's call, IFS and SWITCH hand it on; `SUM`, `AVERAGE` and every
  other function meet it as the formula's error, naming the item (ADR-093).
  <!-- test: an_item_in_error_stays_in_its_item -->
- **Text that is no logical value in an array condition is #VALUE! in its
  item, as in Excel**: `SUM(IF({"x", TRUE}, 1, 0))` is #VALUE!, where Forge
  read "x" as FALSE and gave 1. <!-- test: an_array_condition_reads_text_by_the_same_rule -->
- **Arrays given to a function of one value pair up by row and column, as
  in Excel**: a row with a column makes a table (`MOD({7;8;9}, {2,3})` is
  three rows of two), and past an array's rows or columns an item is #N/A:
  `SUM(IFNA(MOD({1;2;3}, {1;2}), 7))` is 7, where Forge refused two lengths.
  <!-- test: arrays_pair_by_row_and_column_and_errors_are_handed_on -->

### Added

- **ISERR**, TRUE for an error other than #N/A, as Excel's IS functions
  page says. Forge has 207 functions.
