### Fixed

- **`forge serve` no longer stops answering while a slow calculation runs.** `validate`, `calculate`, `audit`, `export` and `import` now run on their own threads, as the tools do, so `/health` and every other request are answered while they work. A body over 2 MB is answered `413` with `{"success": false, "error": ...}`, not axum's plain text.
