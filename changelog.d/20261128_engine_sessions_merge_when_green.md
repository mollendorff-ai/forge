### Changed

- **Sessions open and merge their own pull requests when CI is green.** `docs/SESSIONS.md` used to say only when the maintainer asks. A fresh agent reads a code change first, and the engine lane decides when to release. Scorecard's Code-Review check stays at 0, and the roadmap says why (S-SCORECARD-SETTINGS).
- **Pinned-Dependencies stays at 9 for now.** The one unhashed install is the games suite's comparison libraries, which run only in CI; it is not changed before 10.0.0 (E-SC-PINNED).
