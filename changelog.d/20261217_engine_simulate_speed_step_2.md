### Changed

- **`forge simulate` does about a tenth less work in each draw of a small
  model** (9% fewer instructions on `examples/monte-carlo.yaml`, 13% on
  `examples/bagel/bagel_simulate.yaml`), with every figure it prints and
  writes the same, draw for draw. A row formula's columns are built once
  until they change, not again for every formula of the table; the column
  numbers and the names of the formula cells are worked out once for the
  simulation; and an included file's model is calculated without a copy of
  it in each draw.
