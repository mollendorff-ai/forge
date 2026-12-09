### Changed

- **A commit of pages and roadmaps alone is checked in a minute and a half, not 4 to 8.** The pre-commit hook runs only what the change can fail: the Markdown lint and the repository's checks for a page, a roadmap or a changelog fragment; formatting, clippy and the repository's checks for code. The tests of the code run in a new pre-push hook, when the branch changes code. CI still runs every check on every pull request. A checkout made before this change copies the hooks once: `cp .cargo-husky/hooks/* .git/hooks/`.
