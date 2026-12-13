### Changed

- **The Homebrew formula reaches `main` as a pull request, not a push.** The release's `homebrew` job opens it with the token of a GitHub App, queues it, and ends when it has merged; `install` then installs from `main` as a user does. `main`'s ruleset takes no push from a job. `Formula/forge.rb` alone counts as pages for what a change holds (`scripts/hook_changes.sh`), so the formula's pull request runs the light checks.
