### Changed

- **The decision-tree example says how to write a later choice.** `forge examples decision-tree`, which agents read through `forge_examples`, now says that every choice is a decision node, a later offer included (accept and refuse, never a `value:` on the chance branch, which takes the offer even when refusing pays), and that `--vary node.branch` shares what is left among the node's other branches. `forge decision-tree --help` and the forge-modelling skill's YAML reference say the latter too.
