### Fixed

- **A file's `expect:` in a model below format 5.6.0 says it needs 5.6.0.** A top-level `expect:` with a formula such as `kinship.swerve_share: =1/3`, in a file whose `_forge_version` is earlier, was told to write the formula as `{formula: ...}`, which did not make it calculate; it now says to set `_forge_version: "5.6.0"`. A group named `expect` that the model reads, or that holds only numbers, is a group as before (ADR-074).
- **`forge upgrade --to 5.6.0` upgrades a file whose `expect:` is written as format 5.6.0's.** It refused it as a group named `expect`.
