# ADR-096: Compound and Switch Real Options

**Status:** Accepted (2026-12-17) by the features lane; the maintainer may revise it. Built: roadmap F-REAL-OPTIONS-SWITCH-COMPOUND-INPUTS
**Date:** 2026-12-17
**For:** roadmap F-REAL-OPTIONS-SWITCH-COMPOUND-INPUTS, which ends the refusal of E-REAL-OPTIONS-COMPOUND-WRONG (engine). It extends ADR-020 (real options) and its addendum of 2026-12-14, and changes none of their decisions for the other four kinds
**Written by:** Claude Opus 5.5 (features lane), from the roadmap item, E-REAL-OPTIONS-COMPOUND-WRONG's figures, the code, QuantLib 1.44 (`CompoundOption`, `MargrabeOption`, `BasketOption` with a spread payoff) and Python's mpmath

---

## Context

Until 10.0.0-rc.43 a compound option took an `exercise_cost` and an `expansion_factor`, and a switch an `exercise_cost`, and the engine valued them as fixed mixes of a call and an expand: on a 12M project, a compound of 10M was printed at 8.85M and named the best option, where the right to build the whole project for 10M at any time in three years is worth 3,659,235 and bounds any staging of it. Since rc.44 both are refused (E-REAL-OPTIONS-COMPOUND-WRONG). This ADR gives each the inputs a valuation needs:

- **A compound option** is an investment made in stages: a pilot that costs K1 by t1 opens the right to build the plant for K2 by t2. Stopping after a stage loses what was spent on it and nothing more. Geske (1979) values two stages in closed form; QuantLib's `CompoundOption` with `AnalyticCompoundOptionEngine` implements it.
- **A switch option** lets the project run in another mode (another fuel, product or market). Each mode is worth what its cash flows are worth, and the two move together only as far as their correlation says. Switching costs something each way. Kulatilaka (1988) values it on a lattice of the two values; with one switch, made for free at one date, it is Margrabe's (1978) option to exchange one asset for another, which QuantLib's `MargrabeOption` implements.

## Decision

### A compound option

1. **Its input is `stages:`, a list of two or more `{cost, at}`.** `cost` is what starting the stage costs, a number of 0 or more. `at` is the latest date, in years from now, by which it can start; dates rise strictly from the first, which may be 0 (decide now), to the last, which is at most `time_horizon`. The last stage buys the project, worth the underlying's `current_value` now. Every other input is refused on a compound with what to write instead (`exercise_cost`, the old single cost, names `stages:`), and `stages:` is refused on every other kind.

   ```yaml
   - type: compound
     name: "Pilot, then the plant"
     stages:
       - {cost: 2000000, at: 1}   # the pilot, by year 1
       - {cost: 8000000, at: 3}   # the plant, by year 3
   ```

2. **Its value is the project's, bought in stages**, as a defer's is the project's, bought when it is best: the project value with the option is the value itself, and what it adds is the value less `traditional_npv`.
3. **`method: binomial` values it on one tree**, the same as the other kinds' (Cox-Ross-Rubinstein, centred on the forward where its probability would leave 0 to 1), of `binomial_steps` steps to the last stage's date. Each stage's date falls on its nearest step. A stage may start at any step up to its date once the stage before it has started, and several stages may start at one step; a stage not started by its date is lost, and with it the stages after it. Working back from the last date, at each step and from the last stage to the first, a stage is worth the larger of waiting and starting it, which is the next stage's value at that step less its cost. `method: monte_carlo` is this tree with 200 steps, as for every kind.
4. **`method: black_scholes` values two stages by Geske's formula**, each started exactly at its date (European), with the dividend yield. The critical value S\*, at which the second stage is worth its first stage's cost at t1, is found by bisection; the bivariate normal is the `owens-t` crate's (AGENTS.md: a library before code of our own). A first stage at 0 is the second stage's Black-Scholes call less the first cost, or 0. Three stages or more are refused under `black_scholes`, naming `binomial`.

