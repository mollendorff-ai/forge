### Changed

- **`forge simulate` does about a twentieth less work on a small model**
  (4% fewer instructions on `examples/monte-carlo.yaml`, 4.5% on
  `examples/bagel/bagel_simulate.yaml`), with every figure it prints and
  writes the same, draw for draw. An output is ranked once for its drivers,
  not again for each input; the inputs of a draw are set in one map kept for
  the whole simulation; and the hash that finds a model's plan, worked out in
  each draw, is a faster one.
