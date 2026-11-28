# ADR-083: What It Is Worth to Find Out: the Best Choice under Uncertainty, and the Value of Knowing Each Input First

**Status:** Proposed (2026-11-28); nothing built
**Date:** 2026-11-28
**Decided by:** to be decided by the maintainer. The design and the study of the estimators are Claude's, in a session configured for Opus 5.5
**For:** roadmap F-VALUE-OF-INFORMATION. It builds on ADR-047 (one core function under every surface), ADR-076 and its addendum (a plan and its uncertainty in one file) and ADR-081 (every tool over REST), and changes none of their decisions

---

## Context

Every uncertain model ends with "it depends". `forge simulate` gives each output's spread and its drivers, but it does not say which uncertainty is worth paying to settle before deciding.

Here is an example: a sauna's owners must choose whether to close in summer. The choice turned on the winter (`winter_lift` drove profit at +0.85) and hardly on member growth (+0.06). So a winter survey might be worth paying for, and a study of membership would not. A driver's rank correlation does not show this: it says how much an input moves an output, not whether knowing the input would change the choice. An input can drive profit hard and still be worth nothing to know, because the same option is best whatever its value.

The measures that answer the question are standard in decision analysis and health economics:

- **The expected value of perfect information (EVPI)** is what knowing every uncertain input before choosing would add, on average, to the value of the best choice.
- **The expected value of partial perfect information (EVPPI)** is the same for one input alone. It is the most a study that settled that input could be worth.

An input's EVPPI is never more than the EVPI. It is 0 when knowing the input could never change the choice.

Forge already holds everything these need in one file: the plan, its uncertainty (`MC.*` inputs, `correlations:`) and the draws (`monte_carlo:` with its runs, seed and Latin hypercube sampling). What it lacks is a way to name the choices.

**The hard part is the estimate of each input's value, not EVPI.** EVPI comes straight from the draws: it is exact for them, and its sampling error is a plain standard error. EVPPI needs the expected value of each option given one input, from draws that vary every input at once. The simplest estimator of that has a bias that matters here.

The simplest estimator is Strong and Oakley's (2013), `method = "so"` in R's `voi` package. It sorts the draws by the input, cuts them into equal blocks, takes the best option's mean in each block and averages those. Taking the best of noisy block means is optimistic. A study in R (below) gave an input that cannot change the choice a value of 3% to 19% of the EVPI when the options are close, more with more blocks. A list that ranks a worthless input as worth paying for is the one wrong answer this feature must not give.

## Decision

1. **A model declares one decision, in a section of its own.**

   ```yaml
   decision:
     maximize: year.profit          # or minimize: year.cost
     options:
       open_all_year:
         description: As written
         scalars: {}
       close_in_summer:
         description: Shut June to August
         scalars:
           assumptions.summer_months_open: 0
   ```

   - `maximize:` or `minimize:` names one scalar output, the objective. Its mean is what the best choice maximizes. Risk attitude (a percentile, an expected shortfall, a utility) is a later item of its own.
   - `options:` are named, two to twenty of them. Each has the shape of a scenario without a probability: `description`, then `scalars:` with the inputs it sets.
   - An option may set only inputs with a plain value. It may not set an uncertain one, because a choice is not knowledge. An option of `scalars: {}` is the file as written.
   - Options are named sets, not inputs with a list of values. A real choice often moves several inputs together (a price and the hours open), and a list per input would multiply into combinations nobody chose.
   - Options are not scenarios. A scenario is a state of the world with a probability, and an option is something the reader does. Mixing the two would also change what `forge scenarios` weighs.

2. **Everything is computed on `forge simulate`'s draws.** The simulation runs as it does today, with the model's runs, seed, sampling and correlations. Each option is then calculated on the same N draws, after `--scenario` when one is given. This costs N calculations per option. `U[d][n]` is the objective under option d at draw n.
   - **The best choice** is the option with the highest mean of `U[d]` (or the lowest, for `minimize`).
   - Each option's mean is reported, and so is the share of draws in which it is the best.
   - The best is compared with the runner-up draw by draw. The difference and its standard error are reported. When the difference is less than three standard errors, the answer says that the simulation cannot tell the two apart and that more runs would. This is the same rule as ADR-082's check 3.
   - **EVPI** is the mean over draws of the best option's U at that draw, minus the best choice's mean. It is exact for the draws and never below 0. It is 0 exactly when one option is best in every draw. Its standard error is the standard deviation of the per-draw gain, divided by √N.

