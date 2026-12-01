### Added

- **A guide page on what it is worth to find out** (M-VALUE-OF-INFORMATION-PAGE). `docs/guide/what-it-is-worth-to-find-out.md` declares a choice with `decision:` (model format 5.7.0) in the new `examples/questions/mortgage_or_tfsa_decision.yaml` and reads what `forge simulate` prints: each option's mean, the best, the EVPI and what knowing each uncertain input first is worth, with `--draws` to check it. The agent skill names `decision:` too.
- **`docs/FEATURES.md` has a section on `decision:`** (M-FORMAT-5-7-0), under Monte Carlo: the objective and options, how each option is calculated on the simulation's draws, what the report and its JSON give, and what the format before 5.7.0 does.
