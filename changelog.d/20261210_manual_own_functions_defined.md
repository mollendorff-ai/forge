### Changed

- **`docs/FEATURES.md` gives the rule of each of Forge's own functions.** `VARIANCE_STATUS` counts anything within 1% of the budget as on target (`=VARIANCE_STATUS(101, 100)` is 0), `VARIANCE_PCT` divides by the size of the budget and is an error for a budget of 0, and `BREAKEVEN_UNITS` and `BREAKEVEN_REVENUE` say when they are errors. A table of 22 formulas is calculated by `validation/repo`. The comment in `examples/variance.yaml` says the same.
