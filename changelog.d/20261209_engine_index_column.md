### Fixed

- **`INDEX` reads its column argument.** `INDEX({1,2,3}, 1, 3)` is 3 (it
  was 1): a row constant is indexed by its column number, as in Excel. A row
  or column past the array is `#REF!`: `INDEX({1,2,3}, 2, 1)` (it was 2),
  `INDEX({1;2;3}, 1, 2)` and `INDEX(t.v, 3, 2)` of a table column (each was a
  value of the first column). Forge has no two-dimensional values (ADR-064),
  so any array but a row constant is one column, and a column number past 1
  is `#REF!` with a message that says so. A row or column number that is
  text, such as `"x"`, or negative is `#VALUE!` (text was read as 1).
  <!-- test: the_column_argument_is_read -->
