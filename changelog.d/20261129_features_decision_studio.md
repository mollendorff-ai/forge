### Added

- **Forge Studio's simulate card shows a model's decision.** After "Run the simulation", a model with a `decision:` section gets each option's mean and the share of runs it is best in, the best choice, what knowing every uncertain input first is worth (EVPI), and what knowing each input alone is worth, largest first, as "about" figures, with the note that fewer than 5,000 runs lean the values low. The figures are `forge simulate`'s for the same runs and seed (`studio/tests/decision.mjs`). The ranges under the model's cards still skip the decision.
