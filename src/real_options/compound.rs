//! A compound real option: an investment made in stages (ADR-096)
//!
//! A pilot that costs K1 by t1 opens the right to build the plant for K2 by
//! t2; stopping after a stage loses what was spent on it and nothing more.
//! `black_scholes` values two stages, each started exactly at its date, by
//! Geske's (1979) formula, as `QuantLib`'s `AnalyticCompoundOptionEngine`
//! does; `binomial` values any number of stages on the tree of the other
//! kinds, each startable at any step up to its date.

use super::binomial::BinomialTree;
use super::black_scholes::BlackScholes;
use super::config::UnderlyingConfig;
use crate::core::array_calculator::evaluator::standard_cdf;
use serde::{Deserialize, Serialize};

/// One stage of a compound option
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// What starting the stage costs
    pub cost: f64,
    /// The latest date, in years from now, by which the stage can start
    pub at: f64,
}

impl Stage {
    /// A stage that costs `cost` and starts by year `at`
    #[must_use]
    pub const fn new(cost: f64, at: f64) -> Self {
        Self { cost, at }
    }
}

/// How a file writes a compound's stages, for the messages that ask for them
pub const STAGES_EXAMPLE: &str = "stages: [{cost: 2000000, at: 1}, {cost: 8000000, at: 3}], \
each stage's cost and the latest year it can start, the last one buying the project";

/// Check a compound's stages against the underlying's horizon
///
/// # Errors
///
/// Names the option: fewer than two stages, a cost or a date below 0 or not
/// a number, dates that do not rise, a last date past `time_horizon`.
pub fn check_stages(name: &str, stages: &[Stage], time_horizon: f64) -> Result<(), String> {
    if stages.len() < 2 {
        return Err(format!(
            "Option '{name}': a compound needs two stages or more, and has {}; \
             a single stage is a defer (type: defer, with exercise_cost and max_deferral)",
            stages.len()
        ));
    }
    let mut before: Option<f64> = None;
    for (n, stage) in (1..).zip(stages) {
        for (field, v) in [("cost", stage.cost), ("at", stage.at)] {
            if !v.is_finite() || v < 0.0 {
                return Err(format!(
                    "Option '{name}': stage {n}'s {field} is {v}, and it is a number of 0 or more"
                ));
            }
        }
        if let Some(previous) = before.filter(|&b| stage.at <= b) {
            return Err(format!(
                "Option '{name}': stage {n} is at {}, not after stage {}'s {previous}: \
                 the dates rise strictly, each stage starting after the one before it",
                stage.at,
                n - 1
            ));
        }
        before = Some(stage.at);
    }
    let last = stages[stages.len() - 1].at;
    if last > time_horizon {
        return Err(format!(
            "Option '{name}': the last stage is at {last}, past the underlying's \
             time_horizon of {time_horizon}"
        ));
    }
    Ok(())
}

/// A European call on the project, as Black-Scholes values it
fn call(u: &UnderlyingConfig, spot: f64, strike: f64, maturity: f64) -> f64 {
    BlackScholes::new(spot, strike, u.risk_free_rate, u.volatility, maturity)
        .with_dividend_yield(u.dividend_yield)
        .call_price()
}

/// The chance that two standard normals of correlation `rho` are below `a`
/// and `b`: `owens-t` gives the chance that they are above `x` and `y`
fn below_both(a: f64, b: f64, rho: f64) -> f64 {
    owens_t::biv_norm(-a, -b, rho)
}

/// The project's value at `t1` at which the second stage, a call struck at
/// `k2` with `tau` to run, is worth `k1`: found by bisection, as the call
/// rises with the project's value
fn critical_value(u: &UnderlyingConfig, k1: f64, k2: f64, tau: f64) -> f64 {
    // Doubling from 1 reaches any finite cost: the call is worth at least
    // the project's forward less the strike
    let mut high = 1.0;
    for _ in 0..2048 {
        if call(u, high, k2, tau) >= k1 {
            break;
        }
        high *= 2.0;
    }
    let mut low = 0.0;
    for _ in 0..200 {
        let middle = f64::midpoint(low, high);
        // Where the call is worth exactly k1 either half holds the root
        match call(u, middle, k2, tau).total_cmp(&k1) {
            std::cmp::Ordering::Less => low = middle,
            _ => high = middle,
        }
    }
    f64::midpoint(low, high)
}

