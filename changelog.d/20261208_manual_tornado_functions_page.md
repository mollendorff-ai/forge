### Fixed

- **The guide's tornado section says what `forge tornado` does.** `docs/FEATURES.md` showed a `--visualize` flag that does not exist, `steps:` and an input's `base:`, which do not change the result, output keys Forge does not write, and a swing halved; it now shows `examples/tornado.yaml`, its printed diagram, the keys `--output` writes, and that a swing is the whole range. Scenario analysis takes any number of scenarios, not 2 to 10.

### Changed

- **`docs/FUNCTIONS.md` is checked against `forge functions --json`.** A line written there by hand fails the repository checks, where CI used to delete it after the merge.
