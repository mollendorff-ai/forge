# ADR-084: Where a Decision Tree's Choice Changes, Found by `--vary`

**Status:** Accepted (2026-12-01) and built, by the features lane; the maintainer may revise it. Forge Studio's tree card and forge-wasm's `decision_tree` take `vary` too (2026-12-01, F-STUDIO-VARY)
**Date:** 2026-12-01
**For:** roadmap F-TREE-SEEK. It builds on ADR-047 (one core function under every surface) and ADR-081 (every tool over REST), and changes none of their decisions

---

## Context

A tree's probabilities and values are numbers. `forge goal-seek`, `break-even` and `sensitivity` vary a model's scalars, so they cannot vary a tree. An agent asked at what chance of winning refusing a settlement would pay (examples/questions/settlement.yaml) wrote the tree again as scalars to run `forge goal-seek`; the scalars took the second offer at every chance, and it answered 68% where rolling the tree back gives 65.4% (85 / 130). Agents made the same mistake by hand in other rounds of the first-user trials.

## Decision

`forge decision-tree model.yaml --vary node.branch` (and `vary` on `forge_decision_tree`, over REST and the MCP server) rolls the tree back with the probability of one branch of a chance node at 0, 0.001, 0.002 ... 1, and reports each decision whose best choice differs between two steps. It halves the step until the point is found to 15 digits, and prints it, with the choice below and above.

The other branches of the chance node keep their proportions among themselves and share what the varied branch leaves. A node whose other branches have no probability to share is refused, and so is a node that is not a chance node.

The result is in `TreeResult.vary`, with the branch's probability as written (`probability`) and the `switches`, by rising probability. It is absent without `--vary`.

## Why this and not formulas in a tree

The other way was to let a tree's probabilities and values be formulas over the model's scalars (as ADR-074 made a Bayesian network's), so goal-seek, break-even and sensitivity vary them. It is larger: the tree's parser, its schema in every format, `forge upgrade`, the writer and the editors all change, and every analysis then has to roll a tree back at each try. It answers a wider question (any value or probability, as a function of any input) than the one that went wrong. `--vary` answers that one, with no new format. Formulas in a tree remain possible later; `--vary` then stays as the direct answer.

## Limits

- One probability at a time. A value that varies (what the trial is worth, not its chance) is not found; the agent writes it as a probability or edits it.
- The step is 0.001. Each change inside a step is found, one after another, but a decision that changes and changes back within a single step is not seen.
- A choice tied with the one taken (within the engine's tolerance, 1e-9 of the value) is no change, so two branches equal up to rounding do not report a change at every step. The point itself is bisected on the strict best, so it is exact to 15 digits.
- The node is named up to the dot after which its branch begins: the first dot whose left side names a node of the tree, so a node's name may hold a dot.
- Each step rolls the tree back once, each node once however many branches lead to it, without the path and outcomes an analysis adds: about 1,000 roll-backs, and 60 more for each change.
