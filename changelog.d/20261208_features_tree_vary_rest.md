### Changed

- **`forge decision-tree --vary` says what happens to the node's other branches.** The line above the switches reads `Varying verdict.win (now 60.0%; verdict.lose is the rest):`, or `the other branches share the rest` for a node of more than two; `forge_decision_tree`'s description says the same, and its `vary` result names them in `others`. An agent had taken the answer for one whose chances no longer summed to 1.
