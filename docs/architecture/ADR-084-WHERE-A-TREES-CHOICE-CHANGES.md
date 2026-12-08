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

## Addendum (2026-12-08): what each switch is worth, and a tie region

For roadmap F-TREE-VARY-VALUES. A switch says where the choice changes, but not how much the choice is worth either side of it, so a reader who wanted that rolled the tree back again by hand at other probabilities. And a decision whose two choices are worth the same over a range (a tie region, as two ways into the same subtree give) was reported at one end of it, the end the engine's tie-break by name happened to give, so a change of policy at the other end was hidden.

Each switch now carries `value`, what the decision is worth at the switch, and `before` and `after`, each a `probability` a step (0.001) outside the switch and what its `below` and `above` choices are worth there (within 0 and 1). The printed line ends `; worth $40,000.00 at 65.38%`, and two lines under it give the two choices' values at each side.

The steps now compare a decision's best choices, the best and those tied with it within the engine's tolerance, rather than whether the choice taken is still among them, and each change of them is a switch: `tied` names the choices tied past it, empty when one choice is best there. Two kinds of change are folded together first:

- A change into a tie of just the choices on its two sides, and out of it within a step, is the band of the tolerance around a crossing. It is one change, at the exact point where the best choice changes (halved again on the best alone, so the point keeps its 15 digits).
- A change from one choice into a tie, followed by the change out of it to one choice, is one switch, a tie region: `at` is where the tie begins, `tied_to` where it ends, `tied` the choices tied between, and the line reads `choose "early" up to 20.00%, "early" or "late" (worth the same) up to 50.00%, "late" above`. A tie that held the choice it began from and ends on it is no switch, two choices that touch at a point included.

Any other change into a tie is a switch to the choices tied there: `choose "stay" up to 10.00%, "go1" or "go2" (worth the same) above`. A tie that holds from 0 has no choice below it: its end is a switch from the choice the engine names in it, as before.

Within one step a decision's best choices are followed through at most twice as many changes as it has choices (each can come into the best and leave it), so a step can never hold the search. `before` and `after` stop at the decision's switches before and after, so two switches within a step do not give each other's choices. Each switch costs three roll-backs for its values, and each band folded 60 for its point. `tied_to` and `tied` are absent from the JSON when empty.
