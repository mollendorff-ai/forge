### Changed

- **The guide, the README and the MCP page give the Claude Code plugin's two lines.** `/plugin marketplace add mollendorff-ai/forge`, then `/plugin install forge@forge`, installs the skill and the server together. The pages also say to install the `forge` binary first, since the plugin never downloads it.
- **`forge import --help` says what `--split-files` and `--multi-doc` write:** one file (or document) per table, and one for all the scalars. It used to say one per sheet, but two sheets of scalars become one file.
