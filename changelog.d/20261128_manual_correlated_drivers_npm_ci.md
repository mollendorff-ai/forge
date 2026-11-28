### Changed

- **The printed simulations of a correlated model show the note on its drivers.** `docs/EXAMPLES.md`'s correlated model and `docs/FEATURES.md`'s launch print `(correlated -0.6 with financials.revenue)` and the like beside each driver in a `correlations:` entry, as `forge simulate` now prints it.
- **The READMEs of the VS Code extension, the Mermaid check and Forge Studio say `npm ci`.** Each folder commits a `package-lock.json` and CI installs from it; `npm install` is for adding or upgrading a package only.
