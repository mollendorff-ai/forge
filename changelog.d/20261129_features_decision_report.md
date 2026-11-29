### Added

- **`forge simulate` prints a model's decision.** A model with a `decision:` section gets a section in the report: each option's mean and the share of runs it is best in, the best choice (and whether the simulation can tell it from the runner-up), what knowing every uncertain input first is worth (EVPI), and what knowing each input alone is worth, largest first, as "about" figures. Below 5,000 runs it says the values lean low. The YAML of `-o` has the same figures under `decision:`, as the JSON did.
- **The `forge_simulate` MCP tool, its REST endpoint and forge-wasm's `simulate` give the decision.** Send `decision: false` to leave it out and skip the calculation of each option at every run; Forge Studio's ranges do.
