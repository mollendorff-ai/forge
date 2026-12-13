### Changed

- **A run that a newer push cancels no longer ends with a red `CI passed`.** The gate and the mutants jobs ran under `always()`, so in a cancelled run they still started, saw their needs cancelled and failed, which mailed a failure for a head nobody waits for. They run under `!cancelled()` now: a failed or skipped job in a live run still fails the gate.
