### Added

- **Forge Studio asks how likely a result is to pass a figure.** Under a result's range on its card, and in Analyze's simulation, "below 1,500" or "above 0" gives the chance `forge simulate` gives with that threshold, the same runs and the same seed; asking changes nothing, and Keep it writes the threshold into the model's simulation.
- **`forge edit --threshold 'year.profit<1500'`** asks a simulation the chance that an output passes a figure: the threshold is written under the output in `monte_carlo.outputs` (or the output is added), in the file's own style. The MCP tool `forge_edit` and forge-wasm's `edit` take it as `{"op": "add_threshold", "path": "year.profit", "value": "< 1500"}`.
