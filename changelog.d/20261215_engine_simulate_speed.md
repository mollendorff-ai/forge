### Changed

- **`forge simulate` is faster: 1.7 times on the examples, 1.2 times on a
  model of 1,000 rows**, with every figure it prints and writes the same,
  draw for draw. A model with no game and no network no longer reads every
  formula's words again in each draw, looking for a game's or a network's
  result. `validation/bench/monte_carlo.py` times it against NumPy.
