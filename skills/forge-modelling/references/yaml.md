# Forge's YAML, one kind of model at a time

Read this when you write a model. Each kind of question has a short model below that `forge` calculates as shown, and the command that answers it. Copy the closest one and change it; do not guess at the format. Every model here is run by Forge's own tests, so each one is right for the Forge of the same release.

The rules every model keeps (step 2 of the skill):

- `_forge_version` is the model's format, not Forge's version. Each model below names the lowest format it needs; a later one works too.
- In a group of scalars a formula is `{formula: "=..."}`; an input is a plain number.
- In a table every column has the same length, and a column formula is a bare `"=..."` calculated row by row.
- Write full names, `group.name`. A scalar reduces a column by naming its table: `=SUM(months.cash)`.

With the MCP tools, each command below is the tool of the same name (`forge decision-tree` is `forge_decision_tree`) with `file_path`, or `content` holding the YAML. Before a first model, `forge schema --summary` (`forge_schema` with `summary: true`) gives a format's sections and keys in about 2 KB; without it, the full JSON Schema. Before a game, `forge schema --summary games` (`section: "games"`) gives that section's keys and theirs, a tournament's and `dynamics` among them, or start from `forge templates`. `forge_functions` gives the 206 functions.

## Every part of the question

Find each of these in the question before you choose a row of the table below. A question often has two of them, and each one left out gives a wrong answer, not a shorter one:

- **An input given as a range or as chances** ("between 10% and 50%, most likely 28%", "worth nothing 60% of the time"): an `MC.` distribution and `forge simulate`. Never its likely value held fixed, nor a run at its low, its likely and its high value. Answer with the plan and how often it comes out well ("in 66 futures of 100").
- **A rival who answers your move** (match a price cut, or start a price war): `forge game` too, with both sides' payoffs. A model of your side alone assumes the rival does nothing.
- **A choice, then chance, then another choice** (refuse, perhaps a better offer, then trial): `forge decision-tree`, and `--vary node.branch` for the chance at which the choice changes, rather than scalars and `MAX`.
- **How many to break even, with uncertain inputs**: `forge break-even` at the plan, then `forge simulate --seek` for the level that comes out well nine times in ten.

## Which model for which question

