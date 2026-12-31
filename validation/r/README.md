# Validation against R (forge-e2e-r)

Forge's Monte Carlo, bootstrap, decision trees, real options and other analytics are only worth something if another implementation agrees. This suite runs each one on a fixed seed and compares the answer with R, using R's own packages, within a stated tolerance.

## Philosophy

**Forge is NEVER the authority.**

All tests validate forge against R, the gold-standard for statistical computing.
If forge disagrees with R, forge has a bug.

This is one of the validation suites of [Forge](../..), in `validation/r`; the others are [forge-e2e-gnumeric](../gnumeric) and, for games, [validation/games](../games). Until 2026-11-12 it was the [forge-e2e-r](https://github.com/mollendorff-ai/forge-e2e-r) repository, now archived, whose history is in this repository's history (ADR-057). It has no version of its own and is not published; Forge's Validation workflow runs it against the build of the same commit. A pull request that changes or removes an expected value here says `changes expected values` in its title (CONTRIBUTING.md).

## What It Tests

| Category | Tests | R Packages |
|----------|-------|------------|
| Monte Carlo | 12 distribution tests | stats, mc2d |
| Bootstrap | Confidence intervals | boot |
| Bayesian Networks | Inference, belief propagation | bnlearn |
| Decision Trees | Expected monetary value | data.tree |
| Real Options | Black-Scholes, binomial | derivmkts |
| Tornado | Sensitivity analysis | base R |
| Scenarios | Probability-weighted | base R |
| Variance | Budget vs actual | base R |
| Breakeven | Unit economics | base R |
| Sampling | Discrete, Latin hypercube, correlated inputs, on Forge's draws | stats |
| Value of information | EVPI and each input's value (ADR-083), on Forge's own draws | voi, mgcv |

### What actually runs

`cargo run --release -- --all` loads the 106 specs in `tests/analytics` (a file that loads none fails the run) and compares Forge with R for 101 of them: Monte Carlo 12 of 12, scenarios, variance and break-even 12 of 12, sampling 11 of 11, bootstrap 13 of 13, tornado 7 of 8, sensitivity 6 of 10, decision trees 10 of 10, real options 15 of 15, Bayesian networks 10 of 10, value of information 5 of 5. The decision tree runner needs the R package `data.tree` and the Bayesian runner needs `bnlearn`; without them those tests error. The real options validator uses `derivmkts` when it is installed, as a second independent price. `--expected-only` compares decision trees, real options and Bayesian networks with the expected values written in the spec instead of running R, and the summary says so. The other 5 specs are skipped, each with its reason: Forge has no elasticity command, and rejects one-point ranges. Real options are compared on price only: Forge's command does not print Greeks. The value of information runner has Forge write its draws (`forge simulate --draws`) and R read them: the EVPI must equal `voi::evpi`, and each input's value Forge's method written again in R, both within 1e-11 of the largest objective of a draw (R adds in extended precision, and Forge's JSON has 15 significant digits); each input's value must also be within three of its standard errors of `voi::evppi(method = "gam")`. It needs R's `voi`, and `--expected-only` skips it. The sampling runner (`sampling.yaml`) reads Forge's draws in the same way, for models of several inputs: `MC.Discrete`, Latin hypercube sampling (Forge's default, which the Monte Carlo specs do not use) and `monte_carlo: correlations:`. Each input's draws must pass the Kolmogorov-Smirnov test against its distribution as R's `pnorm`, `punif`, `pbeta` and `plnorm` have it (the chi-squared test of the counts for a discrete input) at p ≥ 0.001; under a Latin hypercube an input in no correlation must have one draw in each stratum of 1/n, and a discrete input's count of draws up to each value (in the values' order) must be within 1 of n times its cumulative probability; a correlated pair's rank correlation must be the Gaussian copula's, (6/π) asin(ρ/2), and two normal inputs' linear correlation ρ, within four standard errors; the output's mean, standard deviation, extremes and percentiles (R's `quantile` type 7), and each input's rank correlation with it, must be what R works out from the same draws, within 1e-12 of the output's largest value. Bootstrap, tornado and sensitivity need a Forge build with machine-readable `--output` (forge PR #27). The scenarios, variance and break-even runner (`commands_validator.R`) has R work out each answer from the spec's own figures: the weighted mean `sum(p * x)`, the chance of a positive output and the range of `forge scenarios`; the variance and percent `(actual - budget) / abs(budget)` and the alerts of `forge variance` (no figure on the threshold itself); and the roots `uniroot()` finds for `forge break-even`, on a linear output and on a hump with two roots, each found within the bounds given to Forge.

`validators/r/math_validator.R`, `date_validator.R` and `financial_validator.R` run each formula through `forge calculate` and compare the result with R. They need `FORGE_BIN` set (or `forge` on the PATH) and stop with exit code 2 if Forge cannot be found. Where R and Excel differ, the reference is Excel: `ROUND` rounds half away from zero and `NETWORKDAYS` counts both end dates.

### Which checks call Forge

`validators/r/run_all.sh` runs six validators. Three of them send formulas through `forge calculate` and compare the result with R: math (48 checks), date (40) and financial (31), 119 checks in all. These are the 119 that VALIDATION.md in the Forge repository reports. The other three (bootstrap, distribution and Monte Carlo) check R's own output and do not call Forge, and the script's summary counts them as well, so it prints a larger total (136 when I ran it). The Forge comparison for bootstrap and the distributions is done by the analytics runner (`cargo run --release -- --all`) described above.

### Its own tests

The suite is code, so AGENTS.md's rules hold for it: `cargo llvm-cov -p mollendorff-forge-e2e-r` reports 100% of lines, functions and regions, and the Repository checks job of `ci.yml` fails below that. Its tests run the runners in-process with shell scripts standing in for Forge and for Rscript (`--rscript` names the R program, `--binary` Forge), so they need neither; `main` is covered by the job running the built program once. The Monte Carlo runner is `src/monte_carlo.rs`, the command line `src/cli.rs`, and each analytics category a file of `src/analytics/`.

### Versioning

The suite is part of Forge's repository (ADR-057) and has no releases of its own. Forge's Validation workflow (`.github/workflows/validation.yml`) runs it at the same commit as the Forge it checks: on pull requests that change the source, a suite or `Cargo.toml`, on main after a merge, and weekly. A change here that goes with a Forge change is made in the same pull request.

## Requirements

### Forge Binary

```bash
# Option 1: build Forge at the root of this repository (auto-detected as ../../target/release/forge)
(cd ../.. && cargo build --release)

# Option 2: set the environment variable (the R function validators need it)
export FORGE_BIN=/path/to/forge
```

### R Installation

```bash
# macOS
brew install r

# Ubuntu/Debian
apt install r-base

# Fedora/RHEL
dnf install R
```

### R Packages

```bash
# Core packages (required)
Rscript -e 'install.packages(c("jsonlite", "boot", "mc2d"))'

# Optional packages (for full test coverage)
Rscript -e 'install.packages(c("bnlearn", "data.tree", "derivmkts"))'

# Or use the installer script
Rscript validators/r/install_deps.R
```

## Usage

```bash
# Run all tests
FORGE_BIN=/path/to/forge cargo run --release -- --all

# Run specific test file
cargo run --release -- --tests tests/analytics/monte_carlo.yaml

# Run specific test directory
cargo run --release -- --tests tests/analytics --all

# With verbose output
cargo run --release -- --all --verbose
```

## How It Works

```text
┌─────────────────────────────────────────────────────────────────┐
│                         Test Execution                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   1. Load YAML test spec                                        │
│      └── distribution, params, seed, iterations                 │
│                                                                 │
│   2. Run forge command                                          │
│      └── forge simulate → JSON output                           │
│                                                                 │
│   3. Run R validator                                            │
│      └── Rscript validator.R → R reference results              │
│                                                                 │
│   4. Compare statistics                                         │
│      ├── Mean: 1% tolerance                                     │
│      ├── Std: 5% tolerance                                      │
│      ├── Percentiles: 2% tolerance                              │
│      └── KS test: p > 0.05                                      │
│                                                                 │
│   5. Report Pass/Fail                                           │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## Project Structure

```text
validation/r/
├── src/
│   ├── main.rs           # CLI test runner
│   ├── lib.rs            # Library exports
│   ├── analytics.rs      # The analytics specs and how each is compared
│   ├── cli_runner.rs     # Forge binary orchestration
│   ├── r_validator.rs    # R process management
│   ├── types.rs          # Test specifications
│   ├── value_of_information.rs # ADR-083's figures against voi
│   └── stats.rs          # Statistical comparison
│
├── tests/analytics/      # YAML test specifications
│   ├── monte_carlo.yaml  # 12 distribution tests
│   ├── bootstrap.yaml    # Confidence intervals
│   ├── bayesian.yaml     # Bayesian networks
│   ├── decision_trees.yaml
│   ├── real_options.yaml
│   ├── tornado.yaml
│   ├── value_of_information.yaml
│   ├── value_of_information/   # its models, files of their own
│   ├── sensitivity.yaml
│   ├── scenarios.yaml
│   ├── variance.yaml
│   └── breakeven.yaml
│
└── validators/r/         # R validation scripts (and run_all.sh)
    ├── monte_carlo_validator.R
    ├── bootstrap_validator.R
    ├── bayesian_validator.R
    ├── decision_tree_validator.R
    ├── real_options_validator.R
    ├── tornado_validator.R
    ├── sensitivity_validator.R
    ├── value_of_information_validator.R
    ├── distribution_validator.R
    ├── financial_validator.R
    ├── math_validator.R
    ├── date_validator.R
    ├── forge_helper.R
    ├── run_all.sh
    └── install_deps.R
```

## Test YAML Format

```yaml
_forge_version: "1.0.0"
_r_validator: "monte_carlo_validator.R"

tests:
  normal_standard:
    distribution: normal
    params:
      mean: 100
      sd: 15
    seed: 42
    iterations: 10000
    r_expected:
      mean: 99.6126336002
      std: 15.0378185524
      percentiles:
        "5": 75.3192593056
        "50": 99.8029873351
        "95": 123.0023063276
    tolerance:
      mean: 0.01
      std: 0.05
      percentiles: 0.02
```

## Tolerance Rationale

| Statistic | Tolerance | Rationale |
|-----------|-----------|-----------|
| Mean | 1% | Central tendency converges quickly |
| Std | 5% | Variance estimates have higher variance |
| Percentiles | 2% | Tail estimates need more samples |
| KS test | p > 0.05 | Standard significance level |

These tolerances account for:

- Random sampling variation (even with same seed, implementation may differ)
- Floating-point precision differences
- Algorithm variations between implementations

## Development

```bash
# Build
cargo build --release

# Run tests
cargo test

# Lint
cargo clippy -- -D warnings

# Format
cargo fmt
```

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option, as Forge is.
