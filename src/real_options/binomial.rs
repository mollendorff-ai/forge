//! Binomial Tree Option Pricing
//!
//! Cox-Ross-Rubinstein binomial model for American and European options,
//! centred on the forward where its probability would leave [0, 1].
//! Supports early exercise and path-dependent features.
//! Unit tests check prices against `QuantLib` reference values.

/// Binomial tree model for option pricing
pub struct BinomialTree {
    /// Spot price (current value)
    pub spot: f64,
    /// Strike price (exercise cost)
    pub strike: f64,
    /// Risk-free rate (annual)
    pub rate: f64,
    /// Volatility (annual)
    pub volatility: f64,
    /// Time to maturity (years)
    pub maturity: f64,
    /// Number of time steps
    pub steps: u16,
    /// Dividend yield (continuous)
    pub dividend_yield: f64,
}

/// A tree's up and down moves and the probability of the up move
pub(super) struct Lattice {
    up: f64,
    down: f64,
    pub(super) p: f64,
}

/// Option style (American vs European)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionStyle {
    /// Can only exercise at expiry
    European,
    /// Can exercise anytime
    American,
}

impl BinomialTree {
    /// Create a new binomial tree model
    #[must_use]
    pub const fn new(
        spot: f64,
        strike: f64,
        rate: f64,
        volatility: f64,
        maturity: f64,
        steps: u16,
    ) -> Self {
        Self {
            spot,
            strike,
            rate,
            volatility,
            maturity,
            steps,
            dividend_yield: 0.0,
        }
    }

    /// Set dividend yield
    #[must_use]
    pub const fn with_dividend_yield(mut self, yield_rate: f64) -> Self {
        self.dividend_yield = yield_rate;
        self
    }

    /// Calculate time step
    fn dt(&self) -> f64 {
        self.maturity / f64::from(self.steps)
    }

    /// The tree's moves and its probability of an up move.
    ///
    /// Cox-Ross-Rubinstein's (u = e^(sigma sqrt(dt)), d = 1 / u, p =
    /// (e^((r - q) dt) - d) / (u - d)) wherever that p is a probability. It
    /// is not when sigma sqrt(dt) is below about |r - q| dt (a low volatility,
    /// a high rate or yield, few steps), and backward induction on it values
    /// nothing (E-REAL-OPTIONS-TREE-PROBABILITY): there the tree is centred on
    /// the forward instead, u = e^((r - q) dt + sigma sqrt(dt)), d = e^((r -
    /// q) dt - sigma sqrt(dt)), whose risk-neutral p = 1 / (1 + e^(sigma
    /// sqrt(dt))) is always in (0, 1/2] and whose limit at no volatility is
    /// the deterministic path. Both converge to the same Black-Scholes value.
    pub(super) fn lattice(&self) -> Lattice {
        let dt = self.dt();
        let jump = self.volatility * dt.sqrt();
        let drift = (self.rate - self.dividend_yield) * dt;
        let (up, down) = (jump.exp(), (-jump).exp());
        let p = (drift.exp() - down) / (up - down);
        if (0.0..=1.0).contains(&p) {
            return Lattice { up, down, p };
        }
        Lattice {
            up: (drift + jump).exp(),
            down: (drift - jump).exp(),
            p: 1.0 / (1.0 + jump.exp()),
        }
    }

    /// The price at a node `ups` moves up and `downs` moves down from now
    pub(super) fn spot_at(&self, lattice: &Lattice, ups: u16, downs: u16) -> f64 {
        self.spot * lattice.up.powi(i32::from(ups)) * lattice.down.powi(i32::from(downs))
    }

    /// Calculate discount factor per step
    pub(super) fn discount(&self) -> f64 {
        (-self.rate * self.dt()).exp()
    }

    /// Price a call option
    #[must_use]
    pub fn call_price(&self, style: OptionStyle) -> f64 {
        self.price_option(true, style)
    }

    /// Price a put option
    #[must_use]
    pub fn put_price(&self, style: OptionStyle) -> f64 {
        self.price_option(false, style)
    }

