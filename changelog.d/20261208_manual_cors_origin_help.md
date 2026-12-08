### Changed

- **`forge serve --help` and FEATURES.md say that a browser page of another origin gets 403.** The help of `--cors-origin` and the Security paragraph used to present the flag as allowing CORS only; a page of another site or port, or a file opened in the browser, is refused on every route unless `--cors-origin` lists its origin.
