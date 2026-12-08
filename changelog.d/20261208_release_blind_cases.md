### Changed

- **A change in what Forge answers now gets blind cases before it merges.** A fresh agent, given the roadmap item, its ADR and the `--help` text but not the code, writes cases whose figures come from outside Forge, and the author may not change them (`docs/SESSIONS.md`, ADR-090).

### Removed

- **The file `json` at the repository's root**, a debug print committed by mistake that nothing read.
