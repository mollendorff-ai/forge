### Fixed

- **A decision tree or a Bayesian network of any depth no longer overflows the stack.** A decision tree of 5,000 nodes, each the next one's only branch (660 KB of YAML), ended `forge serve` and `forge mcp` with `thread 'tokio-rt-worker' has overflowed its stack`, and one of 100,000 nodes ended `forge decision-tree`. The rollback, the optimal path, the outcomes and the cycle check of a tree, and a network's cycle check and order, now keep a stack of their own: the answers are the same, and a chain of 100,000 decision nodes is analyzed on a thread of 2 MiB.