/// Geske's value of two stages, each started exactly at its date
///
/// C = S e^(-q t2) M(a1, b1; rho) - K2 e^(-r t2) M(a2, b2; rho)
///     - K1 e^(-r t1) N(a2), with rho = sqrt(t1 / t2),
/// a1 = (ln(S / S*) + (r - q + sigma^2 / 2) t1) / (sigma sqrt(t1)),
/// a2 = a1 - sigma sqrt(t1), b1 and b2 the same with K2 and t2, and S* the
/// project's value at t1 at which the second stage is worth K1. A first stage
/// at 0 is decided now: the second stage's call less K1, or nothing.
#[must_use]
pub fn geske(u: &UnderlyingConfig, first: Stage, second: Stage) -> f64 {
    let (s, sigma, r, q) = (
        u.current_value,
        u.volatility,
        u.risk_free_rate,
        u.dividend_yield,
    );
    let (k1, t1, k2, t2) = (first.cost, first.at, second.cost, second.at);
    if t1 <= 0.0 {
        return (call(u, s, k2, t2) - k1).max(0.0);
    }
    let critical = critical_value(u, k1, k2, t2 - t1);
    let rho = (t1 / t2).sqrt();
    let drift = 0.5f64.mul_add(sigma * sigma, r - q);
    let a1 = drift.mul_add(t1, (s / critical).ln()) / (sigma * t1.sqrt());
    let a2 = sigma.mul_add(-t1.sqrt(), a1);
    let b1 = drift.mul_add(t2, (s / k2).ln()) / (sigma * t2.sqrt());
    let b2 = sigma.mul_add(-t2.sqrt(), b1);
    let project = s * (-q * t2).exp() * below_both(a1, b1, rho);
    let plant = k2 * (-r * t2).exp() * below_both(a2, b2, rho);
    let pilot = k1 * (-r * t1).exp() * standard_cdf(a2);
    (project - plant - pilot).max(0.0)
}

/// The step on a tree of `steps` steps to `last` nearest to the date `at`
fn step_of(at: f64, last: f64, steps: u16) -> u16 {
    let step = (at / last * f64::from(steps)).round();
    // `at` is from 0 to `last`, so the step is from 0 to `steps`
    num_traits::cast(step).unwrap_or(steps)
}

/// The stages valued on a tree of `steps` steps to the last stage's date
///
/// Each stage can start at any step up to its date, once the stage before it
/// has started, and several at one step; one not started by its date is
/// lost. Working back, at each node and from the last stage to the first, a
/// stage is worth the larger of waiting and starting it: the next stage's
/// value at that node (the project's, after the last) less its cost.
#[must_use]
pub fn on_tree(u: &UnderlyingConfig, stages: &[Stage], steps: u16) -> f64 {
    let last = stages[stages.len() - 1].at;
    let tree = BinomialTree::new(
        u.current_value,
        0.0,
        u.risk_free_rate,
        u.volatility,
        last,
        steps,
    )
    .with_dividend_yield(u.dividend_yield);
    let lattice = tree.lattice();
    let disc = tree.discount();
    let dates: Vec<u16> = stages.iter().map(|s| step_of(s.at, last, steps)).collect();
    let nodes = usize::from(steps) + 1;
    let mut values = vec![vec![0.0; nodes]; stages.len()];
    for step in (0..=steps).rev() {
        for i in 0..=step {
            let at = usize::from(i);
            let mut next = tree.spot_at(&lattice, i, step - i);
            for (k, stage) in stages.iter().enumerate().rev() {
                let wait = if step == steps {
                    0.0
                } else {
                    disc * lattice
                        .p
                        .mul_add(values[k][at + 1], (1.0 - lattice.p) * values[k][at])
                };
                values[k][at] = if step <= dates[k] {
                    wait.max(next - stage.cost)
                } else {
                    0.0
                };
                next = values[k][at];
            }
        }
    }
    values[0][0]
}

#[cfg(test)]
mod compound_tests {
    use super::*;

    /// E-REAL-OPTIONS-COMPOUND-WRONG's project: 12M, 30%, r 5%, q 2%, 3 years
    fn plant() -> UnderlyingConfig {
        UnderlyingConfig::new(12_000_000.0, 0.30, 0.05, 3.0).with_dividend_yield(0.02)
    }

    fn two(k1: f64, t1: f64, k2: f64, t2: f64) -> [Stage; 2] {
        [Stage::new(k1, t1), Stage::new(k2, t2)]
    }

