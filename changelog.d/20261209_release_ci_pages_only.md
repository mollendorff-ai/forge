### Changed

- **A pull request of pages and roadmaps alone skips CI's jobs that build, test or measure the code.** A first job, What the change holds, reads the pull request's paths: when every one is Markdown at the top or under `docs/`, a roadmap or a changelog fragment that no test of the code names, those jobs conclude skipped, and the build, the repository's checks and the VS Code extension's test still run. A push to `main` runs every job. Markdown under `examples/`, `skills/` or `studio/` now counts as code for the git hooks too, as tests walk those folders.
