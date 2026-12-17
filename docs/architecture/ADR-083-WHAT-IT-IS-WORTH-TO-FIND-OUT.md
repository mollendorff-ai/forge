# ADR-083: What It Is Worth to Find Out: the Best Choice under Uncertainty, and the Value of Knowing Each Input First

**Status:** Accepted (2026-11-29); steps 1 to 6 of "What is built, in order" built (2026-11-29), with the choices of their addenda; an addendum of 2026-11-30 on the standard error; an addendum of 2026-12-17 on a value the runs cannot tell from 0
**Date:** 2026-11-28
**Decided by:** the maintainer (2026-11-29), who accepted the eight decisions as revised after the review, with the recommendation of each of the six questions. The design and the studies of the estimators are Claude's, in a session configured for Opus 5.5, and the review in one configured for Fable 5.2
**For:** roadmap F-VALUE-OF-INFORMATION. It builds on ADR-047 (one core function under every surface), ADR-074 (a section that a format version adds), ADR-076 and its addendum (a plan and its uncertainty in one file) and ADR-081 (every tool over REST), and changes none of their decisions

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
   _forge_version: "5.7.0"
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

2. **`decision:` is a section from model format 5.7.0, as `expect:` is from 5.6.0 (ADR-074).** `decision` is a natural name for a group, and the examples already have one: `examples/realestate/realestate_flex.yaml` (format 5.4.0) has a group `decision` with the year the owner sells. So the new meaning is tied to a new format, and no file that exists today changes:
   - **Before 5.7.0, a top-level `decision` is a group, as it is today.** The real-estate example calculates as before, and a test says so.
   - **Before 5.7.0, a `decision:` that has `maximize:` or `minimize:` and `options:` is refused,** with a message that names the format: set `_forge_version: "5.7.0"`. That is how `check_games` treats a game section in a file before 5.5.0.
   - **From 5.7.0, `decision:` is the section.** A group of that name is renamed.
   - **`forge upgrade` to 5.7.0 refuses a file with a group named `decision`** and says to rename the group first, as it refuses a group named `expect` (`refuse_a_group_named_expect`). Nothing is renamed for the reader, because a formula elsewhere may read `decision.sale_year`.

3. **Everything is computed on `forge simulate`'s draws.** The simulation runs as it does today, with the model's runs, seed, sampling and correlations. Each option is then calculated on the same N draws, after `--scenario` when one is given. An option that sets nothing uses the simulation's own runs. `U[d][n]` is the objective under option d at draw n.
   - **The best choice** is the option with the highest mean of `U[d]` (or the lowest, for `minimize`).
   - Each option's mean is reported, and so is the share of draws in which it is the best.
   - The best is compared with the runner-up draw by draw. The difference and its standard error are reported. When the difference is less than three standard errors, the answer says that the simulation cannot tell the two apart and that more runs would. This is the same rule as ADR-082's check 3.
   - **EVPI** is the mean over draws of the best option's U at that draw, minus the best choice's mean. It is exact for the draws and never below 0. It is 0 exactly when one option is best in every draw. Its standard error is the standard deviation of the per-draw gain, divided by √N.

4. **Each uncertain input's value is estimated by cross-fitted groups.** The draws are put into groups by the input:
   - **An input whose draws take at most 20 distinct values** (an `MC.Discrete`, a yes or no) **is grouped by value.** Each group is the draws of one value, which gives the expected value given that value exactly, however rare the value. Equal blocks would put a 3-in-100 state into a block with draws of the other values, and lose it (the study, below).
   - **Any other input is sorted, stably, and cut into K = 20 blocks of consecutive ranks** (question 1). When N is not a multiple of K, the blocks differ in size by one draw, so the model's runs are never changed and simulate's other figures stay as they are.
   - **In each group, the option for its even-ranked draws is the best on its odd-ranked draws, and the other way round.** A group of one draw takes the best choice.
   - **Each draw's gain** is its group's option's U at that draw minus the best choice's U at that draw. The estimate is the mean gain over the N draws. **Its standard error is the standard deviation of the N gains, divided by √N.**

   Choosing and scoring on different draws removes the optimism. In expectation, noise can make a choice worse, but never better.
   - An estimate of less than three standard errors is reported as 0, with the estimate and its standard error beside it in the JSON (question 2). A negative estimate is always reported as 0.
   - The standard error is taken over draws, not over groups. Groups differ by design, because the gain sits in some and not in others, and a spread over the 20 groups made a value that matters look like noise. An input that changes the choice in the top 5% of its range was never reported above 0 that way (the study, below).
   - A correlated input is valued with what it tells about its partners. For example, knowing the winter also tells you the price of wood, which is what knowing the winter is worth. The draws carry the correlation, so the estimate does too.

