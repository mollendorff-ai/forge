### Added

- **Model format 5.7.0, with `decision:`: a choice between named options** (ADR-083, step 1). A model names its objective (`maximize: year.profit`, or `minimize:`) and two to twenty options, each with the inputs it sets in `scalars:`, as a scenario sets them. An option sets only inputs with a plain value, never an uncertain one. `forge validate`, `forge schema v5.7` and the editors' schema read it, and a decision needs a `monte_carlo:` section. The best choice, its share of the draws and what knowing every uncertain input first would be worth are worked out on the simulation's draws; `forge simulate` and its MCP tool show them from a later step of ADR-083.

### Changed

- **A top-level group named `decision` stays a group before format 5.7.0.** `examples/realestate/realestate_flex.yaml` (format 5.4.0) has one and calculates as before. `forge upgrade --to 5.7.0` refuses a file with a group of that name and says to rename it first, as it refuses a group named `expect` for 5.6.0. `forge edit rename` renames a name in a decision's objective and options as it does in a scenario's.
