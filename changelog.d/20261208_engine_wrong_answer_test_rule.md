### Added

- **A fix for a wrong answer carries a test whose figure comes from outside Forge.** AGENTS.md has the rule: 100% coverage says which lines ran, not that an answer is right, and every wrong answer found on 2026-12-07 was in code already fully covered. Each entry under `### Fixed` in a changelog fragment now names its test (`<!-- test: name -->`), and the repository checks fail when it names none or one that does not exist.

### Changed

- **Two roadmap items on finding wrong answers that coverage misses.** A sweep compares every function with LibreOffice on booleans, numeric text, dates with a time of day, each optional argument and rows against columns; and the unit tests whose expected figure has no source outside Forge are listed and checked, the finance and lookup functions first.
