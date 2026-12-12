### Fixed

- **OFFSET gives the block its height and width name, moved down and across
  the table's columns as `forge export` lays them out.** It gave one value,
  the reference's at the row offset, and read its columns, height and width
  for nothing: `SUM(OFFSET(d.a, 0, 1))` was 10 where Excel gives 15,
  `SUM(OFFSET(d.a, 1, 0))` 20 where Excel gives 140 (the empty cell below
  the table), and a height or width of 0 or a move left of column A was
  read as 10 where Excel gives #REF!. A negative height counts up and a
  negative width left, as the maintainer's Excel does. A block wider than
  one column is refused, since Forge has no two-dimensional values
  (ADR-064), but ROWS and COLUMNS of it are answered. A formula column OFFSET reaches before it is
  calculated is refused, never read as empty.
  <!-- test: offset_gives_the_block_its_arguments_name -->
- **ROW and COLUMN read the reference INDEX and OFFSET give.**
  `ROW(INDEX(d.a, 3))` and `COLUMN(OFFSET(d.a, 0, 2, 1, 1))` were refused
  with "ROW needs a table column"; they are 3 (Excel's 4, less the header
  row) and 3.
  <!-- test: row_and_column_read_the_reference_index_and_offset_give -->
- **INDIRECT reads a formula column or scalar.** `SUM(INDIRECT("d.k"))` of
  a formula column was refused with "cannot resolve 'd.k'": the formula was
  calculated before the column its text names. The text given to INDIRECT is
  now a name the formula reads, and a scalar whose OFFSET moves across a
  table, or whose INDIRECT builds its text, is calculated after the formula
  cells it may reach (but those that read it back).
  <!-- test: indirect_reads_a_formula_column -->

### Changed

- **INDEX takes a row or column of 0 as the whole column or row**, as
  Microsoft's INDEX page says: `SUM(INDEX(d.a, 0))` is the column's sum. It
  was refused.
- **`forge export` writes OFFSET of a table column as Excel's own formula**,
  `OFFSET('d'!$A$2:$A$6, 1, 0)`, where it wrote OFFSET's value.
