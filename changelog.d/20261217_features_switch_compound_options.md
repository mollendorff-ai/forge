### Added

- **`forge real-options` values a compound option, an investment in
  stages, and a switch option, the right to run the project in another
  mode (ADR-096).** A compound takes `stages:`, each stage's `cost` and the
  latest year `at` it can start (a 5M pilot by year 1, then 5M for the plant
  by year 3, is worth 2,654,565.61 under `black_scholes` on a 12M project at
  30%, by Geske's formula). A switch takes `switch_to:` (the other mode's
  value, volatility, correlation and yield), `exercise_cost` (the cost to
  switch) and, to switch back and forth, `switch_back_cost`. `binomial`
  values both on a tree, a stage starting any time up to its date and a
  switch made at any step; `black_scholes` values two stages by Geske's
  formula and a single free switch at the horizon by Margrabe's. Since
  10.0.0-rc.44 both kinds were refused; the old single-cost forms still
  are, with a message that says what to write.
  `examples/plant-options.yaml` values a coal plant built in two stages and
  its conversion to gas, once or back and forth.
