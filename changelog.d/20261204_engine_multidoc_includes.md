### Fixed

- **A file of several YAML documents keeps its `expect:` and its `decision:`.** Both were dropped without a word when the documents were merged, so `forge validate` passed a two-document model that did not give what its `expect:` said. Each document's `expect:` is now kept, a name expected in two documents is refused, and a second `decision:` is refused as a second network is.
- **Two includes with the same `as` are refused, naming both files.** The same file named again under its name is still one include. The second file used to replace the first, and the model calculated from it with no word of the first.
- **CI runs on a pull request that changes only what its checks read**, such as `scripts/`, `Makefile`, `clippy.toml`, `rustfmt.toml`, `install.sh` or `server.json`.
