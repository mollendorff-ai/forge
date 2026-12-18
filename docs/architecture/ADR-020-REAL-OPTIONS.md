# ADR-020: Real Options Analysis

## Status

**Implemented** - v8.5.0

> **Note (2026-12-08, 2026-12-17):** From 10.0.0-rc.44 to rc.51, `switch` and `compound` were refused when a model was read. They took too few inputs to be valued: a compound printed 8.85M where 3.66M bounds any reading (E-REAL-OPTIONS-COMPOUND-WRONG). [ADR-096](ADR-096-COMPOUND-AND-SWITCH-REAL-OPTIONS.md) gives them the inputs a valuation needs (a compound's `stages:`; a switch's `switch_to:` and its costs) and the methods that value them; what this page says of the two is replaced by it. Defer, expand, contract and abandon are as below.

## Context

Traditional NPV assumes:

1. Invest now or never
2. Once committed, you're locked in
3. No learning or adaptation

Reality is different. Managers have **flexibility**:

- Wait for more information before investing
- Expand if things go well
- Abandon if things go poorly
- Switch between alternatives

This flexibility has value. Real Options Analysis quantifies it.

## Decision

**Forge will implement Real Options Analysis for valuing managerial flexibility.**

### Core Concept

```text
Traditional NPV: Project value assuming fixed plan
Real Options:    Project value including flexibility value

Real Options Value = Traditional NPV + Option Value
```

If NPV = -$1M but Option Value = +$1.5M, the project is worth $0.5M.

### YAML Syntax

```yaml
_forge_version: "9.0.0"

real_options:
  name: "Phased Factory Investment"
  method: binomial  # or black_scholes, monte_carlo

  underlying:
    current_value: 10000000  # Present value of project cash flows
    volatility: 0.30         # Annual volatility of value
    risk_free_rate: 0.05     # Annual risk-free rate
    time_horizon: 3          # Years

  options:
    - type: defer
      name: "Wait up to 2 years"
      max_deferral: 2
      exercise_cost: 8000000

    - type: expand
      name: "Build Phase 2"
      trigger: "phase1_success"
      expansion_factor: 1.5
      exercise_cost: 4000000

    - type: abandon
      name: "Sell assets"
      salvage_value: 3000000

# Base project for comparison
scalars:
  base_npv:
    value: -500000  # Traditional NPV is negative
```

### Option Types

| Option | Description | Value Driver |
|--------|-------------|--------------|
| **defer** | Wait before investing | Uncertainty resolution |
| **expand** | Scale up if successful | Upside capture |
| **contract** | Scale down if weak | Cost reduction |
| **abandon** | Exit and recover salvage | Loss limitation |
| **switch** | Change inputs/outputs | Flexibility |
| **compound** | Option on an option | Staged investment |

### CLI Commands

```bash
# Value all options in model
forge real-options model.yaml

# Value specific option
forge real-options model.yaml --option defer

# Compare with/without options
forge real-options model.yaml --compare-npv

```

### Output Format

```yaml
name: Phased Factory Investment
traditional_npv: 2000000.0        # optional; needed for options held on top of the project
options:
  Wait up to 2 years before building:
    option_type: defer
    value: 3245831.71
    project_value: 3245831.71     # defer already includes investing now
  Double capacity if demand high:
    option_type: expand
    value: 7118281.45
    project_value: 9118281.45     # traditional_npv + value
best_option: Double capacity if demand high
project_value_with_options: 9118281.45
decision: ACCEPT (with Double capacity if demand high)
```

Option values overlap, so they are compared, not summed. An earlier format reported `total_option_value` as their sum; that field was removed after 10.0.0-beta.10 because the sum double counts.

### Valuation Methods

| Method | Best For | Complexity |
|--------|----------|------------|
| **Black-Scholes** | Simple European options | Low |
| **Binomial Tree** | American options, path-dependent | Medium |
| **Monte Carlo** | Complex/exotic options | High |

