### Fixed

- **The drivers' ranks end when a sample is NaN or infinite.** Ranking a
  sample that held a NaN or an infinity never ended, so a program that
  embeds Forge's Monte Carlo engine, and gives it an output with such a
  value, hung. The ranks are now R's `rank()`: an infinity ranks as the
  number it is, and a NaN after every number. `forge simulate` itself
  never reached it: Forge refuses a formula or a distribution whose result
  would overflow.
  <!-- test: a_nan_or_an_infinite_sample_is_ranked_as_r_ranks_it -->