5. **What is exact, and what is not estimated at all.**
   - **An input that the objective does not read under any option, and that no `correlations:` entry joins to an input it reads, is worth 0.** Its 0 comes from the dependency graph that `forge insights` already traces (`inputs_of_scalar`). It is listed with that reason, and its value is not estimated. An input that is not read but is correlated with one that is read is estimated as any other: knowing it tells you something about its partner.
   - **An uncertain column** (a distribution per row, such as `months.demand`) is many inputs, not one, and a single-input method does not apply to it. It is listed under `not_checked` until a method for groups of inputs is an item of its own.
   - **EVPPI ≤ EVPI holds for the estimate, draw by draw.** A draw's gain is at most the gain of the draw's best option, which is that draw's part of the EVPI. A test asserts it on every fixture.

6. **The surfaces, and what they cost.**
   - **`forge simulate`'s report** gets a section for a file with `decision:`. It shows:
     - the options, with their means and shares;
     - the best choice;
     - the EVPI;
     - each input's value, largest first.

     That gives a sentence a reader can act on: "knowing `winter_lift` before choosing is worth about 4,210; a survey that costs more is not worth buying". The figure here is made up.
   - **Its JSON** has the same under `decision`, with the method, the groups and each standard error. The draws are not in it: N draws of every option would put tens of thousands of numbers into an MCP answer, and today simulate's JSON carries no draws at all.
   - **`--draws <file.csv>`** writes the draws, one row per draw, with each uncertain input and the objective under each option. Anyone can check the arithmetic from it, and `validation/r` does.
   - **The MCP tool and REST:** the `forge_simulate` MCP tool and its REST endpoint give the section. No new tool is added, and the `tools/list` ceiling is untouched (T3-MCP-TOKENS).
   - **Studio** shows the section on its simulate card. The JSON Schema gets `decision:` for 5.7.0.
   - **The decision costs one calculation per option per draw, beyond the simulation:** a model of three options runs about three times the calculations. So it runs only where the simulation's report is asked for. It is a field of `SimulateOptions`, off by default:
     - **On:** `forge simulate`, the `forge_simulate` MCP tool and REST, and forge-wasm's `simulate` tool, each unless sent `decision: false`.
     - **Off:** `forge insights`'s check 3 and `forge simulate --seek`'s search, which simulates again and again; both call the core with its default.
     - **Studio's ranges,** which simulate on every edit (`bandScheduler`), call the same `simulate` tool as its simulate card, so they send `decision: false`. Only the card pays for the options.
   - A `decision:` with no `monte_carlo:` section is refused, with a message that says so. A choice under no uncertainty is a scenario comparison.

7. **How sure each value is, in the answer.** The estimate leans low, by more when there are fewer runs. In the study, a value that matters came out about 2% to 10% low at 5,000 runs, 2% to 6% low at 10,000, and about a quarter low at 1,000. Below 5,000 runs the answer says the values lean low and that more runs would firm them up. A value is printed as "about", never as a bound.

8. **How it is checked.**
   - **A model small enough to solve by hand.** A summer stall, with options open and closed. The objective is `open × (30,000 w − 12,000) − 2,000 q`:
     - `w` is the weather, `MC.Discrete({0.3, 0.6}, {0.5, 0.5})`, and decides the choice.
     - `q` is a common cost, `MC.Uniform(0.9, 1.1)`, paid in both options.

     With N = 1,000 and Latin hypercube sampling, exactly half the draws have each weather, so the hand figures hold on the draws. Open is best (−500 against −2,000). EVPI is 1,500, because in a bad summer closing saves 3,000. The weather is grouped by its two values, so its value is 1,500 exactly. The common cost's value is reported as 0.
   - **Against an outside implementation, on the same draws.** `validation/r` reads the CSV of `--draws`:
     - EVPI must equal `voi::evpi` exactly, since it is the same arithmetic.
     - The cross-fitted estimate, written again in R in a few lines, must equal Forge's exactly.
     - Each input's value must agree with `voi::evppi(method = "gam")` within three standard errors.
   - **The fixtures:**
     - `examples/questions/mortgage_or_tfsa.yaml`, given a decision. Its one uncertain input's value must be within three standard errors of the EVPI and not above it. An R copy of the model gave 2,956.31 against 2,957.49, at 10,000 runs.
     - A fixture of four inputs, with a correlated pair, an input the objective does not read and that is joined to one by a correlation, and an input that cannot change the choice.
     - `examples/questions/job_offer.yaml`'s discrete exit, whose 3-in-100 outcome must keep its value.

