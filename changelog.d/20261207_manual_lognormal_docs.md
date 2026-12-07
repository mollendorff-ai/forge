### Changed

- **Every page that names `MC.Lognormal` says it takes the mean and standard deviation of the value itself**, not of its logarithm as R's `rlnorm` and Excel's `LOGNORM.INV` do, and `docs/FUNCTIONS.md` and the skill give the conversion from a median and a spread, and from R's `meanlog` and `sdlog`. A reader from R who wrote `MC.Lognormal(4.6, 0.47)` for a median near 100 drew values near 4.6, with nothing said. `forge functions` says the same.