    /// General option pricing using backward induction
    fn price_option(&self, is_call: bool, style: OptionStyle) -> f64 {
        let n = self.steps;
        let moves = self.lattice();
        let p = moves.p;
        let disc = self.discount();

        // Build terminal payoffs
        let mut prices = vec![0.0; usize::from(n) + 1];
        for (i, price) in (0..=n).zip(prices.iter_mut()) {
            let spot_t = self.spot_at(&moves, i, n - i);
            *price = if is_call {
                (spot_t - self.strike).max(0.0)
            } else {
                (self.strike - spot_t).max(0.0)
            };
        }

        // Backward induction
        for step in (0..n).rev() {
            for i in 0..=step {
                let at = usize::from(i);
                // Continuation value
                let hold = disc * p.mul_add(prices[at + 1], (1.0 - p) * prices[at]);

                if style == OptionStyle::American {
                    // Early exercise value
                    let spot_t = self.spot_at(&moves, i, step - i);
                    let exercise = if is_call {
                        (spot_t - self.strike).max(0.0)
                    } else {
                        (self.strike - spot_t).max(0.0)
                    };
                    prices[at] = hold.max(exercise);
                } else {
                    prices[at] = hold;
                }
            }
        }

        prices[0]
    }

    /// Price a defer option (option to wait)
    #[must_use]
    pub fn defer_option_value(&self, max_deferral: f64, exercise_cost: f64) -> f64 {
        // The defer option is essentially a call option on the project
        // with the exercise cost as the strike
        let defer_tree = Self::new(
            self.spot,
            exercise_cost,
            self.rate,
            self.volatility,
            max_deferral.min(self.maturity),
            self.steps,
        )
        .with_dividend_yield(self.dividend_yield);

        defer_tree.call_price(OptionStyle::American)
    }

    /// Price an expand option
    #[must_use]
    pub fn expand_option_value(&self, expansion_factor: f64, exercise_cost: f64) -> f64 {
        // The expand option lets you scale up by expansion_factor
        // Value = Call on (expansion_factor - 1) * spot, strike = exercise_cost
        let additional_value = (expansion_factor - 1.0) * self.spot;

        let expand_tree = Self::new(
            additional_value,
            exercise_cost,
            self.rate,
            self.volatility,
            self.maturity,
            self.steps,
        )
        .with_dividend_yield(self.dividend_yield);

        expand_tree.call_price(OptionStyle::American)
    }

    /// Price an abandon option
    #[must_use]
    pub fn abandon_option_value(&self, salvage_value: f64) -> f64 {
        // The abandon option is a put option on the project
        // with salvage value as the strike
        let abandon_tree = Self::new(
            self.spot,
            salvage_value,
            self.rate,
            self.volatility,
            self.maturity,
            self.steps,
        )
        .with_dividend_yield(self.dividend_yield);

        abandon_tree.put_price(OptionStyle::American)
    }

    /// Price a contract option
    #[must_use]
    pub fn contract_option_value(&self, contraction_factor: f64, cost_savings: f64) -> f64 {
        // The contract option lets you scale down by contraction_factor
        // Value = Put on (1 - contraction_factor) * spot, strike = cost_savings
        let reduction = (1.0 - contraction_factor) * self.spot;

        let contract_tree = Self::new(
            reduction,
            cost_savings,
            self.rate,
            self.volatility,
            self.maturity,
            self.steps,
        )
        .with_dividend_yield(self.dividend_yield);

        contract_tree.put_price(OptionStyle::American)
    }

