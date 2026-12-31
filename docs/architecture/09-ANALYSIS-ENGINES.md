# 09 - Analysis engines

What Forge does beyond calculating a model once: simulation, scenarios, sensitivity, searches, decision trees, real options, bootstrap, Bayesian networks and games. Each has a module (or a command) of its own, and the decision behind it is an ADR. ADR-050 keeps all of them supported.

## Three kinds of engine

```mermaid
flowchart TB
    subgraph recalc["Recalculating engines"]
        direction LR
        sim["forge simulate<br/>monte_carlo, and a decision:<br/>on its draws"]
        scen["forge scenarios, compare,<br/>calculate --scenario<br/>scenarios"]
        torn["forge tornado<br/>tornado"]
        sens["forge sensitivity,<br/>goal-seek, break-even,<br/>simulate --seek"]
        var["forge variance<br/>(two models)"]
    end
    subgraph inside["Inside the calculation"]
        game["games: a game is a cell<br/>of the order (forge game,<br/>and every calculate)"]
        bn["bayesian_network: a cell<br/>of the order (forge bayesian,<br/>and every calculate)"]
    end
    subgraph section["Section engines"]
        direction LR
        dt["forge decision-tree<br/>decision_trees"]
        ro["forge real-options<br/>real_options"]
        bs["forge bootstrap<br/>bootstrap"]
    end
    calc[["ArrayCalculator"]]
    recalc --> calc
    inside --> calc
    section --> serde["yaml_serde::from_value<br/>of the section"]
```

