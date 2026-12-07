### Changed

- **The pages that name `MC.Lognormal` say which mean and standard deviation it takes.** They are the value's own, not its logarithm's as R's `rlnorm` and Excel's `LOGNORM.INV` have them, so `MC.Lognormal(4.6, 0.47)` copied from R draws values near 4.6. `docs/FUNCTIONS.md` and the forge-modelling skill's YAML reference give the conversion: R's `rlnorm(n, 4.6, 0.47)` is `MC.Lognormal(111.1, 55.24)`. `docs/FUNCTIONS.md` also converts from a median and a coefficient of variation.
