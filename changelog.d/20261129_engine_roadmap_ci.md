### Fixed

- **A pull request that changes only a roadmap runs CI.** `.asimov/**` was not in the paths that start `ci.yml`, so a change to `.asimov/roadmap/*.yaml` alone ran only CodeQL, and the lanes check of `validation/repo` (every roadmap parses, a finished item has its `built:` line) did not run before it merged.
