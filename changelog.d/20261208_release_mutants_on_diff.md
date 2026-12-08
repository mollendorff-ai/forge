### Added

- **Each pull request's changes to the engine are tested by mutation.** A new CI job changes each line a pull request changes in `src/` (a `<` to `<=`, a `+` to `-`) and fails when no test notices, so a test that only runs the code no longer passes for one that checks its answer (ADR-090).
