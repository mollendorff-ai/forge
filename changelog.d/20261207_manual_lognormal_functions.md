### Changed

- **`forge functions` says `MC.Lognormal` takes the value's own mean and standard deviation, not its logarithm's**, and so does the function list in `docs/FUNCTIONS.md`, which CI writes from it. The conversion from R's or Excel's parameters and from a median moved to `docs/FEATURES.md`, beside the distributions: CI's regeneration of `docs/FUNCTIONS.md` had deleted it, and `main`'s repository checks failed.
