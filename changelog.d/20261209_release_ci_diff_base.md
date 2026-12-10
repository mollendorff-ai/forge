### Changed

- **CI reads what a pull request changed from the commit it tests, not from `main` as it is when the job starts.** A pull request merged before CI's first job ran was read as changing nothing, so counted as pages alone, and its tests, coverage and mutants were skipped (#756). The changes job and the mutants job now diff the merge commit against the base it was made on, and an empty list of paths runs every job.
