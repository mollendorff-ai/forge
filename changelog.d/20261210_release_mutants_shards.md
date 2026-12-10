### Changed

- **CI's mutants job splits a large diff into shards that run side by side.** A first job counts the mutants on a pull request's lines in `src/` and runs them in one job per 20, at most 8; the check Mutants on the diff is green when every shard is. A diff of 78 mutants (#722) had run 2 hours 35 minutes in one job and lost its runner.