## The studies behind decision 4

### Which estimator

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
- **Cross-fitted blocks** give an input that tells nothing a small negative estimate, so it is reported as 0. They give an input that matters a little less than the truth.
- **GAM** is as good. It needs a penalized smoother and its choice of smoothness, which no stable Rust library provides. That would make it code of our own with more ways to be wrong than the 20 lines of cross-fitted blocks.

Cross-fitted blocks lean low. A study worth 100 may be reported as worth 92, and a study worth nothing is reported as worth nothing. That way round is the safer one, because the wrong answer that costs money is paying for a study that cannot change the choice.

### The review: the standard error, rare values and the number of blocks

The review ran 300 repeats at N = 1,000 and 10,000, and 200 repeats of a wider grid, on cases the first study did not try. "Reported" is the share of repeats in which the value came out at more than three standard errors, so it was not reported as 0.

| Case at N = 10,000, K = 20 (truth) | Estimate | Reported, spread over the 20 blocks | Reported, spread over the draws |
| --- | --- | --- | --- |
| No information (0) | −0.0051 | 0% | 0% |
| A gentle input (0.1197) | 0.1133 | 15% | 100% |
| A strong input (0.3989) | 0.3920 | 31% | 100% |
| The choice changes in the top 5% of the input (0.2750) | 0.2701 | 0% | 100% |

So the standard error is taken over the draws (decision 4).

| A discrete input, N = 10,000 (truth by hand) | Equal blocks, K = 20 | Grouped by value |
| --- | --- | --- |
| A 1-in-10 state that changes the choice, with no noise (0.45) | 0.4428 | 0.4499 |
| A 3-in-100 state worth 0.2 when it comes (0.006) | −0.0000 | 0.0060 |

So a discrete input is grouped by its values. The same pattern held at N = 1,000.

How far each number of blocks leans low (mean of 200 repeats; 60 at N = 50,000):

| Case | Runs | K = 10 | K = 20 | K = 50 |
| --- | --- | --- | --- | --- |
| A gentle input | 1,000 | −23% | −26% | −45% |
| A gentle input | 5,000 | −7% | −10% | −15% |
| A gentle input | 10,000 | −4% | −6% | −9% |
| A switch at X1 = 1 | 10,000 | −5% | −4% | −0.5% |
| The top 5% of the input | 5,000 to 50,000 | −9% to −10% | −1% to −2% | −2% |

Ten blocks miss a change in a tail at every number of runs. Fifty lose almost half of a gentle input at 1,000 runs. Twenty is never the worst of the three.

The review also tried choosing each draw's option from all the other draws of its group, not half of them. That leaned a little less low, but reported an input with no information above 0 in up to 13% of repeats. So the halves stay.

The studies' code is in the pull request that proposes this ADR.

## Questions for the maintainer

The maintainer accepted the recommendation of each (2026-11-29):

1. **20 groups, and grouping by value at 20 values or fewer.** Recommended: 20, fixed, and named in the answer. See the last table of the review.
2. **Three standard errors over the draws, below which an input's value is reported as 0.** This is the same rule as ADR-082's.
3. **One decision per file, of named options.** Several decisions in turn are what decision trees model (`forge decision-tree`), and this does not replace them.
4. **The mean as the objective, with risk attitude a later item.**
5. **The section lives in `forge simulate`, not in a new command.** It runs on the simulation's draws, and a new command would repeat its options.
6. **The name `decision:`, gated at format 5.7.0.** Recommended: the gate protects every file that exists, whatever the name, so the name can be the one people expect. The alternative is `decide:`, which no example uses. `choice:` is a group in `examples/questions/mortgage_or_tfsa.yaml`.

## Alternatives

- **Nested Monte Carlo** has an outer draw of the input and an inner simulation of the rest, for each option. That is N_outer × N_inner × options calculations, about two million for 1,000 × 1,000 × 2. It also needs draws from the other inputs given this one, which Forge's sampler cannot make for a correlated pair. Its inner maximum is biased upward too, as the plain blocks are.
- **Regression on the draws (GAM, Gaussian process, MARS)**, as voi does: see the study. It is what the validation compares against.
- **A driver's rank correlation as the value of an input:** this is what the sauna model showed to be the wrong question. An input can drive the objective at 0.85 and be worth 0 to know.
- **The value of sample information (EVSI)**, the value of a study of a given size rather than perfect knowledge. It needs a model of the study's data. It is a later item, and EVPPI is its upper bound.
- **Options as a list of values per input:** see decision 1.
- **A section name no file uses:** any short word is someone's group. The format version protects existing files whatever the name (decision 2).