    /// Get early exercise boundary (for American options)
    #[must_use]
    pub fn early_exercise_boundary(&self, is_call: bool) -> Vec<(f64, f64)> {
        let n = self.steps;
        let dt = self.dt();
        let moves = self.lattice();
        let p = moves.p;
        let disc = self.discount();

        let mut boundary = Vec::new();

        // Build terminal payoffs
        let mut prices = vec![0.0; usize::from(n) + 1];
        for (i, price) in (0..=n).zip(prices.iter_mut()) {
            let spot_t = self.spot_at(&moves, i, n - i);
            *price = if is_call {
                (spot_t - self.strike).max(0.0)
            } else {
                (self.strike - spot_t).max(0.0)
            };
        }

        // Backward induction with boundary tracking
        for step in (0..n).rev() {
            let time = f64::from(step) * dt;
            let mut exercise_at = None;

            for i in 0..=step {
                let at = usize::from(i);
                let hold = disc * p.mul_add(prices[at + 1], (1.0 - p) * prices[at]);
                let spot_t = self.spot_at(&moves, i, step - i);
                let exercise = if is_call {
                    (spot_t - self.strike).max(0.0)
                } else {
                    (self.strike - spot_t).max(0.0)
                };

                if exercise > hold && exercise_at.is_none() {
                    exercise_at = Some(spot_t);
                }

                prices[at] = hold.max(exercise);
            }

            if let Some(spot_boundary) = exercise_at {
                boundary.push((time, spot_boundary));
            }
        }

        boundary
    }
}

#[cfg(test)]
mod binomial_tests {
    use super::*;

    /// Test convergence to Black-Scholes for European options
    #[test]
    fn test_european_convergence() {
        // With enough steps, binomial should converge to Black-Scholes
        // BS call ≈ 10.4506 for S=100, K=100, r=5%, σ=20%, T=1
        let tree = BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 200);
        let call = tree.call_price(OptionStyle::European);

