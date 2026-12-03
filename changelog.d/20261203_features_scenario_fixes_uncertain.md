### Changed

- **A scenario that sets every uncertain input needs no `--plan`.** `forge game`, `calculate`, `compare` and `scenarios` used to refuse a model with `MC.*` inputs even under a scenario that set each of them to a number; they now run it, and give what `--plan` gives. A scenario that leaves an input uncertain is still refused, and the message names the scenario.