## Consequences

- The model format gains format 5.7.0 and one section, `decision:`, whose options have the shape of scenarios. A file before 5.7.0 reads as today, a group named `decision` included. A file without the section is simulated as today.
- A simulation with a decision costs one calculation per option per draw, in the places that report it. This is stated in `--help`. Studio's ranges, `forge insights` and `--seek` do not pay it.
- The values are estimates, with their method, groups and standard errors in the answer, so a reader can see how sure each is. EVPI is exact for the draws.
- `forge insights` could later report "knowing X would change the choice" as a sixth check. That is not part of this ADR.

## What is built, in order

1. Format 5.7.0 and `decision:` in the parser and the schema:
   - the refusal of a `decision:` section before 5.7.0, and `forge upgrade`'s refusal of a group named `decision`;
   - each option calculated on simulate's draws, behind its field of `SimulateOptions`;
   - the best choice with its shares, the runner-up's difference with its standard error, and EVPI.

   Tests: the stall by hand (open best at −500, EVPI 1,500), a model where one option is always best (EVPI 0 exactly), and `realestate_flex.yaml` calculating as before.
2. The value of each input by cross-fitted groups: by value or in blocks, the inputs not read, the correlated ones, and the columns not checked. Tests:
   - the stall's weather at 1,500 and its common cost reported as 0;
   - EVPPI ≤ EVPI draw by draw on every fixture;
   - `mortgage_or_tfsa.yaml`'s one input within three standard errors of its EVPI;
   - `job_offer.yaml`'s 3-in-100 exit keeping its value.
3. `--draws`, and the validation against R's `voi` on the same draws, in `validation/r` and its CI job.
4. The section of `forge simulate`'s report, its JSON, the MCP tool's and REST answers, the note below 5,000 runs, and `--help`.
5. Studio's simulate card, and its test against the tool's answer.
6. The guide's page and the architecture's line, filed for the manual and architecture lanes.

## Addendum (2026-11-29): step 1 as built

Format 5.7.0 (`schema/forge-v5.7.0.schema.json`, 5.6.0 plus `Decision` and `DecisionOption`), the section in `src/parser/decision.rs` and `src/types/decision.rs`, and the decision on the draws in `src/monte_carlo/decision.rs` (the arithmetic) and `src/cli/commands/simulate/decision.rs` (each option at every draw). `SimulationResult` has the figures, under `decision`, when `SimulateOptions::decision` asks for them; no surface asks yet, since step 4 is the report. Where the decisions above left a choice, this is what was done:

- **The draws.** An option is calculated at each draw the simulation made, from `input_samples`, not by sampling again. So every option has the same draws whatever the seed, a model with none included, and correlated draws are the same draws too.
- **A tie** between two options' means, or at one draw, goes to the option written first. Two options that tie are not told apart.
- **The runner-up's difference** is the best option's objective minus the runner-up's, draw by draw, turned round for `minimize`, so it is never below 0. Its standard error is the spread of those differences over √N. The two are told apart when the difference is above 0 and at least three standard errors, and never on one draw, which has no standard error.
- **What an option may set.** `ParsedModel::set_choice` sets an input as a scenario's override does (a bare name, a dotted path or `@include.name`), and refuses an uncertain input, a calculated one and a date, naming the option. The objective is a scalar of the model, by the name a scenario would use.
- **Where the format decides.** `check_decision` in `src/parser/schema.rs` refuses a decision before 5.7.0 with the format to set, a group named `decision` from 5.7.0, and a decision with no `monte_carlo:` section, each before the schema's own message. From 5.7.0 a `decision` with any of `maximize:`, `minimize:` or `options:` is a decision, so a misspelt key gets the schema's message (`Did you mean 'maximize'?`), not the advice to rename a group. A decision in an included file is refused: the decision is the simulated model's. `forge export` says it leaves a decision out, as it says of the analysis sections. `forge upgrade` refuses a group named `decision` for 5.7.0 by the same table as `expect` for 5.6.0. `forge edit rename` renames a name in the objective and the options; `decision` is not among its section names, so the real-estate example's group is renamed as any group is.
- **The figures on the stall.** On the stall of decision 8, at 1,000 Latin hypercube draws: open best at −500 against −2,000, EVPI 1,500 exactly, and with `minimize` closed best and EVPI 1,500 again (in a bad summer open is lower by 3,000). Each figure is a test.

