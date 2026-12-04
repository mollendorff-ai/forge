### Removed

- **A scenario's override can no longer be a formula in Forge's library.** `ScalarOverride::Formula` and `ScenarioDefinition::with_formula` are gone. No model format accepted a formula there, so models and the command line are unchanged. An override is a number or a date.
