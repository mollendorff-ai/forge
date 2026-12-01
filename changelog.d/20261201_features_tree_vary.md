### Added

- **`forge decision-tree --vary node.branch` finds the chance at which each choice changes.** For the settlement example it says the claimant should refuse above 65.38% (85 / 130), where the same tree written as scalars for `forge goal-seek` gave 68%. `forge_decision_tree` takes `vary` as well (ADR-084).