## Addendum (2026-11-29): step 2 as built

Each uncertain input's value is worked out beside the best choice: the arithmetic in `src/monte_carlo/decision.rs` (`decide`, which now takes the inputs' draws), and which inputs are valued in `src/cli/commands/simulate/decision.rs`. `DecisionFigures` has `inputs` (each with its value, estimate, standard error, whether it was grouped by value, and its number of groups), `not_read` and `not_checked`. Where the decisions above left a choice, this is what was done:

- **The blocks.** The draws are ranked by the input, ties in the draws' order, and block b of the 20 holds the ranks from ⌊bN/20⌋ to ⌊(b+1)N/20⌋ − 1, counting from 0. R's `cut(seq_len(N), 20)` makes the same blocks when N is a multiple of 20 and other ones otherwise, so step 3's R code writes the blocks as `split(order(x), rep(1:20, diff(floor((0:20) * N / 20))))`.
- **Grouped by value** means the same value bit for bit, the groups in the values' order. In a group, the draws are in the draws' order, the first the even-ranked one, as R's `split(seq_len(N), x)` gives them.
- **The choice in a half** is the option with the highest mean on it, turned round for `minimize`, a tie going to the option written first, as in the best choice.
- **Reported** means an estimate above three standard errors, strictly, as `value_of` in the pull request that proposed this ADR has it. An estimate above 0 with no spread at all (every draw gaining the same) is reported.
- **The inputs that are read** are those `inputs_of_scalar` gives for the objective on the model as simulated (after `--scenario`), the same under every option since an option sets values and no formula. `inputs_of_scalar` now follows a calculated column of an included file (`@prices.list.with_tax`) into that file, as it followed a scalar: before, an uncertain input read only that way would have been listed as not read. A `correlations:` entry joins its two inputs, and joins through a chain: an input correlated with one that is correlated with one the objective reads is valued, as the copula can carry what it tells. Every row of an uncertain column counts as read for this, so an input correlated with one row is valued. Every uncertain column is under `not_checked`, by its `table.column` name, whether the objective reads it or not.
- **The figures.** On the stall, the weather 1,500, exactly the EVPI, and the common cost 0, in 20 blocks. On `mortgage_or_tfsa.yaml` with a decision (a test adds it to the example's text; the example itself is the manual lane's), 2,956.38 against an EVPI of 2,957.55, at the file's 10,000 runs. On `job_offer.yaml` with a salary gap of 150,000 (600,000 over the four years), only the largest exit pays the options more, and the exit's value is the EVPI, 51,723, bit for bit. On a fixture of four inputs at 5,000 runs: demand 0.3063 against an EVPI of 0.3069, a survey the profit does not read but correlated 0.8 with demand 0.2238 (0.2291 by hand), a common cost 0 and an input joined to nothing listed as not read. R's `value_of`, given that fixture's draws, gave the same figures to the last digit but one (R's `mean` adds in extended precision), which step 3 allows for in its "exactly".

## Addendum (2026-11-29): step 3 as built

`forge simulate --draws <file.csv>` writes the draws (`src/cli/commands/simulate/draws.rs`), and `validation/r` reads them (`validation/r/src/value_of_information.rs`, `validators/r/value_of_information_validator.R` and the five specs of `tests/analytics/value_of_information.yaml`). Where the decisions above left a choice, this is what was done:

- **The columns.** Every uncertain input the simulation drew, in name order (a row of an uncertain column as the simulation names it, `t.shock (row 1)`), then the objective under each option in the file's order, headed `objective[option]` (`season.profit[open]`): no name of the model has a bracket, so the two kinds of column cannot be confused. A field with a comma, a quote or a line break is quoted. Each number is written in Rust's shortest form that reads back to the same bits. A model with no decision has no draws to write, and `--draws` says so; `--draws` and `--seek` cannot be given together.
- **Each option's draws are kept** in `OptionFigures::draws`, which the JSON leaves out.
- **The JSON came in this step, not the next.** R needs Forge's figures, and the file of `-o` is how `validation/r` reads every other command's answer. So `SimulationResult::to_json` has `decision` (`DecisionFigures::to_json`): the objective and its goal, the runs, each option's mean and share, the best, the runner-up with its difference, standard error and whether the two are told apart, the EVPI and its standard error, and under `inputs` the method (`cross_fitted_groups`), the three standard errors of the rule, each input's value, estimate, standard error, `grouped_by` (`value` or `rank`) and number of groups, then `not_read` and `not_checked`. `forge simulate` asks for the decision (`SimulateOptions::decision`), as decision 6 has it; its printed report, the YAML of `-o`, the MCP tool, REST and forge-wasm are step 4's.
- **"Exactly", as checked.** Two things are the same arithmetic: the EVPI against `voi::evpi`, and each input's estimate and standard error against Forge's method written again in R (the blocks as `split(order(x), rep(1:20, diff(floor((0:20) * N / 20))))`, the groups by value as `split(seq_len(N), factor(x))`, `which.max` taking the first of equals). R's `mean` and `colMeans` add in extended precision, and Forge's JSON has 15 significant digits, so they are compared within 1e-11 of the largest objective of a draw. On the specs they agreed to every digit of the JSON; a copy of the R side with 10 blocks instead of 20 failed every one. R groups by value with `match(x, sort(unique(x)))`, by the value and not its text, which keeps 15 digits.
- **Against the GAM.** Each input's estimate (not its reported value, which is 0 below three standard errors) must be within three of its standard errors of `voi::evppi(method = "gam")`, with the same 1e-11 beside it so that an input with no spread, whose standard error is 0, compares equal values. A smoother of a few values is not defined, so an input grouped by value is a factor in voi's regression (`gam_formula = "factor(x)"`). On the stall the GAM gave the weather 1,500 and the cost 0 (Forge's estimate −24, standard error 22.8); on the fixture of four inputs, demand 0.3069 (Forge 0.3063), the survey 0.2313 (Forge 0.2238, standard error 0.0077) and the cost 0.
- **The specs:** the stall, the stall as a cost to make lowest (`minimize`), the fixture of four inputs, `mortgage_or_tfsa.yaml` and `job_offer.yaml` with their decisions (the examples read from the repository, with the format and the salary gap changed and the decision added, so they do not drift from it). Every model and added decision is a file of its own in `tests/analytics/value_of_information/`, not text in the spec, so that the VS Code extension's test, which reads every YAML file of the repository, sees their formulas as formulas. Each spec lists the inputs Forge must value, largest first, and may list those not read and the columns not checked, since R values only the inputs Forge names. The CI job installs `voi` from CRAN and `mgcv` with voi's other dependencies from Ubuntu. `--expected-only`, for a machine without R's packages, skips them.

## Addendum (2026-11-29): step 4 as built

The printed report, the YAML of `-o`, the MCP tool, REST and forge-wasm give the decision. Where the decisions above left a choice, this is what was done:

- **The report** (`src/cli/commands/simulate/decision_print.rs`) puts a section after the output statistics: the heading with the goal, the objective and the runs; each option's mean and the share of runs it is best in; the best, ahead of the runner-up by "about" a figure, with whether the simulation tells the two apart; the EVPI; each input's value, largest first (an input below three standard errors prints 0); the inputs not read, and the columns not valued. Below 5,000 runs a last line says the values lean low.
- **"About"** is a figure to three significant digits (1,500.4 is about 1,500), since the draws give no more; nothing is printed as a bound.
- **The YAML** has the JSON's keys under `monte_carlo_results.decision`, rounded as the other results are (the JSON keeps its 15 digits, which `validation/r` reads).
- **The tools.** `forge_simulate` (and REST, which serves it) takes `decision`, true unless sent false; forge-wasm's `simulate` takes the same, and refuses a value that is not true or false. Studio's ranges (`bandScheduler`) send `decision: false`. The tool's description and field docs were shortened to keep `tools/list` under 28,000 bytes (T3-MCP-TOKENS).

## Addendum (2026-11-29): steps 5 and 6 as built

Studio's simulate card draws the decision (`studio/decision.js`, called from `drawSim`; `studio/app.js` stays at its 1,500 lines): the options with their means and shares, the best and whether the runner-up is told apart, the EVPI, each input's value largest first as "about" figures, the inputs not read and the columns not valued, and the note below 5,000 runs. The same code as the report's, in JavaScript, with three significant digits by `toPrecision`, since Studio holds no calculation code. `studio/tests/decision.mjs` opens the summer stall (`studio/tests/decision/stall.yaml`) by a link after the `#`, runs the simulation and compares every figure with the tool's answer at the same runs and seed, and the stall's figures by hand; the same model with no decision has none of it. A seek and Studio's ranges (`bandScheduler`) send `decision: false`, as decision 6 has it.

The guide page is filed for the manual lane (`M-VALUE-OF-INFORMATION-PAGE`) and the architecture pages for the architecture lane (`AR-VALUE-OF-INFORMATION`). The item is done.

## Addendum (2026-11-30): the standard error counts the choices made on each half

F-EVPPI-STANDARD-ERROR. Decision 4 took an input's standard error over the draws: the spread of the N gains over √N. That counts the draws but not the choice made on each half, which is itself an estimate and can come out the other way on another sample. When the options' means differ a little, a half's choice flips rarely, and each flip moves a whole half of a group at once. The spread over the draws does not see it. For an input worth nothing, of five values, with the two options 0.05 apart against a spread of 1, the estimates spread three times the standard error, and 14 times when they are 0.08 apart.

**What was done.** Each group is split into halves eight ways (`SPLITS`). The draws of a group are taken in pairs, in the group's order, and each pair gives one draw to each half, so the halves stay one rank apart at most. Split 0 is the halves of decision 4: the first of each pair goes to the first half. Split s swaps pair j when j and s have an odd number of bits in common, a Walsh function. In a group of at least eight pairs, any two splits share half their pairs' assignments and differ in the other half. A smaller group has fewer distinct splits, and a group of three draws or fewer has only one, so a split adds nothing to an input whose groups are that small. Such an input has fewer than four draws for some of its values, and few draws already lean its estimate low (decision 7). A last draw with no pair goes where its pair's first would. The estimate is split 0's, so no estimate changes. A larger standard error can turn a value just above three of the old ones into a reported 0, on the safe side. The standard error is

> √(spread of the N gains² / N + standard deviation of the eight splits' estimates²)

**What was not done, and why.**

- **Halves from bits of the rank** (the first 2ʳ draws of a group in one half, the next in the other). Once a stripe is a sizable share of a block, the halves differ in rank, and the estimate moves for that reason. Standard errors came out 4 to 40 times the spread.
- **A bootstrap within each half.** Its choices are made on resampled halves, which are noisier than the halves themselves, so it gave 1.3 to 2.2 times the spread on inputs worth nothing. Because it keeps each group's size, it also gave 0.27 times the spread for a rare state grouped by value, whose group sizes are what vary. It also needs random numbers, which `validation/r` would have to repeat.
- **Printing no standard error.** The printed report and Studio never printed one. The JSON keeps it, because the three-standard-error rule (decision 4) and `validation/r` rest on it.

**The study.** It ran 100 seeds of 10,000 draws per case. It used `cross_fitted` from `validation/r`'s validator, which agrees with Forge to 1e-11 on the five specs. The spread is the standard deviation of the estimates over the seeds, and each standard error is a mean over the seeds. "Reported" means above three of the new standard errors.

| Case | Mean estimate | Spread | Old SE ÷ spread | New SE ÷ spread | Reported |
| --- | --- | --- | --- | --- | --- |
| A = X + Y against 0 | 0.3920 | 0.0068 | 1.34 | 1.36 | 100% |
| A 3-in-100 state | 0.5653 | 0.0251 | 0.86 | 0.86 | 100% |
| Y beside the 3-in-100 state | 0.3725 | 0.0237 | 1.04 | 1.11 | 100% |
| Y beside a larger 3-in-100 state | 0.1491 | 0.0635 | 0.78 | 0.93 | 35% |
| X squared against 1.2 | 0.4225 | 0.0123 | 0.92 | 0.92 | 100% |
| Through a correlation of 0.6 | 0.2342 | 0.0051 | 1.30 | 1.33 | 100% |
| Three options | 0.7894 | 0.0085 | 1.36 | 1.36 | 100% |
| A cost to minimize | 1.9744 | 0.0209 | 1.43 | 1.43 | 100% |
| Worth nothing, 5 values, means equal | −0.0042 | 0.0061 | 1.03 | 1.29 | 0% |
| Worth nothing, 5 values, 0.03 apart | −0.0057 | 0.0053 | 0.70 | 1.12 | 0% |
| Worth nothing, 5 values, 0.05 apart | −0.0032 | 0.0050 | 0.34 | 0.86 | 0% |
| Worth nothing, 5 values, 0.08 apart | −0.0003 | 0.0017 | 0.07 | 0.60 | 0% |
| Worth nothing, continuous, 0.1 apart | −0.0058 | 0.0039 | 0.59 | 1.17 | 0% |

- **Inputs worth nothing** are reported as 0 on every seed, as before. Their standard error was 0.07 to 0.70 times the spread when the options' means differ, and it is now 0.60 to 1.17 times. The worst case left is a choice that flips so rarely that most samples never show a flip; there the estimate is −0.0003, and nothing a sample holds could show the spread.
- **Inputs that matter** come out at 0.86 to 1.11 times the spread, except where the options' means are equal. In those four cases (A = X + Y, the correlation, three options, the cost) the standard error was already 1.3 to 1.43 times the spread over the draws alone. The best choice is then the higher of two equal means, and that higher mean varies less than either mean on its own. The error is on the safe side: an input just above three standard errors may be reported as 0. The splits add at most 0.03 to it.
- **The item's own cases** were run in a scratch test that was not kept. The cases above follow its description. Its worthless input of five values, whose estimates spread 4.2 times the standard error, is the 0.05 to 0.08 rows here.

The splits cost eight estimates per input instead of one. On 100,000 draws of 50 inputs and three options, `decide` took 1.18 s against 0.51 s without them, in a release build: the grouping, done once, is the rest. A seek's runs do not ask for a decision.

**The check against voi's GAM is looser where the splits add the most.** `validation/r` allows the GAM's figure to be three of Forge's standard errors from Forge's estimate. That standard error now counts the splits, so for an input worth nothing whose options' means differ a little it is up to nine times what it was. Such an input's estimate is near 0, and so is the GAM's. For an input that matters the splits add at most 0.15 times the spread (the table above), and the check is as tight as it was.

## Addendum (2026-12-17): a value the runs cannot tell from 0 is not printed as 0

F-VALUE-OF-INFORMATION-UNSURE-ZERO. Question 2 reported an estimate under three standard errors as 0. An investigator found it on a rescue plan of seven options and thirteen uncertain inputs at 5,000 Latin hypercube runs: an input worth 262 (standard error 17 at 200,000 runs, 272 to 277 by a fine-binned reference) had the estimate 155 and the standard error 119, and was printed as 0, under the EVPI's line that a study costing more is not worth buying. A reader takes 0 for "not worth finding out", the one wrong answer this ADR says the feature must not give in that direction: a 0 tells a manager to skip a study that may pay.

**What was done.** The rule for the reported value is unchanged: it is the estimate when that is more than three standard errors, and 0 otherwise, and `validation/r` checks it as before. What changed is what a 0 is said to be:

- **An input the runs cannot tell from 0** is one reported as 0 with a standard error above 0. The report prints the most it may be worth, "under about 512, which 5,000 runs cannot tell from 0": its estimate, or 0 when the estimate is below 0, plus three standard errors (155 + 3 × 119 = 512), to three significant digits as every value is. An estimate below 0 is a lean of the estimator, not a value below 0, so it is floored before the margin is added, on the safe side.
- **0 stays 0** where nothing in the runs could make it more: an input the objective does not read (listed as not read, worth 0, as before), and an input whose standard error is 0, where no draw's gain differs from another's, as the food truck's weather, which never changes the choice.
- **The order**: the values reported, largest first; then those the runs cannot tell from 0, by the most each may be worth; then those worth 0; by name between equals.
- **The JSON** of `forge simulate -o`, the MCP tool and REST gives each input `under`, that bound, or null for an input reported or worth 0 exactly. Studio's simulate card prints the same line from it (`worth` in `studio/decision.js`).

**Alternatives.** "Too small to tell at 5,000 runs (about 155 ± 119)" was the other wording the item proposed. A figure with a ± reads as a measurement, and 155 is not one: the estimate leans low with few runs (decision 7), and the true value here was 262. A bound answers the question the line is read for, whether a study of that cost may be worth buying, and it is right on the safe side: on the item's model the bound, 512, is above the value, 262 to 277. Printing nothing for such an input would hide it among those that do not matter.

**Held by** `an_input_the_runs_cannot_tell_from_0_is_not_printed_as_0` (`src/cli/commands/simulate/decision.rs`): going earns 0.02 + x + 0.05 y against 0 for stopping, x and y standard normals, and y is worth 0.02 Φ(0.4) + 0.05 φ(0.4) − 0.02 = 0.0115219 by hand. At 5,000 runs its estimate is under three standard errors; it prints "under about 0.0491, which 5,000 runs cannot tell from 0", above the value, and z, read by nothing, still prints as worth 0.

**Blind cases** (ADR-090), written by a fresh agent from this addendum alone, are in `blind_cases_of_the_printed_line` (`decision_print.rs`) and the `blind_model_*` tests (`decision.rs`): the line for estimates at and around three standard errors, below 0, from 3E-7 to millions and across a power of ten, and five models whose values it worked out in closed form, over 50 seeds. One failed first: a bound of 3E-7 printed as "under about 0", since the report's numbers keep six decimals below 1. "About" now writes as many decimals as three significant digits need, in the report and in Studio (whose `toLocaleString` kept 10 at most, so a bound of 3E-11 read as 0 there: found by the review).