| The question | Write | Run | `forge examples` | A full example, on GitHub |
| --- | --- | --- | --- | --- |
| How much, what is left, which pays more at plan | [Scalars and a table](#scalars-and-a-table) | `forge calculate` | `starter` | [starter](https://github.com/mollendorff-ai/forge/blob/main/examples/starter.yaml) |
| Month by month, a balance carried forward | [A period column](#month-by-month) | `forge calculate` | none | [monthly_plan.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/periods/monthly_plan.yaml) |
| How many to break even, what it takes to reach a target | [Any model](#break-even-and-a-target) | `forge break-even`, `forge goal-seek` | `breakeven` | [food_truck.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/questions/food_truck.yaml) |
| How likely, what range, the plan against the average | [Uncertain inputs](#how-likely) | `forge simulate` | `monte-carlo` | [mortgage_or_tfsa.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/questions/mortgage_or_tfsa.yaml), [job_offer.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/questions/job_offer.yaml) |
| A few named futures, each with its odds | [Scenarios](#a-few-futures) | `forge scenarios` | `scenarios` | [scenarios.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/scenarios.yaml) |
| Accept or refuse, choices made in turn | [A decision tree](#choices-made-in-turn) | `forge decision-tree` | `decision-tree` | [settlement.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/questions/settlement.yaml) |
| What a test, survey or pilot that can be wrong is worth | [A test in the tree](#a-test-that-can-be-wrong) | `forge decision-tree` | `decision-tree` | none |
| Which option, when the inputs are uncertain, and what knowing for certain is worth (the most any test could be worth) | [A decision](#which-option) | `forge simulate` | none | [mortgage_or_tfsa_decision.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/questions/mortgage_or_tfsa_decision.yaml) |
| What a rival does in reply | [A game](#a-rivals-reply) | `forge game` | `chicken` | [price_cut.yaml](https://github.com/mollendorff-ai/forge/blob/main/examples/questions/price_cut.yaml) |

`forge examples <name>` (with the MCP tools, `forge_examples` with `name`) prints the example named in the fourth column, and only those: a file of the last column, such as `settlement.yaml`, is not a name it knows. After `install.sh --examples` those files are in `forge-examples/` (`forge-examples/questions/settlement.yaml`).

## Scalars and a table

Step 2 of the skill: a group of scalars (`inputs`, `year`) and a table (`products`), format 5.1.0.

## Month by month

A period column gives the rows (format 5.2.0), and `PREV(column, first)` reads the row above, with `first` for the first row.

```yaml
# cash.yaml
_forge_version: "5.2.0"

inputs:
  opening_cash: 5000
  monthly_rent: 1200

months:
  month: {start: 2027-01, count: 6, unit: month}
  takings: [900, 1100, 1300, 1500, 1700, 1900]
  net: "=takings - inputs.monthly_rent"
  cash: "=PREV(cash, inputs.opening_cash) + net"

half_year:
  lowest_cash: {formula: "=MIN(months.cash)"}
```

```text
$ forge calculate cash.yaml --dry-run
      cash = [4700, 4600, 4700, 5000, 5500, 6200]
      half_year.lowest_cash = 4600
```

The unit is `day`, `week`, `month`, `quarter` or `year`. A column of numbers has one value for each period.

## Break-even and a target

No section: the model is any model, and the command names the result and the input to move.

```yaml
# launch.yaml
_forge_version: "5.1.0"

inputs:
  price: 25
  units: 1000
  fixed_costs: 20000

year:
  profit: {formula: "=inputs.units * inputs.price - inputs.fixed_costs"}

scenarios:
  slow:
    probability: 0.3
    scalars: {inputs.units: 600}
  plan:
    probability: 0.5
    scalars: {}
  fast:
    probability: 0.2
    scalars: {inputs.units: 1500}
```

```text
$ forge break-even launch.yaml --output year.profit --vary inputs.units --min 0 --max 5000
   inputs.units = 800.00 (800.000000745058) → year.profit = 0.000019
```

`forge goal-seek` finds the input that gives a target other than zero (`forge goal-seek --help`). On a model with uncertain inputs, add `--plan` to seek at the plan.

## A few futures

`scenarios:` (format 5.1.0) names each future, its probability and the inputs it changes, as `launch.yaml` above does. The probabilities add up to 1.

```text
$ forge scenarios launch.yaml
   slow (p=30%):
      year.profit: -5,000.00
   Expected Values (probability-weighted):
      year.profit: 4,500.00   (range -5,000.00 to 17,500.00, P(>0) = 70%)
```

## How likely

An uncertain input is a formula of an `MC.` distribution, with its plan figure as `value:`, and `monte_carlo:` names the results to report (format 5.1.0).

```yaml
# risk.yaml
_forge_version: "5.1.0"

inputs:
  units: {formula: "=MC.Triangular(800, 1000, 1300)", value: 1000}
  price: 25
  fixed_costs: 24000

year:
  profit: {formula: "=inputs.units * inputs.price - inputs.fixed_costs"}

monte_carlo:
  iterations: 10000
  seed: 42
  outputs:
    - variable: year.profit
      percentiles: [10, 50, 90]
      threshold: "> 0"
```

```text
$ forge simulate risk.yaml
         Mean:      1,833.33
         At plan:   1,000.00  (each uncertain input at its plan value)
         P(year.profit > 0) = 74.40%
```

The distributions: `MC.Normal(mean, sd)`, `MC.Triangular(min, mode, max)`, `MC.Uniform(min, max)`, `MC.PERT(min, mode, max)`, `MC.Exponential(mean)` (the mean, not R's rate: `rexp(n, 0.1)` is `MC.Exponential(10)`), `MC.Lognormal(mean, sd)` (the value's own mean and sd, not its logarithm's as in R's `rlnorm` and Excel's `LOGNORM.INV`: `rlnorm(n, 4.6, 0.47)` is `MC.Lognormal(111.1, 55.24)`, the mean `EXP(μ + σ^2/2)` and that times `SQRT(EXP(σ^2) - 1)`) and `MC.Discrete({0, 50, 300}, {0.6, 0.3, 0.1})`, the values and then their chances, each list in braces as an Excel array is, not in square brackets (`forge functions` has the rest). Report the plan and the mean both: they differ. `forge calculate` refuses such a model; `forge calculate --plan` calculates it at its plan.

## Choices made in turn

A `decision_tree:` (format 5.1.0) has a `root` and `nodes`, each a `decision` or a `chance`. A branch ends in a `value:` or goes on with `next:`; a `cost:` is paid on the way. The branches of a chance node have probabilities that add up to 1. Every choice the question offers is a `decision` node, the later ones too: a later offer that may be refused is not a `value:`.

```yaml
# offer.yaml
_forge_version: "5.1.0"

decision_tree:
  name: Settle or go to court
  root:
    type: decision
    name: The offer
    branches:
      accept:
        value: 40000
      refuse:
        cost: 10000
        next: their_move
  nodes:
    their_move:
      type: chance
      name: What they do next
      branches:
        offer_more:
          probability: 0.4
          next: second_offer
        go_to_trial:
          probability: 0.6
          next: verdict
    second_offer:
      type: decision
      name: Their offer of 45,000
      branches:
        accept:
          value: 45000
        refuse:
          next: verdict
    verdict:
      type: chance
      name: The trial
      branches:
        win:
          probability: 0.6
          value: 80000
        lose:
          probability: 0.4
          value: 0
```

```text
$ forge decision-tree offer.yaml --vary verdict.win
      At "root": choose "accept"
         accept $40,000.00  ← chosen
         refuse $38,000.00
      At "second_offer": choose "refuse"
         refuse $48,000.00  ← chosen
         accept $45,000.00
      At "second_offer": choose "accept" up to 56.25%, "refuse" above; worth $45,000.00 at 56.25%
         at 56.15%: "accept" $45,000.00, "refuse" $44,920.00
         at 56.35%: "accept" $45,000.00, "refuse" $45,080.00
      At "root": choose "accept" up to 62.50%, "refuse" above; worth $40,000.00 at 62.50%
         at 62.40%: "accept" $40,000.00, "refuse" $39,920.00
         at 62.60%: "accept" $40,000.00, "refuse" $40,080.00
```

Each switch ends with what the choices are worth where they meet, and the two lines under it give each choice a step either side: here refusing gains $80 on accepting for each 0.1 point of chance past 62.50%, so a chance a little off the switch puts little at stake. Two choices worth the same over a range share it, as in `choose "early" up to 20.00%, "early" or "late" (worth the same) up to 50.00%, "late" above`: in between either is right. Both need Forge 10.0.0-rc.46 or later. Forge rolls each choice back at every node: above 56.25% the later offer is refused too, so refusing the first pays above 62.50%, where a tree that always takes the later offer says 66.67%. For the chance at which a choice changes, use `--vary node.branch` on the tree, not a copy of the tree in scalars. The node's other branches share what is left, so here `lose` is 1 − `win`, and the figures `--vary` prints need no correction.

### A test that can be wrong

A test, survey or pilot that can be wrong is a chance node of the tree: its results (good, bad) are its branches, each followed by a decision, and the market after each result is a chance node with the chance as it stands after that result. Those chances come from the test's accuracy by Bayes' rule, never the accuracy itself: with a chance `p` of success, a test that says so `a` of the time when it is true and says no `b` of the time when it is false gives a good result with probability `p·a + (1−p)·(1−b)`, after which success has the chance `p·a / (p·a + (1−p)·(1−b))`; after a bad result, `p·(1−a) / (p·(1−a) + (1−p)·b)`.

The test is worth the value of its branch with the test's `cost:` set to 0, less the best branch without the test: the most worth paying for it. It is not what knowing for certain is worth: that, the same tree with a test that is never wrong (`a` and `b` of 1), or a `decision:`'s value of information, is the most any test could be worth, and a test that can be wrong is worth less.

Asked what a test is worth at most, answer with that difference, the first figure of the answer: it is already the most worth paying, so its cost is not taken off it (that gives what testing gains at its price, a second figure), and the cost is then set against it. The value of a test that is never wrong is a ceiling for any test: say it after, if at all, never as the answer. Do not work out the tree of a test that is never wrong unless the user asks for it: the question is about this test.

The answer's first line has this shape, with the figures of the tree: "The test is worth at most 600,000: 1,100,000 with it free, less 500,000 without it. It costs 200,000, so testing gains 400,000." Never begin it with the value of knowing for certain.

## Which option

A `decision:` (format 5.7.0) names the result to `maximize:` or `minimize:` and two to twenty `options:`, each setting inputs in `scalars:` (`{}` keeps the model as it is). With uncertain inputs, `forge simulate` gives each option's mean, the best, and what it is worth to know each input before choosing.

```yaml
# choose.yaml
_forge_version: "5.7.0"

inputs:
  demand: {formula: "=MC.Normal(1000, 300)", value: 1000}
  build_big: 0

year:
  capacity: {formula: "=IF(inputs.build_big = 1, 1500, 900)"}
  fixed_costs: {formula: "=IF(inputs.build_big = 1, 18000, 9000)"}
  sold: {formula: "=MIN(inputs.demand, year.capacity)"}
  profit: {formula: "=year.sold * 20 - year.fixed_costs"}

monte_carlo:
  iterations: 10000
  seed: 42
  outputs:
    - variable: year.profit
      percentiles: [10, 50, 90]

decision:
  maximize: year.profit
  options:
    small:
      scalars: {}
    big:
      scalars: {inputs.build_big: 1}
```

```text
$ forge simulate choose.yaml
         small  7,474.62  best in 87.8% of runs
         big    1,881.08  best in 12.2% of runs
         inputs.demand  about 234
```

## A rival's reply

Start from a template rather than an example's file: `forge templates` lists the four kinds (`game_of_two`, `game_of_many`, `tournament`, `dynamics`), and `forge edit model.yaml --insert game_of_two=duel` writes a valid one into your model, named `duel`, to change. `forge examples` has the closest of each kind: `chicken` (two players, once), `public-goods` (many players), `axelrod` (a tournament), `hawk-dove` (a population).

A game (format 5.5.0) is a payoff table under `games:`: the players, their strategies, and for each strategy of the row's player its payoff against each of the other's. With `symmetric: true` both players have the same table.

```yaml
# rivals.yaml
_forge_version: "5.5.0"

games:
  price_war:
    players: [us, them]
    strategies: [hold, cut]
    symmetric: true
    payoffs:
      hold: {hold: 10, cut: 2}
      cut: {hold: 12, cut: 4}
```

```text
$ forge game rivals.yaml
      us: hold is dominated by cut
   1 equilibrium:
         us: cut (payoff 4.00)
```

A payoff may be a formula of the model's inputs (`=3 - c`). A population's `dynamics:` refuses a payoff at or below minus its `baseline` (0 if not given), since a share cannot fall below 0: when a payoff can be negative (a loss), give `baseline:` above minus the least payoff, as the error says ("a baseline above 2 is enough").

### A rival's reply that rests on a range

A game takes fixed payoffs: `forge game` refuses an `MC.` input. Do not hold the range at its likely value and stop there. Keep the uncertain input with its plan as `value:`, write each payoff as a formula of it, and write the difference that decides each reply (what cutting adds, against holding). Then three commands: the game at plan, the figure at which the best reply changes, and the chance it is passed.

```yaml
# rivals_range.yaml
_forge_version: "5.5.0"

market:
  customers: 1000
  margin: 10
  margin_after_cut: 8
  switchers: {formula: "=MC.Triangular(100, 300, 500)", value: 300}

month:
  both_hold: {formula: "=market.customers * market.margin"}
  cut_alone: {formula: "=(market.customers + market.switchers) * market.margin_after_cut"}
  held_alone: {formula: "=(market.customers - market.switchers) * market.margin"}
  both_cut: {formula: "=market.customers * market.margin_after_cut"}
  cut_pays_alone: {formula: "=month.cut_alone - month.both_hold"}
  cut_pays_answering: {formula: "=month.both_cut - month.held_alone"}

games:
  price_war:
    players: [us, them]
    strategies: [hold, cut]
    symmetric: true
    payoffs:
      hold: {hold: =month.both_hold, cut: =month.held_alone}
      cut: {hold: =month.cut_alone, cut: =month.both_cut}

monte_carlo:
  iterations: 10000
  seed: 7
  outputs:
    - variable: month.cut_pays_alone
      thresholds: ["> 0"]
    - variable: month.cut_pays_answering
      thresholds: ["> 0"]
```

```text
$ forge game rivals_range.yaml --plan
      us: hold is dominated by cut
         us: cut (payoff 8,000.00)
```

```text
$ forge break-even rivals_range.yaml --output-var month.cut_pays_alone --vary market.switchers --plan
   market.switchers = 250.00 (250.000000369269) → month.cut_pays_alone = 0.000003
```

```text
$ forge simulate rivals_range.yaml
         P(month.cut_pays_alone > 0) = 71.88%
         P(month.cut_pays_answering > 0) = 87.50%
```

The answer has all three: at plan both cut and each makes 8,000 where both holding gives 10,000; cutting first pays when more than 250 customers switch, in 72 futures of 100; answering a cut pays in 88. Over MCP the same is `forge_game` and `forge_break_even` with `plan: true`, and `forge_simulate`.

### A rival who answers next month

When the rival's answer comes in the next round, and the rivalry may end after any round, one month's game is not the whole question: play it as a tournament that goes on (`continuation:`, the chance the match goes on after a round). Write the month's game as above, then a tournament of it with the rival's built-in strategy (`tit_for_tat` answers last round's move) and each plan of yours as a strategy (`always_cooperate` holds for good, `always_defect` cuts for good: the first strategy of the game is the one `cooperate` plays). Read `continuation:` from an input, so that `forge break-even` can move it. Do not work the repeated play out as a series of your own: the tournament plays it.

The answer is the row of each plan against the rival, `match.<yours>.<rival>`, a payoff per round, compared. It is not the ranking, which also plays each strategy against itself and ranks strategies you are not choosing between: here `rival` ranks first and `cut` last, while cutting for good beats holding against the rival below a chance of 1/6.

```yaml
# rival_next_month.yaml
_forge_version: "5.5.0"

market:
  customers: 1000
  margin: 10
  margin_after_cut: 8
  switchers: 300
  stay: 0.8

month:
  both_hold: {formula: "=market.customers * market.margin"}
  cut_alone: {formula: "=(market.customers + market.switchers) * market.margin_after_cut"}
  held_alone: {formula: "=(market.customers - market.switchers) * market.margin"}
  both_cut: {formula: "=market.customers * market.margin_after_cut"}
  cut_for_good_gain: {formula: "=next_month.match.cut.rival - next_month.match.hold.rival"}

games:
  price_war:
    players: [us, them]
    strategies: [hold, cut]
    symmetric: true
    payoffs:
      hold: {hold: =month.both_hold, cut: =month.held_alone}
      cut: {hold: =month.cut_alone, cut: =month.both_cut}

  next_month:
    tournament:
      round: price_war
      players:
        hold: always_cooperate
        cut: always_defect
        rival: tit_for_tat
      continuation: =market.stay
```

```text
$ forge game rival_next_month.yaml
next_month: a tournament of price_war
   goes on after each round with chance 0.80, self-play
   Ranking (payoff per round; share of moves that cooperate):
       1. rival  9266.667  cooperates 0.733  (tit_for_tat)
       2. hold   9000.000  cooperates 1.000  (always_cooperate)
       3. cut    8960.000  cooperates 0.000  (always_defect)
   Each row's payoff per round against each column:
              hold    cut  rival
      hold  10000.000 7000.000 10000.000
      cut   10400.000 8000.000 8480.000
      rival 10000.000 7800.000 10000.000
   Collectively stable (no player does better against it than it does against itself): cut, rival
```

```text
$ forge break-even rival_next_month.yaml --output-var month.cut_for_good_gain --vary market.stay --min 0 --max 0.99
   market.stay = 0.1667 (0.166666658520699) → month.cut_for_good_gain = 0.00002
```

The answer: against a rival who answers next month, holding earns 10,000 a month (`match.hold.rival`) and cutting for good 8,480 (`match.cut.rival`: 10,400 the first month, then 8,000, which averages 0.2 x 10,400 + 0.8 x 8,000 at a chance of 0.8 that the match goes on). Cutting pays only when the match is likely to end soon: below a chance of 1/6 (0.1667) that it goes on. `forge break-even` needs `--min 0 --max 0.99`, since a continuation is a chance from 0 to 0.9999. Over MCP the same is `forge_game` and `forge_break_even` with `min` and `max`.