    /// Geske's formula worked to 30 digits in Python's mpmath, its
    /// bivariate normal by quadrature of its definition and S* by
    /// `findroot` (`ADR-096`'s session, 2026-12-17). `QuantLib` 1.44's
    /// `AnalyticCompoundOptionEngine` agrees within 2 dollars on the
    /// whole-year cases (2,654,566.79, 710,917.34, 2,750,410.77, 3,239,833.46
    /// and 986,318.55: its bivariate normal is Drezner's of 1978), and the
    /// investigator's figures were `QuantLib`'s (2,654,567 and 710,917)
    #[test]
    fn geske_is_the_formula_worked_to_30_digits() {
        let cases = [
            (5e6, 1.0, 5e6, 3.0, 0.02, 2_654_565.606_086_28),
            (5e6, 1.0, 10e6, 3.0, 0.02, 710_916.798_840_748),
            (1e6, 1.0, 10e6, 3.0, 0.02, 2_750_412.294_086_84),
            (2e6, 0.5, 8e6, 2.0, 0.02, 2_656_261.762_801_29),
            (5e6, 1.0, 5e6, 3.0, 0.0, 3_239_832.092_730_18),
            (5e6, 1.0, 10e6, 3.0, 0.0, 986_317.633_971_68),
            (2e6, 0.5, 8e6, 2.0, 0.0, 3_068_258.485_454_72),
        ];
        for (k1, t1, k2, t2, q, want) in cases {
            let u = plant().with_dividend_yield(q);
            let [first, second] = two(k1, t1, k2, t2);
            let got = geske(&u, first, second);
            assert!(
                (got - want).abs() < 1e-3,
                "{k1} at {t1}, {k2} at {t2}, q {q}: {got} against {want}"
            );
        }
    }

    /// The edges, each worked by hand: a free first stage is the second
    /// stage's call; a first stage decided now is that call less its cost; a
    /// free second stage makes the first a call on the project; a first
    /// stage dearer than the second could ever be worth is worth nothing
    #[test]
    fn geske_at_its_edges() {
        let u = plant();
        let call_k2 = call(&u, 12e6, 8e6, 3.0);
        let [first, second] = two(0.0, 1.0, 8e6, 3.0);
        assert!((geske(&u, first, second) - call_k2).abs() < 0.01);
        let [first, second] = two(1e6, 0.0, 8e6, 3.0);
        assert!((geske(&u, first, second) - (call_k2 - 1e6)).abs() < 1e-6);
        let [first, second] = two(20e6, 0.0, 8e6, 3.0);
        assert!(geske(&u, first, second).abs() < f64::EPSILON);
        // A free plant: at t1 the second stage is the project less its yield
        // to t2, S e^(-q (t2 - t1)), so the first is a call on that
        let [first, second] = two(5e6, 1.0, 0.0, 3.0);
        let shrunk = UnderlyingConfig {
            current_value: 12e6 * (-0.02f64 * 2.0).exp(),
            ..plant()
        };
        let want = call(&shrunk, shrunk.current_value, 5e6, 1.0);
        assert!((geske(&u, first, second) - want).abs() < 0.01);
        let [first, second] = two(1e12, 1.0, 8e6, 3.0);
        assert!(geske(&u, first, second).abs() < 1e-6);
    }

    /// With no dividend yield no stage starts before its date, so the tree
    /// converges to Geske's figure (mpmath's, above); at 2,000 steps it is
    /// within 0.05% of it, and at 99 within 0.5%
    #[test]
    fn with_no_yield_the_tree_is_geskes_within_its_error() {
        let u = plant().with_dividend_yield(0.0);
        for (k1, t1, k2, t2, want) in [
            (5e6, 1.0, 5e6, 3.0, 3_239_832.09),
            (5e6, 1.0, 10e6, 3.0, 986_317.63),
            (2e6, 0.5, 8e6, 2.0, 3_068_258.49),
        ] {
            let stages = two(k1, t1, k2, t2);
            let fine = on_tree(&u, &stages, 2000);
            assert!((fine - want).abs() / want < 5e-4, "{fine} against {want}");
            let coarse = on_tree(&u, &stages, 99);
            assert!(
                (coarse - want).abs() / want < 5e-3,
                "{coarse} against {want}"
            );
        }
    }

