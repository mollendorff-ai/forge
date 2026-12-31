//! A switch real option: the right to run the project in another mode
//! (ADR-096)
//!
//! Each mode is worth what its cash flows are worth, and the two move
//! together as far as their correlation says. `binomial` values switching,
//! once or back and forth, at a cost each way, on Rubinstein's (1994)
//! two-value tree (Kulatilaka 1988); `black_scholes` values a single free
//! switch at the horizon by Margrabe's (1978) formula, as `QuantLib`'s
//! `AnalyticEuropeanMargrabeEngine` does.

use super::black_scholes::BlackScholes;
use super::config::UnderlyingConfig;
use serde::{Deserialize, Serialize};

/// The most steps a switch's tree may have: its work grows with their cube
pub const MOST_SWITCH_STEPS: u16 = 1000;

/// [`MOST_SWITCH_STEPS`] as a message writes it
pub const MOST_SWITCH_STEPS_WRITTEN: &str = "1,000";

/// The mode a switch option can run the project in instead
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchTo {
    /// What the project is worth now when run in this mode
    pub current_value: f64,
    /// Annual volatility of that value
    pub volatility: f64,
    /// Correlation of that value with the underlying's
    pub correlation: f64,
    /// The share of that value paid out each year (continuous)
    #[serde(default)]
    pub dividend_yield: f64,
}

impl SwitchTo {
    /// The other mode, paying nothing out
    #[must_use]
    pub const fn new(current_value: f64, volatility: f64, correlation: f64) -> Self {
        Self {
            current_value,
            volatility,
            correlation,
            dividend_yield: 0.0,
        }
    }

    /// The other mode, paying out `yield_rate` of its value a year
    #[must_use]
    pub const fn with_dividend_yield(mut self, yield_rate: f64) -> Self {
        self.dividend_yield = yield_rate;
        self
    }

    /// Check the other mode's inputs
    ///
    /// # Errors
    ///
    /// Names the option and the field: a value of 0 or less, a volatility
    /// outside (0, 2], a correlation outside [-1, 1], a yield outside [0, 1].
    pub fn check(&self, name: &str) -> Result<(), String> {
        let fields = [
            (
                "current_value",
                self.current_value,
                self.current_value > 0.0 && self.current_value.is_finite(),
                "more than 0",
            ),
            (
                "volatility",
                self.volatility,
                self.volatility > 0.0 && self.volatility <= 2.0,
                "over 0 and at most 2 (200%)",
            ),
            (
                "correlation",
                self.correlation,
                (-1.0..=1.0).contains(&self.correlation),
                "from -1 to 1",
            ),
            (
                "dividend_yield",
                self.dividend_yield,
                (0.0..=1.0).contains(&self.dividend_yield),
                "from 0 to 1",
            ),
        ];
        for (field, value, good, what) in fields {
            if !good {
                return Err(format!(
                    "Option '{name}': switch_to's {field} is {value}, and it is {what}"
                ));
            }
        }
        Ok(())
    }
}

/// Margrabe's value of exchanging the project for the other mode, once, for
/// nothing, at the horizon
///
/// It is a Black-Scholes call on the other mode struck at
/// the project, the project's yield standing for the rate, at the volatility
/// of their ratio, sqrt(s1^2 + s2^2 - 2 rho s1 s2)
#[must_use]
pub fn margrabe(u: &UnderlyingConfig, other: &SwitchTo) -> f64 {
    let (s1, s2, rho) = (u.volatility, other.volatility, other.correlation);
    let spread = (2.0 * rho * s1)
        .mul_add(-s2, s1.mul_add(s1, s2 * s2))
        .max(0.0)
        .sqrt();
    BlackScholes::new(
        other.current_value,
        u.current_value,
        u.dividend_yield,
        spread,
        u.time_horizon,
    )
    .with_dividend_yield(other.dividend_yield)
    .call_price()
}

/// One value's moves on the two-value tree: its value now, its drift per
/// step, and the size of each of its two independent moves
struct Mover {
    now: f64,
    drift: f64,
    first: f64,
    second: f64,
    /// What it pays out over a step, as a share of its value
    paid: f64,
}

impl Mover {
    /// Its value after `ups` up moves of the first kind and `rights` of the
    /// second, in `step` steps
    fn at(&self, step: u16, ups: u16, rights: u16) -> f64 {
        let k = f64::from(step);
        let first = 2.0f64.mul_add(f64::from(ups), -k);
        let second = 2.0f64.mul_add(f64::from(rights), -k);
        self.now
            * self
                .second
                .mul_add(second, self.first.mul_add(first, self.drift * k))
                .exp()
    }
}

