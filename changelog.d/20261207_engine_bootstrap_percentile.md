### Fixed

- **`forge bootstrap` with `statistic: percentile` interpolates, as `PERCENTILE()`, `forge simulate` and R do.** It took the nearest rank: on the data 1 to 10 the 85th percentile was 9, not 8.65, and on the six returns of the command's own `--help` the 90th was 0.12, the largest, not 0.10. Every resample was read the same way, so the intervals move too. A spec of the percentile statistic now compares it with R's `boot` in the Validation workflow.
