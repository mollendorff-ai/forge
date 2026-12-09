# Stability

What Forge promises once it leaves beta, and what it does not. Forge is at a release candidate (v10.0.0-rc.47); this page is the promise the stable release will make, so that "stable" means something specific. The release candidate is meant to behave as described here; where it does not, that is a bug to report.

## What stable promises

1. **No silent wrong answers.** If Forge cannot compute something it returns an error, never a plausible-looking number. A wrong result in a documented function is a bug and is fixed in a patch release with a test.
2. **The model format is versioned.** A YAML model with a given `_forge_version` keeps working in every later 10.x release. A change that would break existing models needs a new major version and a documented migration. This covers the names a calculation gives and the keys that state them: a game's results (`<game>.equilibrium_<k>.…`), a Bayesian network's queries (`queries`, each with `node` and `evidence`) and their results (`bayesian_network.<query>.<state>`), and `expect` (a top-level section from 5.6.0, and a key of a scenario).
3. **Commands and flags are kept.** The commands in the README (`validate`, `calculate`, `audit`, `export`, `import`, `report`, `sensitivity`, `goal-seek`, `break-even`, `variance`, `simulate`, `scenarios`, `decision-tree`, `real-options`, `tornado`, `bootstrap`, `bayesian`) and their documented flags are not removed or renamed within 10.x. Wording of messages and the order of lines in human-readable output may change.
4. **Same input, same output.** Results and output order are deterministic. Simulations with a `seed` give the same numbers on every run on the same version.
5. **Semantic versioning.** Patch releases fix bugs, minor releases add features, major releases may break the points above. Every release has a changelog entry.
6. **Checks stay in CI.** The unit tests run on every change. The Gnumeric, R and games suites run weekly and on any change to the dependencies or the workflow; a failing suite blocks a stable release.

## What stable does not promise

- **Excel itself.** Formulas are compared with Gnumeric, LibreOffice and R, and the Excel export is recalculated by Gnumeric or LibreOffice, not by Excel. Real Excel was checked by hand in six rounds (18 financial and date results on 2026-11-06, 40 edge formulas on 2026-11-14, 10 more on 2026-11-15, 13 comparisons and 69 sums near zero on 2026-11-18, `XNPV` and `XIRR` with a date before the first on 2026-11-19; see [VALIDATION.md](../VALIDATION.md)); it is not repeated automatically. A number typed in a formula keeps every digit in Forge, where Excel keeps 15.
- **Everything in the analytics is checked.** 87 of 94 analytics specs are compared with R; the exponential distribution, the elasticity command, one-point ranges and an input with equal low and high are not covered. Real options are compared on price only.
- **A tournament to the last digit of a sample, or every equilibrium of a degenerate game.** A tournament's exact values are compared with the axelrod library's average of seeded matches, within 4.5 standard errors. In a game with a tie, the mixed equilibria listed may not be all of them; the report says so, and the games suite checks that it does.
- **Numbers to the last digit.** Floating-point results can differ from other engines in the last digits; the suites use tolerances (listed in VALIDATION.md).
- **Financial, legal or tax advice.** Check results that matter independently.
- **Support.** Forge has one maintainer and no known current users (one outside contributor used it for a few weeks in 2026 and paused his project). Fixes are made as time allows.
- **Security of untrusted models.** Forge is meant for models you wrote or trust.

## What blocks the first stable release

- A release candidate published for at least two weeks with no open report of a wrong answer. A new wrong answer found in that time, whether a user reports it or Forge's own audit finds it ([ADR-090](architecture/ADR-090-WHO-CHECKS-AN-ANSWER-IS-NOT-WHO-WROTE-IT.md)), is fixed, released as a new candidate, and the two weeks start again.
- The Gnumeric, R and games suites green on the release commit.
- No open report of a wrong answer.
