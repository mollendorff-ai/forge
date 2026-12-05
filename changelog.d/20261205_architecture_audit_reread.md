### Fixed

- **The architecture pages' C4 diagrams say what the code does.** A second reading against the code found arrows missing or misdrawn: the command cores call the calculator directly, only Studio's page calls the Forge client, `model` is Studio's one browser-only tool, `watch` and `upgrade` use the engine, `forge serve`'s router checks its configuration and binds the address, and the offline cache fetches from GitHub Pages rather than being served by it. The activity diagrams now show the error paths they had left out.
