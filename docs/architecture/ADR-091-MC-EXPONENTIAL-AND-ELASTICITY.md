# ADR-091: MC.Exponential Takes the Mean, and Elasticity Is a Command of Its Own

**Status:** Accepted (2026-12-09) by the features lane; the maintainer may revise it. Built: `MC.Exponential(mean)` (roadmap F-EXPONENTIAL-DISTRIBUTION). `forge elasticity`, its MCP tool `forge_elasticity` and the route `POST /api/v1/elasticity` (roadmap F-ELASTICITY-COMMAND)
**Date:** 2026-12-09
**For:** roadmap F-EXPONENTIAL-DISTRIBUTION and F-ELASTICITY-COMMAND; the R comparison's specs in `validation/r/tests/analytics/monte_carlo.yaml` and `sensitivity.yaml`

---

## Context

`VALIDATION.md`'s analytics table skips five of the R comparison's specs because Forge has nothing to compare: two Monte Carlo specs draw from an exponential distribution, which Forge does not have, and three sensitivity specs ask for elasticities, which no Forge command gives.

Time to failure, the days between orders and the gaps between independent events are exponential. A model of them today approximates the distribution with `MC.Lognormal` or `MC.Triangular`, which have a different shape: the exponential's likeliest value is 0, and its tail is long.

Elasticity is the percentage change of an output for a 1% change in an input, at the model's base values: `(dY / Y) / (dX / X)`. It is unit-free, so inputs measured in dollars, units and rates can be ranked on one scale, which `forge tornado`'s swings in the output's units cannot do without a range for each input.

## Decision

### 1. `MC.Exponential(mean)`

- **One argument, the mean.** Every other distribution of Forge takes figures in the value's own units: `MC.Normal(mean, sd)`, `MC.Lognormal(mean, sd)` (the value's, not its logarithm's), the minimum, mode and maximum of `MC.Triangular` and `MC.PERT`. An exponential's mean is in those units too: `MC.Exponential(10)` is a wait of 10 days on average. R's `rexp(n, rate)` and `qexp(p, rate)` take the rate, the mean's inverse, and Excel's `EXPON.DIST(x, lambda, cumulative)` takes the rate as `lambda`: `rexp(n, 0.1)` and `EXPON.DIST(x, 0.1, TRUE)` are `MC.Exponential(10)`. The function's description and the guide say so, as they do for `MC.Lognormal` (F-LOGNORMAL-LOG-PARAMETERS-WARNING).
- **The mean must be a finite number above 0.** A mean of 0 or below is refused, naming the rate: `MC.Exponential mean must be > 0 (the mean, 1/rate: R's rexp(n, 0.1) is MC.Exponential(10))`.
- **Drawn by inverse transform**, as every other distribution is, so Latin hypercube sampling and correlations work as they do for the others: the value at cumulative probability `p` is `-mean * ln(1 - p)`, R's `qexp(p, 1/mean)`, written with `ln_1p(-p)` so a small `p` loses no digits.
- **Its plan figure is its mean.** `forge calculate --plan` and `--plan` elsewhere take the mean of an `MC.Normal` and an `MC.Lognormal` as typed; the exponential's argument is its mean, and its likeliest value, 0, would plan every wait as none.
- **In every list of distributions**: `forge functions` (and so `docs/FUNCTIONS.md`), `forge simulate --help`, the plan's wording in `--help`, the skill's reference and the guide. The schema and the MCP tool take a formula's text, so they need no change of their own.

### 2. Elasticity is a command: `forge elasticity`

The roadmap item asked whether elasticity is a command or a line in `forge tornado`'s output. The three specs decide: each gives an output and the base values of its inputs, no ranges, and asks for every input's elasticity, ranked. `forge tornado` swings each input over a low and a high it is given (its `tornado:` section), so a tornado line would give an elasticity only for the inputs that have ranges, and an elasticity needs none.

- **`forge elasticity FILE --output <variable>`**: for each input the output reads (a scalar with a value and no formula, as `forge audit` counts them), the elasticity at the file's values, ranked by its size, largest first, with the input's base value and the output's.
- **By a central difference of 1%**: `(Y(x * 1.01) - Y(x * 0.99)) / (0.02 * Y(x))`. It is exact for an output linear in the input, and within 0.00001 of the derivative's elasticity for a power from 0 to 2 (`Y = L^0.7 K^0.3` gives 0.700005 for `L`, worked in Python).
- **An input at 0, or an output at 0, has no elasticity**: the row says so, and the input is not ranked.
- **A model with `MC.*` inputs** is calculated at plan with `--plan`, and refused without it, as `forge sensitivity` is.
- **`--format json`**, an MCP tool and a REST route, as every analysis has (ADR-081). The MCP tool list is held under 28,000 bytes (`the_tool_list_stays_short`); the tool's description is paid for by shortening others.

## Consequences

- The two exponential specs of the R comparison run (`validation/r/src/monte_carlo.rs` and `sampling.rs`, the engine lane's paths), and the three elasticity specs once `forge elasticity` exists. `VALIDATION.md`'s counts rise with them.
- A reader of R or Excel may type the rate where Forge wants the mean, as they type a logarithm's mean into `MC.Lognormal`. `MC.Exponential(0.1)` is a valid mean of 0.1, so Forge cannot refuse it; the description and the guide name the conversion.
- One more distribution in the lists the docs keep.

## Alternatives

- **`MC.Exponential(rate)`**, as R and Excel have it: one argument that is not in the value's units, the only one among Forge's distributions. Rejected.
- **Elasticity as a column of `forge tornado`**: only for the inputs with a range, and a tornado's range is not what an elasticity measures. Rejected.
- **Elasticity as a mode of `forge sensitivity`** (`--elasticity` without `--vary` and `--range`): the command's two required arguments would become optional for one mode, and its table is of one input's values, not of every input. Rejected for a command of its own.
- **An analytic derivative**: Forge's formulas are not differentiated symbolically anywhere; a central difference of 1% matches the definition the specs and textbooks use for a discrete change.