/// The value the right to switch adds to the project, on a tree of `steps`
/// steps over the horizon: switching to `other` costs `cost`, and back
/// `back` (`None`: never back)
///
/// Rubinstein's tree: the project's log moves sigma1 sqrt(dt) up or down,
/// the other's rho sigma2 sqrt(dt) with it and sqrt(1 - rho^2) sigma2
/// sqrt(dt) up or down apart, each of the four a quarter. Each drift makes
/// the value, discounted, plus what it pays out, worth today's value
/// exactly. Whoever runs a mode receives its yield; at each step, now and
/// the horizon included, the project may switch.
#[must_use]
pub fn on_tree(
    u: &UnderlyingConfig,
    other: &SwitchTo,
    cost: f64,
    back: Option<f64>,
    steps: u16,
) -> f64 {
    let dt = u.time_horizon / f64::from(steps);
    let root = dt.sqrt();
    let apart = other
        .correlation
        .mul_add(-other.correlation, 1.0)
        .max(0.0)
        .sqrt();
    let log_cosh = |x: f64| x.cosh().ln();
    let here = Mover {
        now: u.current_value,
        drift: (u.risk_free_rate - u.dividend_yield).mul_add(dt, -log_cosh(u.volatility * root)),
        first: u.volatility * root,
        second: 0.0,
        paid: 1.0 - (-u.dividend_yield * dt).exp(),
    };
    let (rho_move, apart_move) = (
        other.correlation * other.volatility * root,
        apart * other.volatility * root,
    );
    let there = Mover {
        now: other.current_value,
        drift: (u.risk_free_rate - other.dividend_yield)
            .mul_add(dt, -log_cosh(rho_move) - log_cosh(apart_move)),
        first: rho_move,
        second: apart_move,
        paid: 1.0 - (-other.dividend_yield * dt).exp(),
    };
    let disc = (-u.risk_free_rate * dt).exp();
    let side = usize::from(steps) + 1;
    // Runs the project here, and runs it there, at each node of a step
    let mut here_values = vec![0.0; side * side];
    let mut there_values = vec![0.0; side * side];
    for step in (0..=steps).rev() {
        for i in 0..=step {
            for j in 0..=step {
                let at = usize::from(i) * side + usize::from(j);
                let (v1, v2) = (here.at(step, i, j), there.at(step, i, j));
                let (first_mode, second_mode) = if step == steps {
                    (v1, v2)
                } else {
                    let ahead = |values: &[f64]| {
                        0.25 * (values[at]
                            + values[at + 1]
                            + values[at + side]
                            + values[at + side + 1])
                    };
                    (
                        disc.mul_add(ahead(&here_values), v1 * here.paid),
                        disc.mul_add(ahead(&there_values), v2 * there.paid),
                    )
                };
                here_values[at] = first_mode.max(second_mode - cost);
                there_values[at] = back.map_or(second_mode, |b| second_mode.max(first_mode - b));
            }
        }
    }
    here_values[0] - u.current_value
}

#[cfg(test)]
mod switch_tests {
    use super::*;

    /// The project of E-REAL-OPTIONS-COMPOUND-WRONG (12M, 30%, r 5%, q 2%, 3
    /// years) and another mode of 11M, 25%, correlation 0.6, yield 3%
    fn plant() -> UnderlyingConfig {
        UnderlyingConfig::new(12_000_000.0, 0.30, 0.05, 3.0).with_dividend_yield(0.02)
    }

    fn gas() -> SwitchTo {
        SwitchTo::new(11_000_000.0, 0.25, 0.6).with_dividend_yield(0.03)
    }

    /// `QuantLib` 1.44: `MargrabeOption` with `AnalyticEuropeanMargrabeEngine`
    /// (Actual/365, 1,095 days), 1,271,474.51
    #[test]
    fn margrabe_is_quantlibs_to_the_cent() {
        let got = margrabe(&plant(), &gas());
        assert!((got - 1_271_474.51).abs() < 0.01, "{got}");
    }

    /// With the two values perfectly correlated at one volatility, their
    /// ratio is certain: the switch pays the forward difference or nothing,
    /// worked by hand
    #[test]
    fn margrabe_with_a_certain_ratio_is_the_forward_difference() {
        let u = plant();
        let twin = SwitchTo::new(13_000_000.0, 0.30, 1.0).with_dividend_yield(0.01);
        let want = 13e6f64.mul_add((-0.03f64).exp(), -(12e6 * (-0.06f64).exp()));
        assert!((margrabe(&u, &twin) - want).abs() < 1e-6);
        let poorer = SwitchTo::new(10_000_000.0, 0.30, 1.0);
        assert!(margrabe(&u, &poorer).abs() < f64::EPSILON);
    }

