### Added

- **A column of data may hold numbers, text and true/false together, each
  cell as its kind, as a sheet column does: `v: ['n/a', 100, 200]`.** It
  was refused ("Expected Text, found Number"). `SUM` of it is 300, `COUNT`
  2 and `COUNTA` 3, as in Excel; `null` among them is an empty cell. Model
  format 5.7.0 reads it (ADR-095), an earlier format is told so, and
  `forge upgrade --to 5.7.0` gives a file that has one the format it needs.

### Fixed

- **`forge import` keeps each cell of a sheet column of more than one kind
  as its kind.** A note among numbers (100, n/a, 200) was imported as 0,
  so `COUNT` was 3 and `AVERAGE` 100, where Excel gives 2 and 150; the
  numbers of a column that starts with text were imported as the text
  "100" and "200", and those of one that starts with TRUE as FALSE. The
  column is now mixed, in model format 5.7.0, and `forge export` writes each
  cell back as its kind. A cell that holds an error is its text, with a
  warning that names it.
  <!-- test: a_column_of_a_note_and_numbers_comes_in_and_goes_out_cell_by_cell -->
  <!-- test: a_note_or_a_logical_value_among_numbers_is_kept -->