        assert!(
            (call - 10.4506).abs() < 0.1,
            "European call should converge to BS: got {call}"
        );
    }

    #[test]
    fn test_american_premium() {
        // American put should be worth more than European put
        let tree = BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 100);
        let euro_put = tree.put_price(OptionStyle::European);
        let amer_put = tree.put_price(OptionStyle::American);

        assert!(
            amer_put >= euro_put,
            "American put should be >= European put"
        );
    }

    #[test]
    fn test_put_call_parity_european() {
        let tree = BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 100);
        let call = tree.call_price(OptionStyle::European);
        let put = tree.put_price(OptionStyle::European);

        let lhs = call - put;
        let rhs = 100.0f64.mul_add(-(-0.05_f64).exp(), 100.0);

        assert!((lhs - rhs).abs() < 0.5, "Put-call parity: {lhs} != {rhs}");
    }

    #[test]
    fn test_defer_option() {
        let tree = BinomialTree::new(10_000_000.0, 10_000_000.0, 0.05, 0.30, 3.0, 100);
        let defer_value = tree.defer_option_value(2.0, 8_000_000.0);

        // Should have positive value (option to wait has value)
        assert!(defer_value > 0.0, "Defer option should have positive value");

        // For a call with S=10M, K=8M, T=2, σ=30%:
        // Intrinsic value = 2M (minimum for in-the-money American call)
        // With time value, should be between intrinsic and spot price
        assert!(
            defer_value >= 2_000_000.0,
            "Defer value should be at least intrinsic value (2M): {defer_value}"
        );
        assert!(
            defer_value < 10_000_000.0,
            "Defer value should be less than spot price (10M): {defer_value}"
        );
    }

    #[test]
    fn test_abandon_option() {
        let tree = BinomialTree::new(10_000_000.0, 10_000_000.0, 0.05, 0.30, 3.0, 100);
        let abandon_value = tree.abandon_option_value(3_000_000.0);

        // Should have positive value
        assert!(
            abandon_value > 0.0,
            "Abandon option should have positive value"
        );
    }

    #[test]
    fn test_expand_option() {
        let tree = BinomialTree::new(10_000_000.0, 10_000_000.0, 0.05, 0.30, 3.0, 100);
        let expand_value = tree.expand_option_value(1.5, 4_000_000.0);

        // Should have positive value
        assert!(
            expand_value > 0.0,
            "Expand option should have positive value"
        );
    }

    /// Checked against `QuantLib` reference values (loose tolerance)
    #[test]
    fn test_quantlib_equivalence() {
        // QuantLib binomial tree (CRR) reference values:
        // S=100, K=100, r=5%, σ=20%, T=1, N=100
        // European call ≈ 10.44
        // American put ≈ 6.08 (not 5.63 - that's European put)

        let tree = BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 100);

        let euro_call = tree.call_price(OptionStyle::European);
        assert!(
            (euro_call - 10.44).abs() < 0.2,
            "Euro call should match QuantLib: {euro_call}"
        );

        let amer_put = tree.put_price(OptionStyle::American);
        assert!(
            (amer_put - 6.08).abs() < 0.2,
            "American put should match QuantLib: {amer_put}"
        );
    }

    /// The (time, spot) pairs where early exercise first beats holding, latest
    /// time first. Expected values are the same Cox-Ross-Rubinstein recursion
    /// worked in Python (u = e^(sigma sqrt(dt)), d = 1/u, p = (e^((r-q) dt) - d)
    /// / (u - d)), outside Forge.
    #[test]
    fn early_exercise_boundary_of_an_american_put() {
        // S=100, K=100, r=5%, sigma=20%, T=1, 2 steps: only the middle node
        // of step 1 (spot 100 * d = 86.81) is worth exercising early
        let put =
            BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 2).early_exercise_boundary(false);
        assert_eq!(put.len(), 1, "{put:?}");
        assert!((put[0].0 - 0.5).abs() < 1e-12, "{put:?}");
        assert!((put[0].1 - 86.812_344_539_458_48).abs() < 1e-9, "{put:?}");

        // Deep in the money (S=60): exercise at once as well, at the spot itself
        let deep =
            BinomialTree::new(60.0, 100.0, 0.05, 0.20, 1.0, 2).early_exercise_boundary(false);
        assert_eq!(deep.len(), 2, "{deep:?}");
        assert!(
            (deep[0].0 - 0.5).abs() < 1e-12 && (deep[0].1 - 52.087_406_723_675_095).abs() < 1e-9
        );
        assert!(
            deep[1].0.abs() < 1e-12 && (deep[1].1 - 60.0).abs() < 1e-9,
            "{deep:?}"
        );
    }

    /// E-REAL-OPTIONS-TREE-PROBABILITY: where the Cox-Ross-Rubinstein
    /// probability leaves [0, 1] (sigma sqrt(dt) below |r - q| dt), the value
    /// is the one the tree converges to, never 0, 1E101 or inf. Each figure is
    /// a hand derivation: at a volatility near zero the project follows its
    /// forward V e^((r - q) t), and the American value is the best of
    /// exercising at each time t, in today's money.
    #[test]
    fn a_tree_whose_probability_would_leave_0_to_1_values_the_option() {
        // Defer of 10 years at volatility 1%, rate 5%, 100 steps: waiting to
        // the end is worth 100 - 100 e^(-0.5) = 39.346934 (by hand; QuantLib's
        // finite differences 39.34700). Forge gave 0.0
        let defer =
            BinomialTree::new(100.0, 100.0, 0.05, 0.01, 10.0, 100).defer_option_value(10.0, 100.0);
        assert!((defer - 39.346_934_028_736_66).abs() < 1e-3, "{defer}");

        // Contract to 80% saving 30, volatility 1E-4, yield 8%, one year: a
        // put on 20 struck at 30, max over t of 30 e^(-0.05 t) - 20 e^(-0.08 t),
        // at t = 1: 10.074556. Forge gave 5.57E101 at 100 steps, inf at 500
        let underlying = |steps| {
            BinomialTree::new(100.0, 100.0, 0.05, 0.0001, 1.0, steps).with_dividend_yield(0.08)
        };
        for steps in [100, 500] {
            let contract = underlying(steps).contract_option_value(0.8, 30.0);
            assert!(
                (contract - 10.074_555_807_288_707).abs() < 1e-3,
                "{steps}: {contract}"
            );
        }

        // Abandon for 100 on the same project: 100 (e^(-0.05) - e^(-0.08)) =
        // 2.811308, the best time being the end. Forge gave 0.0
        for steps in [100, 200] {
            let abandon = underlying(steps).abandon_option_value(100.0);
            assert!(
                (abandon - 2.811_307_811_407_826).abs() < 1e-3,
                "{steps}: {abandon}"
            );
        }

        // A rate of 100% and volatility 20% at 1 and 2 steps: the defer is a
        // call deep in the money, S - K e^(-r) = 100 - 100 e^(-1) = 63.212056
        // (Black-Scholes' d2 is 4.9). Forge gave 38.42 at 1 step, 90.99 at 2
        for steps in [1, 2] {
            let defer = BinomialTree::new(100.0, 100.0, 1.0, 0.2, 1.0, steps)
                .defer_option_value(1.0, 100.0);
            assert!(
                (defer - 63.212_055_882_855_765).abs() < 1e-6,
                "{steps}: {defer}"
            );
        }
    }

    /// Where its probability is in [0, 1], the tree stays Cox-Ross-Rubinstein's: two
    /// steps of S=100, K=100, r=5%, sigma=20%, T=1, worked by hand with
    /// u = e^(0.2 sqrt 0.5), d = 1/u, p = (e^(0.025) - d)/(u - d) = 0.553908,
    /// give a European call of 9.540501 (Python, outside Forge)
    #[test]
    fn a_tree_whose_probability_is_in_0_to_1_is_cox_ross_rubinstein() {
        let call =
            BinomialTree::new(100.0, 100.0, 0.05, 0.2, 1.0, 2).call_price(OptionStyle::European);
        assert!((call - 9.540_501_338_582_947).abs() < 1e-9, "{call}");
    }

    /// The whole boundary of an American put on a tree of 10 steps, S=100,
    /// K=100, r=5%, sigma=20%, T=1: the lowest node of each step from t=0.9
    /// down to t=0.3 is worth exercising, and none before. Each spot is
    /// 100 d^k, d = e^(-0.2 sqrt(0.1)), from the Cox-Ross-Rubinstein
    /// recursion worked in Python (outside Forge); a hold that adds the
    /// discount, or divides by the down value, gives another boundary
    #[test]
    fn early_exercise_boundary_of_a_put_on_ten_steps() {
        let boundary =
            BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 10).early_exercise_boundary(false);
        let expected = [
            (0.9, 56.597_239_229_626_42),
            (0.8, 60.292_381_975_922_62),
            (0.7, 64.228_774_650_684_58),
            (0.6, 68.422_168_073_834_73),
            (0.5, 72.889_341_411_002_48),
            (0.4, 77.648_169_312_561_8),
            (0.3, 82.717_693_436_068_88),
        ];
        assert_eq!(boundary.len(), expected.len(), "{boundary:?}");
        for ((time, spot), (want_time, want_spot)) in boundary.iter().zip(expected) {
            assert!((time - want_time).abs() < 1e-12, "{boundary:?}");
            assert!((spot - want_spot).abs() < 1e-9, "{boundary:?}");
        }
    }

    #[test]
    fn early_exercise_boundary_of_a_call_needs_a_dividend() {
        // Without a dividend an American call is never exercised early
        let plain =
            BinomialTree::new(100.0, 100.0, 0.05, 0.20, 1.0, 2).early_exercise_boundary(true);
        assert!(plain.is_empty(), "{plain:?}");

        // With a 12% yield, deep in the money: exercised at every step, the
        // spot where it first pays rising towards today's 150
        let paying = BinomialTree::new(150.0, 100.0, 0.02, 0.20, 1.0, 3)
            .with_dividend_yield(0.12)
            .early_exercise_boundary(true);
        let expected = [
            (2.0 / 3.0, 119.068_050_954_040_33),
            (1.0 / 3.0, 133.642_087_843_261_6),
            (0.0, 150.0),
        ];
        assert_eq!(paying.len(), expected.len(), "{paying:?}");
        for ((time, spot), (want_time, want_spot)) in paying.iter().zip(expected) {
            assert!((time - want_time).abs() < 1e-12, "{paying:?}");
            assert!((spot - want_spot).abs() < 1e-9, "{paying:?}");
        }
    }
}
