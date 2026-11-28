### Fixed

- **`install.sh` finds the latest release where GitHub's release page is refused.** It reads where `releases/latest` redirects to without opening that page, then, if that fails, where the latest release's `checksums.txt` redirects to, then GitHub's API. Its error, when all three fail, names no release: it used to suggest `FORGE_VERSION=v10.0.0-rc.25`, and an agent on a limited network installed that release, twelve old.
