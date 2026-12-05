### Fixed

- **`forge upgrade` raises a file of several YAML documents.** It refused every one, saying that YAML with more than one document is not supported. Each document is now upgraded to the target format on its own, and the file is written back with its separators, its comments and each document's `_name`; a document already in the target format is left as it is.
