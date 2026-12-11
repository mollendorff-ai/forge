### Added

- **`forge elasticity FILE --output-var <variable>` ranks the inputs of an output by elasticity.**
  Elasticity is the percent the output moves for 1% more of an input, at the
  values in the file: it has no unit, so inputs in dollars, units and rates
  share one scale, and it needs no range for each input as `forge tornado`
  does. It is calculated 1% either side of the input, `(Y(1.01 x) - Y(0.99 x))
  / (0.02 Y)`, for each scalar with a value and no formula that the output
  reads, and ranked by size, largest first. An input at 0, a date, or an
  output at 0 has none: its row says so and is listed last. `--format json`,
  `--plan` for a model with `MC.*` inputs (refused without it), the MCP tool
  `forge_elasticity` (25 tools now) and the REST route `POST /api/v1/elasticity`
  (ADR-091).