    /// Once and for all, a switch is an American spread call max(V2 - V1 -
    /// cost, 0): `QuantLib` 1.44's `Fd2dBlackScholesVanillaEngine` (400 by 400
    /// by 400) gives 1,315,459.03 free and 1,129,317.25 at a cost of 500,000.
    /// The tree is within 0.3% of each at 400 steps
    #[test]
    fn once_and_for_all_it_is_quantlibs_american_spread_option() {
        let u = plant();
        for (cost, want) in [(0.0, 1_315_459.03), (500_000.0, 1_129_317.25)] {
            let got = on_tree(&u, &gas(), cost, None, 400);
            assert!(
                (got - want).abs() / want < 3e-3,
                "{cost}: {got} against {want}"
            );
        }
    }

    /// With no yields no switch is made before the horizon, so a free switch
    /// on the tree converges to Margrabe's European value
    #[test]
    fn with_no_yields_a_free_switch_is_margrabes() {
        let u = plant().with_dividend_yield(0.0);
        let other = gas().with_dividend_yield(0.0);
        let want = margrabe(&u, &other);
        let got = on_tree(&u, &other, 0.0, None, 300);
        assert!((got - want).abs() / want < 3e-3, "{got} against {want}");
    }

    /// A switch that never pays is worth exactly nothing on any tree: each
    /// value's drift makes it worth today's value with what it pays out
    #[test]
    fn a_switch_that_never_pays_is_worth_nothing() {
        let u = plant();
        let poor = SwitchTo::new(1.0, 0.25, 0.6).with_dividend_yield(0.03);
        for steps in [1, 2, 7, 50] {
            let got = on_tree(&u, &poor, 0.0, Some(0.0), steps);
            assert!(got.abs() < 1e-6, "{steps}: {got}");
        }
    }

    /// Switching back is worth something on top of switching once, and a
    /// switch back that costs more than any mode is worth is the same as none
    #[test]
    fn switching_back_adds_to_switching_once() {
        let u = plant();
        let once = on_tree(&u, &gas(), 300_000.0, None, 60);
        let both = on_tree(&u, &gas(), 300_000.0, Some(300_000.0), 60);
        let never = on_tree(&u, &gas(), 300_000.0, Some(1e12), 60);
        assert!(both > once * 1.01, "{both} {once}");
        assert!((never - once).abs() < 1e-6, "{never} {once}");
        // Dearer switching is worth less
        let dear = on_tree(&u, &gas(), 2_000_000.0, Some(2_000_000.0), 60);
        assert!(dear < both, "{dear} {both}");
    }

    /// A one-step tree worked by hand: four nodes a quarter each, and a free
    /// switch to whichever mode is worth more at each
    #[test]
    fn a_tree_of_one_step_by_hand() {
        let u = UnderlyingConfig::new(100.0, 0.2, 0.0, 1.0);
        let other = SwitchTo::new(100.0, 0.2, 0.0);
        // With no rate or yield and a correlation of 0, each value is 100
        // e^(-ln cosh 0.2 +- 0.2), the other's the same; the switch pays the
        // excess of the other over the project where it is positive: only
        // where the project went down and the other up, 100 e^(-ln cosh
        // 0.2) (e^0.2 - e^-0.2)
        let up = 0.2f64.exp() / 0.2f64.cosh();
        let down = (-0.2f64).exp() / 0.2f64.cosh();
        let want = 0.25 * 100.0 * (up - down);
        let got = on_tree(&u, &other, 0.0, None, 1);
        assert!((got - want).abs() < 1e-9, "{got} against {want}");
    }

    #[test]
    fn the_most_steps_are_written_as_they_are() {
        assert_eq!(
            MOST_SWITCH_STEPS_WRITTEN.replace(',', ""),
            MOST_SWITCH_STEPS.to_string()
        );
    }

    #[test]
    fn each_bad_input_of_the_other_mode_is_refused_naming_it() {
        assert_eq!(gas().check("g"), Ok(()));
        let cases = [
            (
                SwitchTo::new(0.0, 0.25, 0.6),
                "current_value is 0, and it is more than 0",
            ),
            (
                SwitchTo::new(f64::INFINITY, 0.25, 0.6),
                "current_value is inf, and it is more than 0",
            ),
            (
                SwitchTo::new(1.0, 0.0, 0.6),
                "volatility is 0, and it is over 0 and at most 2 (200%)",
            ),
            (
                SwitchTo::new(1.0, 2.5, 0.6),
                "volatility is 2.5, and it is over 0 and at most 2 (200%)",
            ),
            (
                SwitchTo::new(1.0, 0.25, 1.5),
                "correlation is 1.5, and it is from -1 to 1",
            ),
            (
                SwitchTo::new(1.0, 0.25, f64::NAN),
                "correlation is NaN, and it is from -1 to 1",
            ),
            (
                SwitchTo::new(1.0, 0.25, 0.6).with_dividend_yield(-0.01),
                "dividend_yield is -0.01, and it is from 0 to 1",
            ),
        ];
        for (other, words) in cases {
            assert_eq!(
                other.check("g"),
                Err(format!("Option 'g': switch_to's {words}"))
            );
        }
    }
}
