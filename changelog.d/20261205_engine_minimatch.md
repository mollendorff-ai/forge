### Fixed

- **The VS Code extension is packaged with minimatch 11.0.10.** 11.0.9, which `editors/vscode/package.json` overrides `@vscode/vsce`'s minimatch to, has a low-severity advisory (GHSA-3924-r96c-gp9w, Dependabot alert 30), fixed in 11.0.10. Nothing in the extension changes.