| Kind | Reads | Numbers come from | Example |
| --- | --- | --- | --- |
| **Recalculating** | The whole model, through `parse_model`, and its own section (`monte_carlo:`, `tornado:`, `scenarios:`) | Calculating the model with some inputs changed: `ParsedModel::override_scalar` or `set_input`, then `ArrayCalculator` | `forge tornado` moves each input to its low and high value and calculates `year.profit` each time |
| **Inside the calculation** | `games:`, whose payoff cells are formulas over the model, and `bayesian_network:`, whose probabilities may be | The game, or the network, is one cell of the order; its results are scalars later formulas read ([04](04-DEPENDENCY-RESOLUTION.md#games)) | `price_war.equilibrium_1.lune.payoff` |
| **Section** | Only its own top-level section, deserialized into a config struct | The numbers written in that section | `forge decision-tree` reads `decision_tree:`'s nodes and values |

A section engine does not read the model's formulas: a value in a decision tree is a number, not `=year.profit`. The Bayesian network has a section and an engine of its own too (`src/bayesian/`), but is not one of them (ADR-074): a prior or a table entry may be a formula over the model's scalars, and its named queries' posteriors are scalars later formulas read, so it is a cell of the calculation as a game is ([04](04-DEPENDENCY-RESOLUTION.md#bayesian-networks)); `forge bayesian --scenario` works it out under a scenario. For the other section engines, a test can tie the two: `decision_tree.rs`'s tests calculate the model and check that the tree's written values are its results.

## A recalculating engine: Monte Carlo

The simulation shows the pattern every recalculating engine follows.

```mermaid
sequenceDiagram
    participant Core as simulate_core<br/>(cli/commands/simulate)
    participant P as parser
    participant MC as MonteCarloEngine<br/>(monte_carlo/engine.rs)
    participant S as sampler, distributions,<br/>correlation
    participant It as evaluate_iteration<br/>(simulate/iteration.rs)
    participant AC as ArrayCalculator::with_plan
    participant St as statistics, sensitivity
    participant Dc as decision:<br/>(simulate/decision.rs)

    Core->>P: monte_carlo: settings, and the model
    Core->>Core: apply --scenario, expand the outputs
    Core->>MC: new(config), parse_distributions_from_model
    MC->>S: draw every input for every iteration<br/>(Latin hypercube or Monte Carlo, seeded,<br/>correlated by Cholesky)
    loop each iteration
        MC->>It: the evaluator closure, with this iteration's inputs
        It->>It: model.clone(), set_input for each draw
        It->>AC: calculate, sharing one CalcPlan
        AC-->>It: the outputs
        It-->>MC: output values
    end
    MC->>St: percentiles, thresholds, expected shortfall,<br/>rank correlation of each input with each output
    MC-->>Core: SimulationResult
    opt the model has a decision:
        Core->>Dc: on_draws(result)
        Dc->>It: each option at each draw,<br/>from input_samples
        Dc-->>Core: decision figures (monte_carlo/decision.rs)
    end
```

- **Nothing to simulate is refused.** A model with no `MC.` input, or with no `monte_carlo:` outputs, is refused before the first run, with an uncertain input or the outputs section to copy (`something_to_simulate` in `src/cli/commands/simulate/outputs.rs`); a model with `decision:`, or a scenario that sets the uncertain inputs, still runs.
- **The engine does not know the calculator.** `MonteCarloEngine::run_with_evaluator` takes a closure from inputs to outputs. The command supplies one that calculates the model; the engine's own tests supply simple functions. This keeps `monte_carlo/` testable on its own.
- **One plan for every iteration.** The iterations have the same names and formulas, so the order and the parsed formulas are worked out once (`CalcPlan`, [03](03-FORMULA-EVALUATION.md#caching-between-calculations)).
- **Determinism.** A seed gives the same draws, and the same draws for two runs that differ in one input, so `simulate --seek` compares like with like (ADR-016, [STABILITY.md](../STABILITY.md)). The draws are calculated on as many threads as the machine runs at once, every input sampled first and each output put back in the order of the draws, so the figures are the same whatever the threads (ADR-097); a run of fewer than 128 draws, and the browser, use one thread.
- **A summary that is always a number.** `Statistics::from_samples` works each figure out the plain way and, only when that overflows although every sample is finite, again on samples divided by a power of two. The mean (`monte_carlo::statistics::mean`) is that one wherever it is used (statistics, expected shortfall, each input's mean); the variance is `None` when it exceeds the largest `f64`, and a histogram wider than that is cut in halves (ADR-079). The spreadsheet functions are unchanged: `=STDEV(-1E+307, 1E+307)` is `#NUM!`, as in Excel.
- **The plan value.** Each `MC.*` input has a `value:`, its plan figure; `forge simulate` prints each output at plan beside its mean, and `forge calculate --plan` (`calculate_plan_core`) calculates the whole model at plan (ADR-076). The what-if commands (`scenarios`, `compare`, `goal-seek`, `break-even`, `sensitivity`, `tornado`, `audit`) and `game` refuse a model with `MC.*` inputs unless given `--plan` (`plan: true` in their MCP tools, over REST and in forge-wasm), which sets each such input at its plan figure by one rule, `at_plan_or_refused` in `src/cli/commands/plan.rs`, the figures `forge simulate` gives for `at_plan` (ADR-076, addendum of 2026-11-26; `game` since 2026-12-01). `forge insights` plays an uncertain model's games at plan. A scenario that sets every uncertain input needs no `--plan`: `calculate --scenario`, `game --scenario`, `compare` and `scenarios` apply the scenario first (`game` and `compare` through `under_scenario` in `src/cli/commands/plan.rs`; `calculate_core` and `scenarios_core` each in their own code, so a change to one is made in the three places) and refuse only what it leaves uncertain, naming the scenario (ADR-076, addendum of 2026-12-03). What is uncertain is one walk, `uncertain_inputs` (`src/monte_carlo/uncertain.rs`), which the refusal (`refuse_distributions`, `src/cli/commands/mod.rs`) and the plan (`plan_of`, `src/monte_carlo/engine.rs`) both read: the `MC.*` inputs of the model and of its includes at any depth, named `@a.@b.name`. A file that two includes reach is one file: its inputs are named once, where the shortest chain reads it, and `set_input` (`src/types/overrides.rs`) sets each at every copy, so a simulation draws it once. A distribution inside a formula (`=MAX(MC.Normal(2, 1), 0)`) is refused by every command, `forge simulate` included: it needs an input of its own.
- **The distributions.** Seven `MC.*` inputs, each drawn through its quantile function (`inverse_cdf` in `src/monte_carlo/distributions.rs`), so stratified and correlated uniforms reach all of them alike; `p` is clamped to `[1e-12, 1 - 1e-12]`. `MC.Normal(mean, stdev)` is `mean + stdev * z(p)`; `MC.Uniform(min, max)` is `min + p * (max - min)`; `MC.Triangular(min, mode, max)` its closed form; `MC.PERT(min, mode, max)` the Beta quantile scaled to `min..max`; `MC.Lognormal(mean, stdev)` is `exp(mu + sigma * z(p))` with `mu` and `sigma` worked out from the value's own mean and sd; `MC.Discrete({value: probability, ...})` the first value whose running total reaches `p`; and `MC.Exponential(mean)` is `-mean * ln(1 - p)`, R's `qexp(p, 1 / mean)`: its argument is the mean, not a rate, so R's `rexp(n, 0.1)` is `MC.Exponential(10)` (ADR-091).

### A simulation, step by step

`simulate_core` (`src/cli/commands/simulate/mod.rs`) and `MonteCarloEngine::run_with_evaluator`, as an activity:

```mermaid
flowchart TB
    start(["simulate(path, options)"])
    config["monte_carlo: settings from the file's text;<br/>iterations, seed, sampling from the options"]
    cfgerr(["refused: invalid settings, or an output that names nothing"])
    model["parse_model, the scenario applied,<br/>the outputs expanded (a column's rows)"]
    dists["parse_distributions_from_model:<br/>each MC.* input of the model and its includes"]
    derr(["refused: a distribution that does not parse"])
    merr(["refused: a model that does not parse,<br/>no such scenario, an output that names nothing"])
    correrr(["refused: a correlation that is not one"])
    draw["sample_inputs, in name order:<br/>uniform draws (Latin hypercube or Monte Carlo, seeded),<br/>correlated by a Gaussian copula, through each inverse CDF"]
    iter{"another iteration?"}
    eval["evaluate_iteration: a copy of the model,<br/>set_input for each draw, calculate_all<br/>with one CalcPlan"]
    ierr(["Iteration n: what failed"])
    plan["once more at plan: each input at its plan figure<br/>(a model that fails there has no value at plan)"]
    stats["summarize each output: statistics, percentiles,<br/>thresholds, each input's rank correlation"]
    dec{"a decision:, and decision asked?"}
    ondraws["decision::on_draws: each option at each draw,<br/>the best by mean, EVPI, the value of information"]
    done(["SimulationResult"])

    start --> config
    config -- fails --> cfgerr
    config --> model --> dists
    model -- fails --> merr
    dists -- fails --> derr
    dists --> draw --> iter
    draw -- fails --> correrr
    iter -- yes --> eval
    eval -- fails --> ierr
    eval --> iter
    iter -- no --> plan --> stats --> dec
    dec -- yes --> ondraws --> done
    dec -- no --> done
```

### The plan, and the refusal

How a command that cannot draw treats an uncertain model: `calculate` (`calculate_core`, `calculate_plan_core`), the what-if commands and `game` (`at_plan_or_refused` and `under_scenario`, `src/cli/commands/plan.rs`).

```mermaid
flowchart TB
    start(["a command that calculates the model once,<br/>with or without --plan and a scenario"])
    scen{"a scenario?"}
    apply["apply it first: an uncertain input<br/>it sets is a number now"]
    walk["uncertain_inputs: the MC.* inputs of the model<br/>and of its includes at any depth (@a.@b.name),<br/>a file two includes reach named once"]
    wrapped(["refused by every command:<br/>a distribution inside a formula"])
    any{"an input left uncertain?"}
    asis["calculate the model as it is"]
    plan{"--plan<br/>(plan: true over MCP, REST, forge-wasm)?"}
    planof["plan_of: each input's plan figure,<br/>its value: beside the formula, or else<br/>the mode (triangular, PERT), the mean (normal,<br/>lognormal, exponential, as typed), the midpoint (uniform)<br/>or the likeliest value (discrete)"]
    set["set_input at every copy of the input"]
    atplan["calculate at plan<br/>(calculate writes nothing)"]
    refused(["refused: the inputs named, run forge simulate,<br/>or the command with --plan;<br/>under a scenario: which does not set them"])

    start --> scen
    scen -- yes --> apply --> walk
    scen -- no --> walk
    walk -- "MC.* wrapped" --> wrapped
    walk --> any
    any -- no --> asis
    any -- yes --> plan
    plan -- yes --> planof --> set --> atplan
    plan -- no --> refused
```

`forge scenarios --plan` is the one command that takes the other order: it sets the plan first (`at_plan_or_refused`, `src/cli/commands/prediction/scenarios.rs`), then the scenario engine applies each scenario over it; a scenario's number replaces the plan's, so the answer is the same.

`forge simulate` reads the same walk and draws each input instead; its value at plan is `plan_of`'s figures, so the plan is one rule everywhere.

The other recalculating engines are simpler versions of the same loop:

| Command | Loop | Module | Decision |
| --- | --- | --- | --- |
| `forge scenarios`, `compare`, `calculate --scenario` | Each scenario's overrides applied, the model calculated; probabilities weigh the results | `src/scenarios/`, `src/cli/commands/prediction/scenarios.rs`, `src/cli/commands/compare.rs` | ADR-018, ADR-067, ADR-074 |
| `forge tornado` | Each input at its low and its high value, alone | `src/tornado/` | ADR-021 |
| `forge sensitivity` | An output for each value of one input, or a table for two | `src/cli/commands/analysis/sensitivity.rs` | |
| `forge goal-seek`, `break-even` | Bisection on one input until the output reaches the target (`calculate_scalar`). An end given by `--min` or `--max` stays where it is; an end not given starts from the input's own value and is widened 10, 100 and 1,000 times (`widen`), then the input's own value is tried, then the other side of 0 (minus the input's size, 1 to 1,000 times, never past a bound given) before it gives up, and an output that does not cross inside the range is refused with its value at each end (`no_crossing`). A formula given as the input is refused, naming the inputs it reads. The search (`seek` and `widen`, `no_crossing` in `root/look.rs`) is in `root.rs`, which `forge insights` also calls for its break-evens; `goal_seek.rs` holds the commands | `src/cli/commands/analysis/goal_seek.rs`, `src/cli/commands/analysis/root.rs`, `src/cli/commands/analysis/root/look.rs` | |
| `forge elasticity` | Each input one at a time at 1% either side of its value (a central difference), the output calculated at both, the percent change of the output over 1% ranked; the inputs are those the output reads, from the audit's tree | `src/cli/commands/analysis/elasticity.rs`, `src/mcp/server/elasticity_tool.rs` | ADR-091 |
| `forge simulate --seek` | Bisection on one input, a whole simulation per step, the same draws each time | `src/cli/commands/probability_seek.rs` | |
| `forge simulate` of a model with `decision:` | Each option calculated at every draw the simulation made; the best by mean, EVPI, and each input's value of information | `src/monte_carlo/decision.rs`, `src/cli/commands/simulate/decision.rs`, `draws.rs` | ADR-083 |
| `forge variance` | Two models calculated, compared line by line, with `better:` saying which way is good | `src/cli/commands/analysis/variance.rs` | ADR-002 |

## A decision on the draws

A model with a `decision:` section (format 5.7.0, ADR-083) names two to twenty options, each a set of inputs to change, and an objective to maximize or minimize. `forge simulate` runs the simulation as above, then asks which option is best and what it would be worth to know each uncertain input first. The decisions of ADR-083 say what it calls and why; this is where the code is.

- **The options share their draws.** `on_draws` (`src/cli/commands/simulate/decision.rs`) does not sample again: it calculates each option at every draw the simulation made, from `SimulationResult::input_samples`, through `evaluate_iteration` with `ParsedModel::with_option` (`set_choice` refuses an uncertain input as an option's). An option that sets nothing reuses the simulation's own samples. Every option, and a run with correlations, sees the same draws, so a difference between options is not sampling noise. These calculations use `calculate_outputs` ([03](03-FORMULA-EVALUATION.md#one-calculation)), so a formula the objective does not read cannot fail an option.
- **The arithmetic is apart from the model.** `decide` in `src/monte_carlo/decision.rs` takes the objective's draws for each option and each input's draws, and gives `DecisionFigures`: each option's mean and share, the best (a tie goes to the option written first), the runner-up's difference with its standard error, EVPI, and each input's value (`InputValue`) by cross-fitted groups: in 20 blocks of the ranked draws, or grouped by value when an input takes at most 20 values. An input the runs cannot tell from 0 is reported as 0 with `under`, the most it may be worth: its estimate (0 below 0) plus three standard errors (`InputValue::under`, ADR-083's addendum of 2026-12-17); the report prints it as "under about 512, which 5,000 runs cannot tell from 0", and the JSON has it as `under`. The inputs come in that order: those reported, largest first, then those not told from 0, the largest `under` first, then those worth 0 exactly (a standard error of 0), by name between equals. Like the engine, it does not know the calculator.
- **Which inputs are valued.** `uncertain_inputs` of `simulate/decision.rs` (not the walk of the same name in `src/monte_carlo/uncertain.rs`) sorts them into those valued, those worth 0 without being valued (the objective does not read them and no `correlations:` chain joins them to one it does: `not_read`) and the uncertain columns, which are not valued (`not_checked`).
- **`forge simulate --draws FILE`** (`simulate/draws.rs`) writes the draws as CSV: a column for each uncertain input, then `objective[option]` for each option. It is how `validation/r` checks the figures against R's `voi` package.
- **Surfaces.** `SimulateOptions::decision` asks for the figures, and as of ADR-083's step 6 every surface does. The command line sets it and prints the report (`decision_print.rs`: the options, the best and whether the runner-up is told apart, the EVPI, each input's value largest first as an "about" figure, and a note below 5,000 runs); `--draws FILE` writes the draws. `-o` gives the figures under `monte_carlo_results.decision`, in JSON and in YAML alike. The MCP tool `forge_simulate` and forge-wasm's `simulate` take a `decision` argument that is true unless sent false (`src/mcp/server/uncertainty_tools.rs`, `forge-wasm/src/lib.rs`), and REST, which serves the tool, gives the same figures. A seek, which simulates again and again, and Studio's ranges (`bandScheduler`) send false. Studio's simulate card draws the figures in `studio/decision.js`, in JavaScript, since Studio holds no calculation code; a test compares each with the tool's answer.

## Section engines

| Command | Section | Module | What it does | Decision |
| --- | --- | --- | --- | --- |
| `forge decision-tree` | `decision_tree:` | `src/decision_trees/` | Backward induction over decision and chance nodes; the policy, the expected value and the risk profile; with `--vary node.branch`, where a decision's best choice changes as one branch's probability goes from 0 to 1 | ADR-019, ADR-084 |
| `forge real-options` | `real_options:` | `src/real_options/` | Black-Scholes and binomial trees for defer, expand, contract and abandon options; a compound option (`stages:`, each a cost and a time) on the tree and by Geske's formula (`compound.rs`), and a switch (`switch_to:` and its costs) on Rubinstein's two-value tree and by Margrabe's formula (`switch.rs`); `method: monte_carlo` is a tree of 200 steps, not yet a simulation | ADR-020, ADR-096 |
| `forge bootstrap` | `bootstrap:` | `src/bootstrap/` | Resampling with replacement, seeded; percentile, basic and BCa intervals; `statistic: percentile` interpolates as `PERCENTILE()` and `forge simulate` do (`percentile_sorted`) | ADR-022 |
| `forge bayesian` | `bayesian_network:` | `src/bayesian/` | Discrete networks, exact inference with evidence by variable elimination | ADR-023 |

Each module has the same parts: `config.rs` (the section's struct, deserialized with serde, and its `validate`), `engine.rs` (the algorithm and its result types), and `mod.rs` (the public names, and tests of the whole engine). `decision_trees` adds `vary.rs`, which rolls the tree back at each step of one branch's probability (0.001), the other branches of its chance node keeping their proportions. At each step it compares a decision's best choices (the best and those tied with it within the engine's tolerance), and bisects each change of them to 15 digits. A change into a tie of just the two choices either side of a crossing, and out of it within a step, is one change at the crossing; a change into a tie and out of it again to a different choice is one switch, a tie region (`at` where it begins, `tied_to` where it ends, `tied` the choices tied between). Each `Switch` carries `value`, what the decision is worth at `at`, and `before` and `after`, each a `Side` (a probability a step outside the switch, and what its `below` and `above` choices are worth there), at a cost of three more roll-backs. The answer is `TreeResult.vary` (the branch's probability as written and the `switches`), absent without `--vary` (ADR-084 and its addendum of 2026-12-08). `real_options` adds `black_scholes.rs` and `binomial.rs`; `bayesian` adds `inference.rs` (variable elimination) and `written.rs` (the network as a model writes it, each probability a number or a formula, ADR-074). The command in `src/cli/commands/prediction/` (`decision_tree_vary_core` under `forge decision-tree`, with `decision_tree_core` as the call without `vary`) reads the section, builds the engine, and prints or returns the result.

## Games

Games are a kind of their own, inside the calculation: their payoffs are formulas over the model, and their results are values the model reads (ADR-068, ADR-073).

```mermaid
flowchart LR
    yaml["games:<br/>players, strategies,<br/>payoff cells (formulas)"] --> model["games/model.rs, counts.rs<br/>parse_games, the count form<br/>written out as the whole table"]
    model --> cell["Cell::Game in the order<br/>(core/array_calculator/games.rs)"]
    cell --> table["games/table.rs<br/>payoffs as numbers"]
    table --> pure["pure.rs, mixed.rs<br/>dominance, equilibria"]
    table --> counts["population.rs<br/>symmetric games of many players"]
    table --> dyn["dynamics.rs<br/>replicator equation"]
    table --> tour["tournament.rs, repeated.rs,<br/>strategy.rs, standings.rs"]
    pure --> report["games/report.rs<br/>the report: forge game,<br/>forge_game, Studio"]
    counts --> report
    dyn --> report
    tour --> report
    report --> results["its results as scalars:<br/>name.equilibria, ..."]
    results --> later["later formulas"]
```

The game theory is checked against Gambit (equilibria), the axelrod library (tournaments), egttools (dynamics) and R (closed forms, games of many players) in `validation/games/`.

## Insights: the checks that run on the cores

`forge insights` is not an engine of its own. `insights_core` (`src/cli/commands/insights/`) calls the cores of the other analysis commands, with bounds, and lists what is surprising (ADR-082). A file for each of its five checks: `break_even.rs` (an output near zero for a small move of an input), `turning.rs` (a worst point near the plan), `mean.rs` (the simulated mean is not the plan), `borrowed.rs` (a driver's sign is borrowed from a correlation) and `equilibrium.rs` (a game's equilibrium); `sweep.rs` runs the sweeps they share and `folder.rs` picks the models of a folder.

- **What each finding's command is.** Every finding carries the command of the core it came from (`forge break-even`, `forge sensitivity`, `forge simulate`, `forge game`), as printed, so the reader reruns the figure with the command itself and gets the same number.
- **A ceiling.** The sweeps and the break-even searches of one file stop at 5,000 calculations (`CALCULATIONS`); what is left out is listed under `not_checked`. Each threshold is a named constant in `mod.rs`, and the answer gives it.
- **Surfaces.** The command (`-o insights.json`), the `forge_insights` MCP tool, its REST endpoint, `insights` in forge-wasm and Studio's Analyze card (`studio/insights.js`) all call the one function.

## Adding an engine

[10](10-EXTENDING-FORGE.md#add-an-analysis-engine) has the checklist. Choose the kind first: if the engine's numbers should follow the model's inputs, make it recalculating (a closure over `ArrayCalculator`, as Monte Carlo does) or a cell of the order (as games are), not a section of literal numbers.