    /// With a yield, starting early can pay, so the tree is at least Geske's
    /// (to its error), and no staging of 10M is worth more than the right to
    /// build for 10M at any time in the three years: `QuantLib`'s CRR tree of
    /// 2,000 steps, 3,659,235 (E-REAL-OPTIONS-COMPOUND-WRONG)
    #[test]
    fn with_a_yield_the_tree_is_between_geske_and_the_whole_call() {
        let u = plant();
        let staged = on_tree(&u, &two(5e6, 1.0, 5e6, 3.0), 1000);
        assert!(staged > 2_654_565.61 * 0.999, "{staged}");
        assert!(staged < 3_659_235.0, "{staged}");
    }

    /// A stage dated now is decided now; two stages that fall on one step can
    /// start together; a stage too dear to start is worth nothing
    #[test]
    fn the_tree_at_its_edges() {
        let u = plant();
        let american = BinomialTree::new(12e6, 8e6, 0.05, 0.30, 3.0, 300)
            .with_dividend_yield(0.02)
            .call_price(super::super::binomial::OptionStyle::American);
        let now = on_tree(&u, &two(1e6, 0.0, 8e6, 3.0), 300);
        assert!((now - (american - 1e6)).abs() < 1e-6, "{now} {american}");
        let free = on_tree(&u, &two(0.0, 0.0, 8e6, 3.0), 300);
        assert!((free - american).abs() < 1e-6, "{free} {american}");
        // Two stages on one step of a tree of 2 steps: the pilot and the
        // plant both by step 1 of 2 (at 1.4 and 1.6 of 3 years) and nothing
        // after, worked by hand on the same tree
        let three = [
            Stage::new(1e6, 1.4),
            Stage::new(2e6, 1.6),
            Stage::new(1e12, 3.0),
        ];
        assert!(on_tree(&u, &three, 2).abs() < f64::EPSILON);
        let dear = on_tree(&u, &two(1e6, 1.0, 1e12, 3.0), 50);
        assert!(dear.abs() < f64::EPSILON);
    }

    /// Three stages: a free middle stage adds nothing, so the value is the
    /// two-stage value of the others
    #[test]
    fn a_free_middle_stage_changes_nothing() {
        let u = plant();
        let two_stages = on_tree(&u, &two(2e6, 1.0, 8e6, 3.0), 300);
        let three = [
            Stage::new(2e6, 1.0),
            Stage::new(0.0, 2.0),
            Stage::new(8e6, 3.0),
        ];
        let three_stages = on_tree(&u, &three, 300);
        assert!(three_stages <= two_stages + 1e-6);
        assert!((three_stages - two_stages).abs() / two_stages < 0.02);
    }

    #[test]
    fn each_bad_stage_is_refused_naming_it() {
        let check = |stages: &[Stage]| check_stages("p", stages, 3.0);
        assert_eq!(check(&two(1.0, 1.0, 2.0, 3.0)), Ok(()));
        assert_eq!(check(&two(1.0, 0.0, 2.0, 3.0)), Ok(()));
        let cases: [(&[Stage], &str); 6] = [
            (
                &[Stage::new(1.0, 1.0)],
                "a compound needs two stages or more, and has 1; a single stage is a defer (type: defer, with exercise_cost and max_deferral)",
            ),
            (
                &two(-1.0, 1.0, 2.0, 3.0),
                "stage 1's cost is -1, and it is a number of 0 or more",
            ),
            (
                &two(1.0, 1.0, f64::NAN, 3.0),
                "stage 2's cost is NaN, and it is a number of 0 or more",
            ),
            (
                &two(1.0, -0.5, 2.0, 3.0),
                "stage 1's at is -0.5, and it is a number of 0 or more",
            ),
            (
                &two(1.0, 2.0, 2.0, 2.0),
                "stage 2 is at 2, not after stage 1's 2: the dates rise strictly, each stage starting after the one before it",
            ),
            (
                &two(1.0, 1.0, 2.0, 3.5),
                "the last stage is at 3.5, past the underlying's time_horizon of 3",
            ),
        ];
        for (stages, words) in cases {
            assert_eq!(check(stages), Err(format!("Option 'p': {words}")));
        }
        assert!(check(&[]).unwrap_err().contains("has 0"));
    }

    #[test]
    fn a_step_is_the_nearest_to_its_date() {
        assert_eq!(step_of(1.0, 3.0, 100), 33);
        assert_eq!(step_of(3.0, 3.0, 100), 100);
        assert_eq!(step_of(0.0, 3.0, 100), 0);
        assert_eq!(step_of(f64::NAN, 3.0, 100), 100);
    }
}
