# What Forge finds surprising

A model's answer is the plan: `forge calculate` prints what each result is when every input is where you put it. The plan can sit next to a cliff, or be nothing like what the uncertain inputs average to, and no line of its output says so. `forge insights` asks those questions of a model for you, and lists what it finds, each finding with the command that shows its figures ([ADR-082](../architecture/ADR-082-FORGE-SAYS-WHAT-IS-SURPRISING.md)). It writes nothing to the model.

The commands run on the bagel shop of [lesson 1](01-first-ten-minutes.md), in [`examples/bagel/`](../../examples/bagel/), from the folder that holds `examples/`.

## The plan is within a hair of break-even

```text
$ forge insights examples/bagel/bagel.yaml
   1. Near break-even
      year.profit is 786.32 at plan and reaches 0 when any of the 15 inputs it reads moves by 10% or less from its plan figure; nearest, assumptions.price_per_dozen at 15.97 against 16 (0.21% away).
      forge break-even examples/bagel/bagel.yaml --output-var year.profit --vary assumptions.price_per_dozen --min 14.4 --max 16
   Checked 15 inputs and 1 output: 698 calculations and 0 simulated runs.
```

Forge moved each of the 15 inputs the year's profit reads, one at a time, and found the price at which the profit reaches 0: 15.97, against the plan's 16. The finding's last line is a command, and it is [lesson 4](04-what-if.md#break-even-the-input-that-makes-a-result-zero)'s, so run it and it gives the same figure:

```text
$ forge break-even examples/bagel/bagel.yaml --output-var year.profit --vary assumptions.price_per_dozen --min 14.4 --max 16
   assumptions.price_per_dozen = 15.97 (15.966607940197) → year.profit = 0.000097
```

## The mean is not the plan

The same shop with its flour, wages, demand and staff hours uncertain is `bagel_simulate.yaml`. Its plan is the same, and its insights are two more:

```text
$ forge insights examples/bagel/bagel_simulate.yaml
   2. The mean is not the plan
      year.profit averages -15,925.94 over 5000 runs against 786.32 at plan, 16,712.26 below it (31 standard errors); the uncertain inputs whose mean is not their plan figure: @costs.ingredients.flour_per_kg 1.30 against 1.15; @costs.labour.wage_per_hour 19 against 18.50; assumptions.staff_hours_per_day 32.67 against 32.
      forge simulate examples/bagel/bagel_simulate.yaml --output-var year.profit
```

A plan of 786.32 profit and a mean of -15,925.94: the average year loses money. [Lesson 5](05-how-likely.md) says why, inputs whose mean is not their plan figure (flour, wages and staff hours all average above it), and the command in the finding prints both figures:

```text
$ forge simulate examples/bagel/bagel_simulate.yaml --output-var year.profit
         Mean:      -15,925.94
         At plan:   786.32  (each uncertain input at its plan value)
```

## They would all rather leave it together

```text
$ forge insights examples/bagel/price_war.yaml
   1. A game's equilibrium
      In price_war the only equilibrium, both cut (19,188.94 each), and every player gets more where both hold (21,489.38 each): they would all rather leave it together.
      forge game examples/bagel/price_war.yaml --game price_war -o price_war.json
```

This is the price war of [lesson 6](06-what-will-they-do.md): each shop cuts whatever the other does, and each earns 19,188.94 where holding would have paid 21,489.38. Its command prints the equilibrium:

```text
$ forge game examples/bagel/price_war.yaml --game price_war
         lune: cut (payoff 19,188.94)
         rival: cut (payoff 19,188.94)
```

## A folder, and what it did not check

Given a folder, `forge insights examples/bagel` runs each model in it that no other file includes, and says `No finding.` for a model with none: `bagel_mini.yaml`'s month has nothing surprising. A finding that is not there is not a promise: each model ends with what was checked (`Checked 15 inputs and 1 output`) and what was not, such as a column of a table, whose rows are not checked one by one.

An AI asked to calculate a model reports the plan and stops, and the plan is what this page shows can mislead. `forge_insights` is the same check for an agent over [MCP](../MCP.md), and Studio's Analyze view has it as a card. [Forge with an AI](ai.md) says what to put in an agent's rules so it runs it.

Next: [the guide's index](README.md).
