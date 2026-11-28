### Changed

- **`forge validate` checks a model that holds only a decision tree.** It reads the tree as `forge decision-tree` does, says it is well formed (every node has branches, each chance node's probabilities add up to 1, every `next:` names a node, no path loops) and names the command that gives its answer; a broken tree fails, there and in the MCP and REST `forge_validate`. It used to warn "No tables or scalars found" and pass.
