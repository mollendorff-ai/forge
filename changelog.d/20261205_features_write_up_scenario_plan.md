### Fixed

- **A write-up's link under a scenario that sets every uncertain input needs no `?plan`.** The link's scenario is now applied first, as `forge calculate --scenario` does, and only what it leaves uncertain needs `?plan`; the link was refused before.
