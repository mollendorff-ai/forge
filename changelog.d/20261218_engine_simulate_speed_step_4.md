### Changed

- **`forge simulate` does about a tenth less work on a small model** (9%
  fewer instructions on `examples/monte-carlo.yaml` and on
  `examples/bagel/bagel_simulate.yaml`), with every figure it prints and
  writes the same, draw for draw. A row formula reads its table's columns
  shared with the table's other formulas, where each formula put every
  column's name among the model's names and took it out again.
