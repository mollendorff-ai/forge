# Five questions people ask

Small models of five questions, two of them a second time with the choice declared (`decision:`), each the answer to a question people type into a search box, and each one where a single number is the wrong answer: the answer is a range, a chance, what a rival does, or a choice made in turn. They are the models of a trial of five pages on mollendorff.ai (roadmap M-QUESTION-PAGES-TRIAL), each page opening its model in [Forge Studio](https://forge.mollendorff.ai/). All figures are made up, and none of this is financial or legal advice.

| Model | The question | What Forge says |
| --- | --- | --- |
| [`job_offer.yaml`](job_offer.yaml) | Higher salary or stock options: which job offer pays more? | By the recruiter's story (a sale at 300 million) the options are worth 388,750 against 100,000 of salary given up. Simulated, they are worth 116,519 on average and nothing in 85 futures out of 100. |
| [`mortgage_or_tfsa.yaml`](mortgage_or_tfsa.yaml) | Pay down the mortgage or put the money in a TFSA? | 300 a month for ten years: at plan the TFSA ends 2,792.60 ahead. It is ahead in 59 futures out of 100, and more than 10,665 behind in one out of ten. |
| [`mortgage_or_tfsa_decision.yaml`](mortgage_or_tfsa_decision.yaml) | The same, with the choice declared: what is it worth to know the fund's return first? | 4,576.37 ahead on average for the TFSA, but the mortgage wins in 41 futures out of 100; knowing the return before choosing is worth about 2,960, the most a study could be worth. [The guide page](../../docs/guide/what-it-is-worth-to-find-out.md) reads it. |
| [`food_truck.yaml`](food_truck.yaml) | How many meals a day does a food truck need to break even? | 55.19 a day if the season goes to plan. But a truck that sells 55 makes money in only 28 seasons out of 100; 68.52 a day make nine seasons in ten profitable. |
| [`food_truck_decision.yaml`](food_truck_decision.yaml) | The same, with the choice declared: run the season or stay home, and what is worth finding out first? | Stay home: the season loses 3,295.38 on average. Knowing the street's demand first is worth about 678, the weather 0, since even the best weather leaves the season losing at the average demand. [The guide page](../../docs/guide/what-it-is-worth-to-find-out.md#several-uncertain-inputs) reads it. |
| [`price_cut.yaml`](price_cut.yaml) | A competitor cut prices: should I match? | Match when more than a quarter of the customers would leave (the cut over the margin, 2 / 8). Above a third a price war is certain, and costs each shop 2,000 a month. At the plan, 28 in 100 leaving, matching earns 240 a month more than holding, and the street has two equilibria. With the share unknown, matching pays in 66 futures out of 100. |
| [`settlement.yaml`](settlement.yaml) | Accept the settlement offer or go to court? | Take the 40,000: refusing is worth 33,800, though the trial alone is worth 48,000. Refusing is better only when the claim wins more than 65.4 times in 100. |

```bash
forge calculate examples/questions/job_offer.yaml --plan
forge simulate examples/questions/job_offer.yaml
forge simulate examples/questions/mortgage_or_tfsa.yaml
forge simulate examples/questions/mortgage_or_tfsa_decision.yaml
forge break-even examples/questions/food_truck.yaml --plan --output season.profit --vary meals_per_day --min 20 --max 150
forge simulate examples/questions/food_truck.yaml --seek "P(season.profit > 0) = 0.9" --vary meals_per_day --min 20 --max 150
forge simulate examples/questions/food_truck_decision.yaml
forge calculate examples/questions/price_cut.yaml --plan
forge game examples/questions/price_cut.yaml --plan
forge game examples/questions/price_cut.yaml --scenario fickle_customers --plan
forge simulate examples/questions/price_cut.yaml
forge decision-tree examples/questions/settlement.yaml -o settlement-result.yaml
forge decision-tree examples/questions/settlement.yaml --vary verdict.win
```

Each uncertain model has a plan, the figure a spreadsheet would hold, and `forge simulate` gives the range around it. `forge game --plan` plays the price cut's street with the share who leave at its plan figure, as Forge Studio's game card does. `forge decision-tree` prints the choice at each decision; the value of the branch not taken (33,800) is in the file `-o` writes, and on the tree's card in Studio. `--vary verdict.win` gives the chance at which a choice changes, 65.38% for the first choice of the settlement: ask Forge for it, not `forge goal-seek` on the tree written again as scalars, which has given 68%.

Every model opens in Studio from a link with the model after the `#`, and shows the figures above (checked 2026-11-28 in a Studio built from this commit, when `price_cut.yaml` held the share who leave as a plain 28 in 100; the job offer's link is 1,260 characters).

## How the figures are checked

Each model's figures are asserted in the tests of the command that runs it, against a calculation written outside Forge (the Python is in each test module's comment):

- **The job offer and the TFSA** (`src/cli/commands/simulate/iteration.rs`): every one of the 10,000 runs is worked out again from Forge's own draws. The options have any value in exactly 15 runs in 100 (the two larger sales, 0.12 + 0.03), and their exact mean is 116,812.50. The chance that the fund beats the mortgage is that of a normal return above the mortgage's yearly cost of 4.847%: 0.5912.
- **The food truck** (`src/cli/commands/probability_seek.rs`): the season's profit is linear in the meals a day, so each run has a break-even of its own; the figure for nine seasons in ten lies between the 4,500th and the 4,501st lowest of the 5,000.
- **The decisions** (`src/cli/commands/simulate/decision.rs`): the fund's return is worth the EVPI within three standard errors (an R copy of the model, with the `voi` package, gave 2,956.31). The food truck's demand is worth 682 by hand: given the demand, the profit is linear in the days out, whose mean is 110, and turns positive above 101.2% of the plan. Its weather is worth exactly 0: even 8 days lost leaves the season at −813 at the mean demand.
- **The price cut** (`src/cli/commands/game.rs`): the equilibria of every run are counted again from the share who leave, and the three chances are those of the PERT's beta distribution (SciPy): 0.6630, 0.2844 and 0.3787.
- **The settlement** (`src/cli/commands/prediction/decision_tree.rs`): the tree is rolled back by hand, and the choice changes between a chance of winning of 0.653 and 0.654 (85 / 130 is 0.6538).
