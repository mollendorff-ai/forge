## What changed, and why

<!-- What a user saw before, and what they see now. -->

## Checks

- [ ] A changelog entry is a new file in `changelog.d/` (not in CHANGELOG.md), in plain words.
- [ ] A bug fix (a wrong answer, an error, a crash, a wrong message) has a test that reproduces it, fails on the commit before the fix and passes after it. Say which commit it fails on:
- [ ] A new or changed command has an `examples/` model, and its numbers come from a calculation made outside Forge (by hand, a spreadsheet, R, Python), asserted in a test. Say how they were calculated:
- [ ] A change in what Forge answers (a new or changed function, command, analysis, tool or route) has blind cases: a fresh agent, given the item, its ADR and the `--help` text but not the diff, wrote them, and their figures are as it wrote them (`docs/SESSIONS.md`, ADR-090). Say which model wrote them, or why the change needs none:
- [ ] Docs this changes are updated, or carry a dated note if they describe a design that no longer exists.
- [ ] Numbers in this description were measured, not estimated.
