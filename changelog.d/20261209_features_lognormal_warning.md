### Added

- **`forge validate`, `forge simulate` and the MCP and REST results warn when an `MC.Lognormal` looks like a logarithm's mean and sd.** `MC.Lognormal(mean, std_dev)` takes the value's own mean and sd, where R's `rlnorm` and Excel's `LOGNORM.INV` take the logarithm's, so `MC.Lognormal(4.6, 0.47)`, meant as a median near 100, drew values near 4.6 with no word. The arguments can be right, so it is a warning, not an error: for a mean under 20 and either an sd under 1 or an sd under half the mean, it names the input and the value that has that mean and sd as its logarithm's (`MC.Lognormal(111.1, 55.24)`). `MC.Lognormal(100, 50)` says nothing. The result carries it as `warnings`, and `forge validate` still passes.
  <!-- test: the_rule_is_held_at_each_edge -->
