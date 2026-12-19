### Changed

- **`forge simulate` calculates its draws on every core the machine has**,
  and on 4 cores answers about 3 times sooner (`examples/monte-carlo.yaml`
  at 100,000 draws in 0.48 s where it took 1.37 s,
  `examples/bagel/bagel_simulate.yaml` in 2.2 s where it took 6.6 s, a
  model of 1,000 rows in 11 s where it took 45 s), and `--seek` with it.
  Every figure it prints and writes is the same, draw for draw: the inputs
  are all sampled before the first draw is calculated, as before, and each
  thread calculates a run of neighbouring draws whose outputs are put back
  in their order. A run of fewer than 128 draws, and Forge Studio in the
  browser, still use one.