3. **Each uncertain input's value is estimated by cross-fitted blocks.** For each input:
   - Sort the draws by the input, stably, so that ties keep their order. Cut them into K equal blocks.
   - In each block, choose the best option on the block's odd-ranked draws and score it on its even-ranked draws. Then do the reverse, and average the two.
   - The block's gain is that score minus the best choice's score on the same draws. The estimate is the mean of the K gains, and its standard error is their standard deviation divided by √K.

   Choosing and scoring on different draws removes the optimism. In expectation, noise can make a choice worse, but never better. An estimate of less than three standard errors is reported as 0, with the estimate beside it in the JSON. A negative estimate is always reported as 0.

   K is 20 (question 1), and N must divide into 2K equal parts. N is rounded up to a multiple of 2K when the model's runs do not divide, and the answer says so.
   - A discrete input (`MC.Discrete`) needs no special case: each block holds draws of one value, or of two values side by side.
   - A correlated input is valued with what it tells about its partners. For example, knowing the winter also tells you the price of wood, which is what knowing the winter is worth. The draws carry the correlation, so the estimate does too.

4. **What is exact, and what is not estimated at all.**
   - An input that the objective does not read under any option is worth 0, from the dependency graph that `forge insights` already traces (`inputs_of_scalar`). It is listed with that reason, and its value is not estimated.
   - An uncertain column (a distribution per row, such as `months.demand`) is many inputs, not one, and a single-input method does not apply to it. It is listed under `not_checked` until a method for groups of inputs is an item of its own.
   - EVPPI ≤ EVPI holds for the estimate, as it does for the truth. A test asserts both properties on every fixture.

5. **The surfaces.**
   - A file with `decision:` gets a section in `forge simulate`'s report: the options with their means and shares, the best choice, EVPI, and each input's value, largest first. That makes one sentence a reader can act on: "knowing `winter_lift` before choosing is worth up to 4,210; a survey that costs more is not worth buying."
   - The same appears in simulate's JSON under `decision`, with each option's draws of the objective, so that anyone can check the arithmetic, and the method with K. It is in the answer of the `forge_simulate` MCP tool and of its REST endpoint.
   - No new tool is added, and the `tools/list` ceiling is untouched (T3-MCP-TOKENS).
   - Studio's simulate card shows the section. The JSON Schema gets `decision:`.
   - A `decision:` with no `monte_carlo:` section is refused, with a message that says so. A choice under no uncertainty is a scenario comparison.

6. **How it is checked.**
   - **A model small enough to solve by hand.** A summer stall, with options open and closed. The objective is `open × (30,000 w − 12,000) − 2,000 q`:
     - `w` is the weather, `MC.Discrete({0.3, 0.6}, {0.5, 0.5})`, and decides the choice.
     - `q` is a common cost, `MC.Uniform(0.9, 1.1)`, paid in both options.
     - With N = 1,000 and Latin hypercube sampling, exactly half the draws have each weather, so the hand figures hold on the draws. Open is best (−500 against −2,000). EVPI is 1,500 (in a bad summer, closing saves 3,000), the weather's value is 1,500, and the common cost's is 0.
   - **Against an outside implementation, on the same draws.** `validation/r` reads simulate's JSON, with the input draws and each option's draws:
     - EVPI must equal `voi::evpi` exactly, since it is the same arithmetic.
     - The cross-fitted estimate, written again in R in a few lines, must equal Forge's exactly.
     - Each input's value must agree with `voi::evppi(method = "gam")` within three standard errors.
     - The fixtures are `examples/questions/mortgage_or_tfsa.yaml`, given a decision, where one uncertain input means its value must equal the EVPI, and a fixture of four inputs with a correlated pair and an input that cannot change the choice.

## The study behind decision 3

In R 4.3.3, with `mgcv`, the case had a known answer. Option A pays 0 and option B pays X1 + X2, with X1, X2 and X3 standard normal and independent. The true EVPPI of X1 is 1/√(2π) = 0.3989, and of X3, which B does not read, 0. The table gives the mean of 60 repeats at N = 5,000, with each figure's standard deviation over the repeats between 0.005 and 0.016.

