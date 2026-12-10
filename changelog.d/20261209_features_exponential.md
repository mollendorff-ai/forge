### Added

- **`MC.Exponential(mean)`, for waits, times to failure and the gaps between events.**
  It takes the mean, in the value's own units as Forge's other distributions
  do, not R's rate: `rexp(n, 0.1)` and Excel's `EXPON.DIST(x, 0.1, TRUE)` are
  `MC.Exponential(10)`. A mean of 0 or below is refused, naming the
  conversion. Its plan figure is its mean (ADR-091). Forge has 205 functions.

### Changed

- **A distribution called with nothing between its parentheses names the arguments it takes.**
  `MC.Normal()` says `MC.Normal requires 2 arguments: (mean, stdev)`; it said
  `Invalid argument: cannot parse float from empty string`. An argument that
  is not a number names the distribution: `MC.Normal: invalid argument: ...`.
