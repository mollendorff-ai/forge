### Fixed

- **A decision tree or a Bayesian network of any depth no longer overflows the stack.** A decision tree of 5,000 nodes, each the next one's only branch (660 KB of YAML), ended `forge serve` and `forge mcp` with `thread 'tokio-rt-worker' has overflowed its stack`, and one of 100,000 nodes ended `forge decision-tree`. The rollback, the optimal path, the outcomes and the cycle check of a tree, and a network's cycle check and order, now keep a stack of their own: the answers are the same, and a chain of 100,000 decision nodes is analyzed on a thread of 2 MiB.

### Changed

- **A decision tree with chance nodes nested more than 1,000 deep is refused with a message.** The optimal path indents each chance node's branches under it, so its text grows with the square of the depth (16 MB for 2,000 nested chance nodes, about 20 GB for 100,000, which would end a server out of memory). `forge decision-tree` now says `Chance nodes are nested more than 1000 deep on the optimal path` instead; a tree up to 1,000 deep is written as before.
