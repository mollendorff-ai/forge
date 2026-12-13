### Changed

- **The job that writes `docs/FUNCTIONS.md` after a merge no longer pushes to `main`.** It fails when the page on `main` differs from what `forge functions --json` gives, so a pull request carries the page it changes (`functions_md_is_what_ci_writes` already checks that before the merge); `main`'s ruleset takes no push from a job.
