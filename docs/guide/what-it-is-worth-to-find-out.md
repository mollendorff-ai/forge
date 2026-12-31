# What it is worth to find out

[Lesson 5](05-how-likely.md) asks how likely a good outcome is. This page asks a different question, one that comes before a choice: whether to put the money in the TFSA or pay down the mortgage, and, before deciding, what it is worth to know how the fund will do. A model that declares its choice (`decision:`, model format 5.7.0) gets from `forge simulate` the best option, what knowing everything first would be worth, and what knowing each uncertain input alone would be worth. That is the most a study, a survey or a wait can be worth paying for.

The model is [`examples/questions/mortgage_or_tfsa_decision.yaml`](../../examples/questions/mortgage_or_tfsa_decision.yaml): 300 a month for ten years, paid on a mortgage at 4.79% (a certain saving) or put in an index fund whose average yearly return is 6%, give or take 5 points (an uncertain one). All the figures are made up.

[This link opens it in Forge Studio](https://forge.mollendorff.ai/#name=mortgage_or_tfsa_decision.yaml&gzip=H4sIAAAAAAACA41WXW_cNhB8169YnGHU18qy7pqzYaFNYQTIW4qiDdqHIhV4Eu-OiEReRcqyWuS_Z5aU5PtwmhpIYEnL2dnZ4a7zjWm2Mn-UjVVGZzRbJXdJOosu6BfRU2k6TW4nqTaN24qtJNPQvnXDOy17UpoEvX_720NMnXI7_6XYGVVIKmVRiUaWGdC6nXCkLClHHbAQZ-ijNp2P37S6_MZSI13baFpLcPIgxiq9_Qmnf201J-JY-STqfSUtbUxVyoaxiXwRZFXdVsJJ-ruV1qEcezPyzk2Tu40VOTgprjTpRV1FFzj9fZqiAhQDUsAhJzX1UjQ2JhRIHWTgt0ht8F-TQBhV4tORLsC54ufKCE1mM72fCPh8Mb1K7u4vqTD13qBmWZLrWCnhM8YkLIDeCC1KBZyNekJEg4osQcd5zOpZ8YhHpZ1sUKRnXMjGCaXBDJ3hfrBYpXwCFit72CIAIJEG3qi2NmtT9r4XNqPby4ELoV37Smhw0iWADBzyLA2nAI-GHWFNLTsIgyoaLgq6CBfTVj16tzjxUdKK9gaUbQKkB08F7d6Csy8MHOAowcUiGQjsAImAyXRTtTAQYgEC6drCyTJGem4EQPw3hhmdUptSVgk9VBWU3LZNUJFqUUpq90kUBZtmEdFeNrl3QMZ2wAtfZUaLNIpGFhwntG5FlXNLMkqT9NXdPYWfC_TOtjV31IB_VcLxMvAA9xpqa9nZiAPfh7vjdlXvm-sFmzxhGYCPWVmr65DQh-HscCrkjygYnz2Pe_vj1YK-OyRIN7Sc01-E9zd0O6drWsyGygBRGOv-N8RyPEzUauUQehme0AwJmbiiwU7jdaa6Rb_Wkq0QHBVFfAGzSYLh0o82CrxGmGA3L95guWfqISSQfxRVG1px-wK9g9LevUl-xpOorjg25hOr-exQ0wPUU0mOEk-aLpaDqJHYOJ5EA5g9AwlGS8LV-RYHOfEeYyRX-kvBkyVxIMAGtsM8q0yHgHV_dvzt71fTzDn0SzygxHR9mmF-1Mw_2I3HM7_D1cHIRbO40IMxgEnH47PmeT3MUED5Qeun_Evs-GtyrPrXuHlAsZOiPAN8zoVenKkz4-uL4ZEXaKDhwwoFCL8b-Han_rJbiR1Fy3TJHrK8XrB2MsIqUTrf9eBStGu-f6Z1WH5Df69hvkaJdQX_eV2SZ5pRGAp8UmqnKtb1z0Ua0wr_7tMPw3e3w1DiYcGfZ68pncU0-4GuV-DFv74OFGcf_iuhL_6rCTEzF7y5rW_t4c4bpmXYDyls2fstfbrgeHGWfupAFH-TacET8cWuDCGw7qkyL1tt-IOhkn659aYNuOyvQxLxqQGjaNzn_vaJJ1WrfyBPIJuMvTD70HGfe5xC_FNKWzTKf8389vyCOH6d-ok1HLSFqPyG-PeTf3O4JM6B8SfEKfCpvMewwyONhUySp9FnpciwqLEJAAA), with nothing to install: the model travels after the `#`, which the browser never sends anywhere. On Analyze, the simulate card shows the same decision as the report below; choose 10,000 runs to match it.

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
- **An input's value.** What knowing that one input first is worth, largest first. Here there is one uncertain input, the fund's return, so knowing it is knowing everything, and its value is the EVPI. In a model with several, the largest says where to look first ([the next section](#several-uncertain-inputs)). A value Forge cannot tell from 0 is printed as 0.
- **"About".** These two figures are estimates, not the exact arithmetic of the other lines, so they are printed rounded. An input's value is estimated by choosing on half of a group of draws and scoring on the other half, which removes the optimism of choosing and scoring on the same draws.
- **Below 5,000 runs.** The values lean low, and the report says so under the figures. Run `forge simulate -n 10000` or more to firm them up.

## Several uncertain inputs

The food truck of [`examples/questions/food_truck.yaml`](../../examples/questions/food_truck.yaml) sells 55 meals a day by its plan, and its season has two uncertain inputs: the days lost to rain and breakdowns, and what the street buys against the plan. [`examples/questions/food_truck_decision.yaml`](../../examples/questions/food_truck_decision.yaml) is the same truck with the choice declared, run the season or stay home, in the same two sections as the mortgage's. [It opens in Studio too](https://forge.mollendorff.ai/#name=food_truck_decision.yaml&gzip=H4sIAAAAAAACA3VV247bNhB911cMvA_ZbBVV3q5zEdAGQdq3FAjSBfpQBAItjS3CkuiQlDdO0H_PGVLybTfGGmveDs-cOTMsV8auudyxddr0Bc0W2assnyVXdN8wrYypyduh2pBZhVEZRtledW1KD9o35LGvaoyumGquWmW5LsgOvSwAxrFypiflabGgjlXrSFGt9ikZS86rPTWm47f0rq9pyWAT0IzT_RoXNLpqSDvgPBiLy1a6r7FCZvD4bZ1Pw_0PrPDPCqQMnbfM_pkDoU719Vsc_wRCOnAi_qq6bcsO8bQ12wKrREEGcrobWuWZvgzsPARxvx6DLhGeFpVC9MnVqJFTHUeN0kOwiGWl14PFJcpd6lbQ7Usw5o1LsWsnIkEPkUUm0zhojfPkDVmlI54ao0II0NJxCyERhJNxjGvbqh5YnUhoVp77uCTjjP6B0iKciE0VwB31xjcyJeisbH-Yyehdi_iOIQCwUzXTsM2SJARSJBSTWW7ZlmBcSHqnD7IlJEOeQ6oC3ZSW-yNRoq2FZwqa3yUUJRIoAS3oLnuTH7DACJ7S3IOzcN2qaqPWmMW5Stm6XDGXFlkrKM_y25eYFglLuaYXM85_y2Urgp7YliCFNCzy8QpFDbdYQ0IGbsMtgaj2VYOjMa1lkE2yl-dHdrIvSPJM8qEcpyDsBqv6Cj-B2Wnvoks3Asd9kox2FRGv6E9J9wEllIQDRBFSn4La0rLa1OYhDCrBbVtGynZQZIpV7CJwRDvVDqLq6zCCrcXRqOvf_36fffzr0_316xSLKd3lz2dJEj0Vifz7RM5IrcFCrDjmrZD52nTBVunoM_GhMAnVdk7jCRb3Vqt-jbG9zrNXOejgL5svAp-gdDGFJWm6RIiFdJphejE1gOwgxmwy6KPzEzDdRMWzMx9jNmqSxWgCjrKw29GeTzMKdsbx6zn4xKkzdz4_TJ-ZfTZa0_0E9tR79MsEfOFlXDuFNQuVZVb6sXKx-95cxgNeAR3yd6b3XIJ2a-S09gzm0gZR3jB9KAWpqNtYZk4aKQqxIDRNIDZ7YFbDkrEGKtthiuoF_ICsL1suxmLKIscklpEcg5s1jFTQf3N4YoHvm_zzuO4b9KEG7VqWZ39QPvucoEHN5Z2JxRNRU8rHApI-l0jDrlkoYF8040-kkffq5pzaLOxBSxROoTZOXrrYLw2ezZPbk2R6IUJ7VF91p78h4kjjGLHZRk3DBcJsjLJmV1kdFovwYB2hH7-f4xlXKRQSGH7_P8xI9KUE_yToB1Y7Pmk2W2U3XF9AJVMbH3kH7fLkBxPrHkgqCAAA).

```text
$ forge simulate examples/questions/food_truck_decision.yaml
   Decision: maximize decide.profit (5000 runs)
      Options (mean, and the share of runs it is best in):
         run        -3,295.38  best in 28.2% of runs
         stay_home  0.00  best in 71.8% of runs
      Best: stay_home, ahead of run by about 3,300; the simulation tells the two apart
      Knowing every uncertain input before choosing (EVPI) is worth about 747; a study that costs more is not worth buying
      Knowing one input before choosing is worth, largest first:
         street.demand      about 678
         weather.days_lost  0
```

- **Stay home, as things stand.** The season loses 3,295.38 on average, though it makes money in 28.2% of the runs.
- **The demand first.** Knowing what the street will buy is worth about 678: a few days of trial pitches that cost less are worth doing before signing the lease. The season pays only when the street buys more than about 101% of the plan, and the demand alone says when that is.
- **The weather is worth 0.** It moves the profit, but even the best season of the range, 8 days lost, loses money at the street's average demand. Knowing the weather alone never changes the choice, so it is worth nothing to know, however much it moves the result. That 0 is a finding, not a doubt: an input whose value the runs cannot tell from 0 is not printed as 0 but as the most it may be worth, `under about 512, which 5,000 runs cannot tell from 0`, so more runs can firm it up.
- **The EVPI is more than the demand's value.** Knowing both together is worth about 747, a little more than the demand alone: once the demand is known, the weather can still tip a season that is close.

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

It barely changes here, `2,960`, because one input decides everything. The report adds the note that below 5,000 runs the values lean low, and an input too small to tell from 0 at that count is shown as `under about` its largest possible worth, never as 0.

</details>

The command line reference has [`forge simulate`](../cli/README.md). The design is [ADR-083](../architecture/ADR-083-WHAT-IT-IS-WORTH-TO-FIND-OUT.md).
