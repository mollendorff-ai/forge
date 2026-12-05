### Added

- **`forge schema --summary` (and `forge_schema` with `summary: true`) gives a short view of a model format.** About 2 KB, against 43 KB for the schema: each top-level section, its keys (`*` marks a required one), one line on it, and how a formula is written in a group of scalars and in a table. It is made from the schema, so a section added to a format appears in it.
