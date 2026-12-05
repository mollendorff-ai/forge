### Fixed

- **A `---` line inside a block of text no longer splits a model into documents.** A description written with `|` that held an indented `---` line was cut there, and the halves failed to parse as documents no one wrote. Only `---` at the start of a line separates documents, in every command that reads a file of several, in `forge upgrade`, and when `forge calculate` writes its results back. A separator written with leading spaces (`  ---`) was accepted before and is text now, as YAML defines it.
