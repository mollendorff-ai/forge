### Fixed

- **The VS Code extension is packaged with minimatch 11.0.9.** `@vscode/vsce` brought minimatch 10.2.6, which a glob pattern can make slow (GHSA-g3hv-75wg-m249, moderate); no `vsce` release asks for a fixed one yet, so `editors/vscode/package.json` overrides it. Nothing in the extension changes. Scorecard read 7.1 on 2026-11-28, with Binary-Artifacts at 10.
