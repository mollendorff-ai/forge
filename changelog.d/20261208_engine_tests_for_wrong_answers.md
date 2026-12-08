### Changed

- **Each fix for a wrong answer found on 2026-12-07 now names its test.** The test must reproduce the reported case, fail on main, and take its expected figure from outside Forge. Every item also names an end-to-end case: a Gnumeric or LibreOffice spec, or a run of the command. A new roadmap item adds this as a rule in AGENTS.md, because 100% coverage does not catch a wrong answer: all of these findings were in code that was already fully covered.
