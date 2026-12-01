# What it is worth to find out

[Lesson 5](05-how-likely.md) asks how likely a good outcome is. This page asks a different question, one that comes before a choice: whether to put the money in the TFSA or pay down the mortgage, and, before deciding, what it is worth to know how the fund will do. A model that declares its choice (`decision:`, model format 5.7.0) gets from `forge simulate` the best option, what knowing everything first would be worth, and what knowing each uncertain input alone would be worth. That is the most a study, a survey or a wait can be worth paying for.

The model is [`examples/questions/mortgage_or_tfsa_decision.yaml`](../../examples/questions/mortgage_or_tfsa_decision.yaml): 300 a month for ten years, paid on a mortgage at 4.79% (a certain saving) or put in an index fund whose average yearly return is 6%, give or take 5 points (an uncertain one). All the figures are made up.

## Declaring the choice

Two sections turn the model into a choice. Both are at the end of the file:

```yaml
# examples/questions/mortgage_or_tfsa_decision.yaml, part of it
# 1 puts the 300 a month in the TFSA, 0 pays it on the mortgage
decide:
  in_tfsa: 1
  ahead:
    formula: "=in_tfsa * after.tfsa_ahead"
    notes: What the choice leaves you ahead of the mortgage, after ten years

decision:
  maximize: decide.ahead
  options:
    tfsa:
      description: Put the 300 a month in the index fund
      scalars: {}
    mortgage:
      description: Pay the 300 a month on the mortgage
      scalars:
        decide.in_tfsa: 0
```

- **`maximize:`** (or `minimize:`) names the one output the choice is judged by. Its mean is what the best option maximizes.
- **`options:`** are named, two to twenty of them. Each sets the inputs it changes in `scalars:`, and only plain values: an option is something you do, not something you learn. `scalars: {}` is the file as written.
- **A switch.** The model has to read the choice, so `decide.in_tfsa` is 1 for the TFSA and 0 for the mortgage, and `decide.ahead` is what the TFSA leaves you ahead of the mortgage, or 0 if you pay the mortgage.
- **`_forge_version: "5.7.0"`.** Before that format `decision:` is a group like any other; the file says which it is.

## Reading the report

```text
$ forge simulate examples/questions/mortgage_or_tfsa_decision.yaml
   Decision: maximize decide.ahead (10000 runs)
      Options (mean, and the share of runs it is best in):
         tfsa      4,576.37  best in 59.1% of runs
         mortgage  0.00  best in 40.9% of runs
      Best: tfsa, ahead of mortgage by about 4,580; the simulation tells the two apart
      Knowing every uncertain input before choosing (EVPI) is worth about 2,960; a study that costs more is not worth buying
      Knowing one input before choosing is worth, largest first:
         tfsa.yearly_return  about 2,960
```

Each option is calculated on every one of the simulation's draws, so the options are compared on the same futures.

- **The options.** The mean of each, and the share of the runs in which it is the best. The TFSA is ahead by 4,576.37 on average, but the mortgage is the better choice in 40.9% of the runs: the average is not the same as being right.
- **The best.** The option with the best mean. Forge also says whether the simulation can tell the best from the runner-up: when the difference is less than three standard errors, it says that it cannot, and that more runs would.
- **EVPI, the expected value of perfect information.** If you could know every uncertain input before choosing, you would pick the better option in each future. The gain over choosing now, 2,960, is the most any study could be worth. A survey that costs 5,000 is not worth buying.
- **An input's value.** What knowing that one input first is worth, largest first. Here there is one uncertain input, the fund's return, so knowing it is knowing everything, and its value is the EVPI. In a model with several, the largest says where to look first. A value Forge cannot tell from 0 is printed as 0.
- **"About".** These two figures are estimates, not the exact arithmetic of the other lines, so they are printed rounded. An input's value is estimated by choosing on half of a group of draws and scoring on the other half, which removes the optimism of choosing and scoring on the same draws.
- **Below 5,000 runs.** The values lean low, and the report says so under the figures. Run `forge simulate -n 10000` or more to firm them up.

## Check it yourself

`--draws` writes the draws, one row per draw: each uncertain input, then the objective under each option. The EVPI is the mean of the better of the two columns, less the mean of the best option's column. Any spreadsheet or script can check it; this is how `validation/r` checks Forge against R's `voi` package.

```text
$ forge simulate examples/questions/mortgage_or_tfsa_decision.yaml --draws draws.csv
   Decision: maximize decide.ahead (10000 runs)
```

The first line of `draws.csv` is `tfsa.yearly_return,decide.ahead[tfsa],decide.ahead[mortgage]`.

## Your turn

Run the same simulation with only 1,000 runs. What does the EVPI come to, and what does the report add?

<details>
<summary>The answer</summary>

```text
$ forge simulate examples/questions/mortgage_or_tfsa_decision.yaml -n 1000
      Knowing every uncertain input before choosing (EVPI) is worth about 2,960; a study that costs more is not worth buying
      With fewer than 5,000 runs the values lean low; more runs would firm them up
```

It barely changes here, `2,960`, because one input decides everything. The report adds the note that below 5,000 runs the values lean low.

</details>

The command line reference has [`forge simulate`](../cli/README.md). The design is [ADR-083](../architecture/ADR-083-WHAT-IT-IS-WORTH-TO-FIND-OUT.md).