### A switch option

5. **Its inputs are `switch_to:`, `exercise_cost` and, if switching back is allowed, `switch_back_cost`.** `switch_to` is the other mode: its `current_value` (more than 0), its `volatility` (as the underlying's, over 0 and at most 2), its `correlation` with the underlying (-1 to 1) and its `dividend_yield` (the share of its value paid out each year, 0 when left out). `exercise_cost` is what switching to it costs. Without `switch_back_cost` the switch is once and for all; with it the project may switch back and forth, paying each time. Every input of another kind is refused on a switch, and `switch_to:` and `switch_back_cost` on every other kind.

   ```yaml
   - type: switch
     name: "Run on gas"
     switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6, dividend_yield: 0.03}
     exercise_cost: 500000
     switch_back_cost: 300000
   ```

6. **Its value is held on top of the project**, as an expand's is: what it adds is its value, and the project value with it is `traditional_npv` plus its value. The value is that of running the project with the right to switch, less the underlying's `current_value`, so it is 0 when switching never pays.
7. **`method: binomial` values it on a two-value tree** of `binomial_steps` steps over `time_horizon` (Rubinstein 1994: four branches of a quarter each, so every correlation from -1 to 1 gives probabilities). Each value's drift is set so that, discounted, it and what it pays out are worth today's value exactly, so a switch that never pays is worth 0 on any tree. Whoever runs a mode receives what it pays out (its yield on its value), and at each step, now and `time_horizon` included, the project may switch. The work grows with the cube of the steps, so a switch is refused above 1,000 steps. `method: monte_carlo` is this tree with 200 steps.
8. **`method: black_scholes` values a single free switch at `time_horizon` by Margrabe's formula**, with both yields. A switch with a cost, or one that can switch back, has no closed form, and is refused under `black_scholes`, naming `binomial`.

### Both

9. **Each value is checked outside Forge in the code's tests**: a compound under `black_scholes` against Geske's formula worked to 30 digits in Python's mpmath (QuantLib 1.44's `AnalyticCompoundOptionEngine` agrees within 2 dollars on a 12M project: its bivariate normal is Drezner's of 1978, good to about 1E-7); on the tree, with no dividend yield (where no stage starts early), against the same within the tree's error; against QuantLib 1.44, a once-and-for-all switch against `Fd2dBlackScholesVanillaEngine` on a spread option `max(V2 - V1 - cost, 0)`, American on the tree and European, and under `black_scholes` against `AnalyticEuropeanMargrabeEngine`. A switch back and forth has no QuantLib engine and is held by a tree written outside Forge (the blind cases). The rules of thumb stay rules of thumb: a compound's is the project's value above its stages' costs, a switch's the other mode's value above the project's by the cost to switch.

## Alternatives

- **Keep refusing both, and point to `decision_tree:`.** A decision tree has no volatility and no correlation, so it cannot price the waiting a stage or a switch is worth; the investigator's case needs the lattice.
- **Stages started exactly at their dates on the tree, as under `black_scholes`.** Matches Geske at every yield, but no firm must run its pilot on one day; with a yield, starting early is worth something, as a defer's is on the tree. The two methods then differ as they do for a defer (American and European).
- **A switch of several modes.** Each mode adds a dimension to the lattice, and the work grows by the steps for each. Two modes cover the cases the roadmap names; a third is a later item.
- **Boyle, Evnine and Gibbs's two-value tree.** Its probabilities leave 0 to 1 at a correlation near 1 or -1, which two modes of one project often have; Rubinstein's never do.
- **Kirk's approximation for a European switch with a cost.** An approximation is not a valuation of the stated inputs; `binomial` values the case exactly within its steps.
- **Refuse every input a kind does not read, on the four older kinds too.** The right rule, but a change to files that are read today; left to an engine item, since only the two new kinds' files are new.
