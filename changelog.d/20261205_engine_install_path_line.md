### Changed

- **`install.sh` prints the line that puts `forge` on the PATH.** Where `~/.local/bin` (or `FORGE_INSTALL_DIR`) is not on the PATH, it says to run the binary by its full path, and gives `export PATH="<folder>:$PATH"` to copy. An agent whose every command is a new shell had worked this out for itself, at a try each.