| Estimator | X1 (0.3989) | X1 at 0.3 weight (0.1197) | X3 (0) | A switch at X1 = 1 (0.4207) |
| --- | --- | --- | --- | --- |
| Blocks, K = 10 (voi "so") | 0.3934 | 0.1152 | 0.0182 | 0.3986 |
| Blocks, K = 100 | 0.3970 | 0.1259 | 0.0738 | |
| Blocks, minus the input permuted, K = 20 | 0.3657 | 0.0964 | 0.0009 | |
| Cross-fitted blocks, K = 10 | 0.3929 | 0.1120 | −0.0078 | 0.3986 |
| **Cross-fitted blocks, K = 20** | **0.3914** | **0.1090** | **−0.0077** | **0.4020** |
| Cross-fitted blocks, K = 50 | 0.3889 | 0.1037 | −0.0080 | 0.4150 |
| GAM (voi's default, mgcv) | 0.3935 | 0.1138 | 0.0052 | 0.3989 |

The switch case is B = 4 × [X1 > 1] − 0.5 + X2. Blank cells were not run. With one option best everywhere (B = X1 − 10), every estimator gave 0 exactly.

- **Plain blocks** over-value an input that tells nothing, more so with more blocks: 0.074 at K = 100, 13% of the EVPI of 0.564.
- **Subtracting the score with the input permuted** removes that bias but halves the value of an input that matters.
- **Cross-fitted blocks** give an input that tells nothing a small negative estimate, so it is reported as 0. They give an input that matters 2% to 9% less than the truth.
- **GAM** is as good. It needs a penalized smoother and its choice of smoothness, which no stable Rust library provides. That would make it code of our own with more ways to be wrong than the 20 lines of cross-fitted blocks.

Cross-fitted blocks lean low. A study worth 100 may be reported as worth 92, and a study worth nothing is reported as worth nothing. That way round is the safer one, because the wrong answer that costs money is paying for a study that cannot change the choice.

The study's scripts are in the pull request that proposes this ADR. The validation suite will hold the cases it needs.

## Questions for the maintainer

1. **K = 20 blocks.** More blocks follow a sharp switch better (0.4150 at K = 50 against 0.4020) and lose more of a gentle one (0.1037 against 0.1090). Recommended: 20, fixed and named in the answer. The alternative is a share of N, such as N / 250.
2. **Three standard errors below which an input's value is reported as 0.** This is the same rule as ADR-082's.
3. **One decision per file, of named options.** Several decisions in turn are what decision trees model (`forge decision-tree`), and this does not replace them.
4. **The mean as the objective, with risk attitude a later item.**
5. **The section lives in `forge simulate`, not in a new command.** It runs on the simulation's draws, and a new command would repeat its options.

## Alternatives

- **Nested Monte Carlo** has an outer draw of the input and an inner simulation of the rest, for each option. That is N_outer × N_inner × options calculations, about two million for 1,000 × 1,000 × 2. It also needs draws from the other inputs given this one, which Forge's sampler cannot make for a correlated pair. Its inner maximum is biased upward too, as the plain blocks are.
- **Regression on the draws (GAM, Gaussian process, MARS)**, as voi does: see the study. It is what the validation compares against.
- **A driver's rank correlation as the value of an input:** this is what the sauna model showed to be the wrong question. An input can drive the objective at 0.85 and be worth 0 to know.
- **The value of sample information (EVSI)**, the value of a study of a given size rather than perfect knowledge. It needs a model of the study's data. It is a later item, and EVPPI is its upper bound.
- **Options as a list of values per input:** see decision 1.

## Consequences

- The model format gains one section, `decision:`, whose options have the shape of scenarios. Nothing else changes, and a file without it is simulated as today.
- A simulation with a decision costs one calculation per option per draw. This is stated in `--help`, and a model of five options runs five times the calculations.
- The values are estimates, with their method, K and standard errors in the answer, so a reader can see how sure each is. EVPI is exact for the draws.
- `forge insights` could later report "knowing X would change the choice" as a sixth check. That is not part of this ADR.

## What is built, in order

1. `decision:` in the parser and the schema, each option calculated on simulate's draws, the best choice with its shares, the runner-up's difference with its standard error, and EVPI. Tests: the stall by hand (best open at −500, EVPI 1,500), and a model where one option is always best (EVPI 0 exactly).
2. The value of each input by cross-fitted blocks, the inputs not read, and the columns not checked. Tests: the stall's weather 1,500 and common cost 0, EVPPI ≤ EVPI on every fixture, and `mortgage_or_tfsa.yaml`'s one input equal to its EVPI.
3. The validation against R's `voi` on the same draws, in `validation/r` and its CI job.
4. The section of `forge simulate`'s report, its JSON, the MCP tool's and REST answers, and `--help`.
5. Studio's simulate card, and its test against the tool's answer.
6. The guide's page and the architecture's line, filed for the manual and architecture lanes.