```yaml
real_options:
  method: binomial
  binomial_steps: 100  # More steps = more accuracy

  # Or for complex options:
  method: monte_carlo
  monte_carlo:
    iterations: 50000
    sampling: latin_hypercube
```

## Rationale

### Why Real Options?

1. **Captures flexibility value**: NPV misses option value
2. **Better capital allocation**: Don't reject valuable projects
3. **Strategic insight**: Quantifies "wait and see"
4. **Risk management**: Values downside protection

### Key Insight

Traditional NPV often says "no" to projects that intuition says "maybe."

Real Options explains why: The option to learn and adapt has value.

```text
R&D Investment:
  NPV = -$2M (reject?)

  But you have options:
  - Abandon if Phase 1 fails (limits loss to $1M)
  - Expand 3x if breakthrough (captures upside)

  Option Value = +$3M
  Project Value = $1M (accept!)
```

### When Real Options Add Most Value

1. **High uncertainty**: More volatility = more option value
2. **Long time horizon**: More time to learn and adapt
3. **Managerial flexibility**: Must be able to exercise options
4. **Staged investments**: Natural decision points

### When Real Options Add Little Value

1. **Now or never**: No deferral possible
2. **Low uncertainty**: Little to learn
3. **Sunk costs**: No abandonment value
4. **Contractual lock-in**: No flexibility

## Consequences

### Positive

- Quantifies flexibility value (major gap in NPV)
- Better investment decisions
- Aligns with how managers actually think
- Rigorous theoretical foundation

### Negative

- Requires volatility estimation (often difficult)
- Complex to explain to non-finance audiences
- Can be used to justify bad projects ("there's option value!")
- More parameters to estimate

### Mitigations

- Provide sensitivity analysis on volatility
- Compare with/without options clearly
- Document assumptions prominently
- Require traditional NPV alongside option value

## Alternatives Considered

### External Tools Only

Use specialized software (Real Options Valuation, Crystal Ball Real Options).

**Rejected**: Breaks YAML-native workflow, requires separate tools.

### Decision Trees Only

Model flexibility as decision tree branches.

**Rejected**: Doesn't capture continuous exercise decisions, less theoretically rigorous for financial options.

### Monte Carlo with Embedded Decisions

Simulate paths with if/then decision rules.

**Accepted as option**: Will support this as `method: monte_carlo` for complex cases.

## Implementation Notes

1. **Binomial tree**: Build recombining tree, roll back with max(exercise, hold)
2. **Black-Scholes**: Implement closed-form for European options
3. **Monte Carlo**: Least-squares Monte Carlo (Longstaff-Schwartz) for American options
4. **Volatility**: Allow direct input or calculate from historical data
5. **Output**: Show traditional NPV vs option-adjusted value
6. **Validation**: Compare simple cases with analytical solutions

## Roundtrip Validation

> **E2E tests live in [forge-e2e-gnumeric](https://github.com/mollendorff-ai/forge-e2e-gnumeric) and [forge-e2e-r](https://github.com/mollendorff-ai/forge-e2e-r)** - see ADR-027.

Real Options results are validated using **RustQuant** (Rust-native options pricing).

### Validation Tool

```rust
// Cargo.toml: rustquant = "0.3"
use rustquant::instruments::options::*;

// European call option (Black-Scholes)
let spot = 100.0;
let strike = 100.0;
let rate = 0.05;
let volatility = 0.20;
let maturity = 1.0;  // years

let bs = BlackScholes::new(spot, strike, rate, volatility, maturity);
let call_price = bs.call_price();
// Expected: ~$10.4506 (Black-Scholes closed-form)
```

### R Alternative

```bash
# R validation (requires: brew install r)
R --quiet -e '
  # Black-Scholes European call
  spot <- 100
  strike <- 100
  rate <- 0.05
  vol <- 0.20
  T <- 1.0

  d1 <- (log(spot/strike) + (rate + vol^2/2) * T) / (vol * sqrt(T))
  d2 <- d1 - vol * sqrt(T)

  call_price <- spot * pnorm(d1) - strike * exp(-rate * T) * pnorm(d2)
  cat("Call Option Value:", round(call_price, 4), "\n")
  # Expected: ~10.4506
'
```

### Test Coverage

| Test | Validation |
|------|------------|
| Black-Scholes formula | RustQuant / R |
| Binomial tree convergence | Unit test |
| American option pricing | Unit test (binomial) |
| Put-call parity | Unit test |

## References

- Dixit, A. & Pindyck, R. (1994). _Investment Under Uncertainty_. Princeton.
- Trigeorgis, L. (1996). _Real Options: Managerial Flexibility and Strategy_. MIT Press.
- Longstaff, F. & Schwartz, E. (2001). "Valuing American Options by Simulation." _Review of Financial Studies_.
- docs/FPA-PREDICTION-METHODS.md - Method comparison guide
- ADR-016: Monte Carlo Architecture
- ADR-019: Decision Trees
- QuantLib: <https://www.quantlib.org/>
- RustQuant: <https://github.com/avhz/RustQuant>

## Addendum (2026-12-14): what a `real_options:` section refuses, and the tree where its probability leaves 0 to 1

For roadmap A-REAL-OPTIONS-REFUSED-KEYS (the engine's E-UNUSED-ANALYSIS-KEYS, E-REAL-OPTIONS-NONSENSE-VALUED and E-REAL-OPTIONS-TREE-PROBABILITY). The text above is kept. The section is not checked by the JSON schema, so the checks are Forge's own (`OptionDefinition::validate`, `src/real_options/config.rs`, run by every surface through `RealOptionsEngine::new`), and each names the option and the field.

1. **`monte_carlo_iterations` is refused, whatever its value.** `method: monte_carlo` is a binomial tree of 200 steps that no number of iterations changes, so a key that did nothing now says so (`MONTE_CARLO_ITERATIONS_REFUSED`); for a tree of another size, write `method: binomial` and `binomial_steps`.
2. **A missing or impossible input is refused.** A missing `exercise_cost` (defer, expand, contract: the saving), `salvage_value` (abandon) or `max_deferral` (defer; 0 invests now); an `exercise_cost`, `salvage_value` or `max_deferral` below 0 or not finite; an `expansion_factor` below 1 (1 is an expansion by nothing, worth 0, and stays valued); a `contraction_factor` outside 0 to 1; two options of one name. The factors keep their defaults, 1.5 and 0.5. With no spread of outcomes (a life of 0) Black-Scholes is the payoff on the forward, never NaN.
3. **The tree is centred on the forward where Cox-Ross-Rubinstein would leave 0 to 1.** The up probability p = (e^((r - q) dt) - d) / (u - d) leaves [0, 1] whenever sigma sqrt(dt) < |r - q| dt (a volatility below 1.6% at 5% over 10 years and 100 steps; ordinary inputs at 1 or 2 steps), and the old tree printed 0.0, 5.6E101 or a wrong value there. `src/real_options/binomial.rs` stays Cox-Ross-Rubinstein wherever p is a probability, so the textbook trees still agree; elsewhere u = e^((r - q) dt + sigma sqrt(dt)), d = e^((r - q) dt - sigma sqrt(dt)) and p = 1 / (1 + e^(sigma sqrt(dt))), always in (0, 1/2], which is the deterministic path at no volatility and agrees with Black-Scholes. Held by figures from outside Forge, worked by hand (a defer of 10 years at volatility 0.01 is 100 - 100 e^(-0.5) = 39.3469), in `a_tree_whose_probability_would_leave_0_to_1_values_the_option` and `a_defer_at_a_low_volatility_is_worth_waiting_to_the_end`.

