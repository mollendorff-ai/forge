//! The best choice between a decision's options on a simulation's draws,
//! and the expected value of perfect information (ADR-083, decision 3).
//!
//! Each option's objective is known at every draw, the draws being the same
//! for every option. The best choice has the best mean. Draw by draw, the
//! runner-up's difference from it gives a standard error, and the option
//! best at each draw gives what knowing every uncertain input before
//! choosing would add (EVPI). For `minimize`, best is lowest, and both the
//! difference and EVPI are what the best choice saves: never below 0.

/// An option's figures over the draws
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OptionFigures {
    /// The option's name
    pub name: String,
    /// The objective's mean under it
    pub mean: f64,
    /// The share of draws in which it is the best option (a tie goes to the
    /// option written first)
    pub best_share: f64,
}

/// The best option against the runner-up, draw by draw
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunnerUp {
    /// The runner-up's name
    pub name: String,
    /// How much better the best choice's mean is: higher for `maximize`,
    /// lower for `minimize`
    pub difference: f64,
    /// The standard error of that difference
    pub standard_error: f64,
    /// Whether the difference is three standard errors or more, so the
    /// simulation tells the two apart. One draw has no standard error, and
    /// tells nothing apart
    pub told_apart: bool,
}

/// A decision made on a simulation's draws
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecisionFigures {
    /// The scalar whose mean is made highest, or lowest
    pub objective: String,
    /// Whether the best option makes it lowest
    pub minimize: bool,
    /// Each option, in the file's order
    pub options: Vec<OptionFigures>,
    /// The best option's name
    pub best: String,
    /// The best option against the runner-up
    pub runner_up: RunnerUp,
    /// What knowing every uncertain input before choosing would add
    pub evpi: f64,
    /// The standard error of the EVPI
    pub evpi_standard_error: f64,
    /// The number of draws
    pub runs: usize,
}

/// The draws' mean and the standard error of that mean (0 with one draw)
fn mean_and_error(values: &[f64]) -> (f64, f64) {
    let n = crate::core::precision::count(values.len());
    let mean = values.iter().sum::<f64>() / n;
    if values.len() < 2 {
        return (mean, 0.0);
    }
    let squares: f64 = values.iter().map(|v| (v - mean).powi(2)).sum();
    (mean, (squares / (n - 1.0) / n).sqrt())
}

/// The decision over `options`: each an option's name and its objective at
/// every draw, in the file's order.
///
/// The best is the highest mean, or the lowest when `minimize`; a tie goes
/// to the option written first.
///
/// # Errors
///
/// Returns an error if there are fewer than two options, no draws, or
/// options with different numbers of draws: each is a decision this cannot
/// make, and none can come from a simulation.
pub fn decide(
    objective: &str,
    minimize: bool,
    options: &[(String, Vec<f64>)],
) -> Result<DecisionFigures, String> {
    let runs = options.first().map_or(0, |(_, draws)| draws.len());
    if options.len() < 2 || runs == 0 || options.iter().any(|(_, d)| d.len() != runs) {
        return Err(format!(
            "A decision needs two options or more, each with the same draws: {} options, \
             with {:?} draws",
            options.len(),
            options.iter().map(|(_, d)| d.len()).collect::<Vec<_>>()
        ));
    }
    // Better is higher, on the objective turned round for `minimize`
    let sign = if minimize { -1.0 } else { 1.0 };
    let better = |d: usize, n: usize| sign * options[d].1[n];
    let means: Vec<f64> = options
        .iter()
        .map(|(_, draws)| mean_and_error(draws).0)
        .collect();
    // The first of the best, so a tie goes to the option written first
    let first_best = |score: &dyn Fn(usize) -> f64| {
        (1..options.len()).fold(0, |best, d| if score(d) > score(best) { d } else { best })
    };
    let best = first_best(&|d| sign * means[d]);
    let runner = first_best(&|d| {
        if d == best {
            f64::NEG_INFINITY
        } else {
            sign * means[d]
        }
    });
    let mut wins = vec![0_usize; options.len()];
    let mut gains = Vec::with_capacity(runs);
    let mut differences = Vec::with_capacity(runs);
    for n in 0..runs {
        let at_best = first_best(&|d| better(d, n));
        wins[at_best] += 1;
        gains.push(better(at_best, n) - better(best, n));
        differences.push(better(best, n) - better(runner, n));
    }
    let (evpi, evpi_standard_error) = mean_and_error(&gains);
    let (difference, standard_error) = mean_and_error(&differences);
    let share = |w: usize| crate::core::precision::count(w) / crate::core::precision::count(runs);
    Ok(DecisionFigures {
        objective: objective.to_string(),
        minimize,
        options: options
            .iter()
            .zip(&means)
            .zip(&wins)
            .map(|(((name, _), mean), w)| OptionFigures {
                name: name.clone(),
                mean: *mean,
                best_share: share(*w),
            })
            .collect(),
        best: options[best].0.clone(),
        runner_up: RunnerUp {
            name: options[runner].0.clone(),
            difference,
            standard_error,
            told_apart: runs > 1 && difference > 0.0 && difference >= 3.0 * standard_error,
        },
        evpi,
        evpi_standard_error,
        runs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(list: &[(&str, &[f64])]) -> Vec<(String, Vec<f64>)> {
        list.iter()
            .map(|(name, draws)| ((*name).to_string(), draws.to_vec()))
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    /// The summer stall of ADR-083 on four draws, two of each weather and a
    /// common cost of 2,000 · q: open is 30,000 w − 12,000 − 2,000 q, closed
    /// −2,000 q. By hand: open −500 against −2,000; in a bad summer closing
    /// is better by 3,000, so EVPI is 1,500.
    #[test]
    fn the_stall_by_hand() {
        let q = [0.9, 1.1, 1.05, 0.95];
        let w = [0.3, 0.6, 0.3, 0.6];
        let open: Vec<f64> = (0..4)
            .map(|n| 2_000.0_f64.mul_add(-q[n], 30_000.0_f64.mul_add(w[n], -12_000.0)))
            .collect();
        let closed: Vec<f64> = q.iter().map(|q| -2_000.0 * q).collect();
        let d = decide(
            "season.profit",
            false,
            &options(&[("open", &open), ("closed", &closed)]),
        )
        .unwrap();
        assert_eq!(d.best, "open");
        assert!(close(d.options[0].mean, -500.0), "{d:?}");
        assert!(close(d.options[1].mean, -2_000.0), "{d:?}");
        assert!(close(d.options[0].best_share, 0.5));
        assert!(close(d.options[1].best_share, 0.5));
        assert!(close(d.evpi, 1_500.0), "{}", d.evpi);
        // Gains of 3,000, 0, 3,000, 0: a standard deviation of √3,000,000
        assert!(close(d.evpi_standard_error, 3_000_000_f64.sqrt() / 2.0));
        // Open beats closed by 6,000 or loses by 3,000: 1,500 on average,
        // with the same spread, so less than three standard errors apart
        assert_eq!(d.runner_up.name, "closed");
        assert!(close(d.runner_up.difference, 1_500.0));
        assert!(close(d.runner_up.standard_error, 6_750_000_f64.sqrt()));
        assert!(!d.runner_up.told_apart);
        assert_eq!(
            (d.runs, d.minimize, d.objective.as_str()),
            (4, false, "season.profit")
        );
    }

    /// One option best at every draw: nothing to know first, so EVPI is 0
    /// exactly, and the option is best in every draw
    #[test]
    fn an_option_best_at_every_draw_leaves_nothing_to_know() {
        let d = decide(
            "x",
            false,
            &options(&[("low", &[1.0, 2.0, 3.0]), ("high", &[11.0, 12.0, 13.0])]),
        )
        .unwrap();
        assert_eq!(d.best, "high");
        assert_eq!(d.evpi.to_bits(), 0.0_f64.to_bits());
        assert_eq!(d.evpi_standard_error.to_bits(), 0.0_f64.to_bits());
        assert!(close(d.options[1].best_share, 1.0));
        assert!(close(d.runner_up.difference, 10.0));
        assert_eq!(d.runner_up.standard_error.to_bits(), 0.0_f64.to_bits());
        assert!(d.runner_up.told_apart);
    }

    /// For `minimize`, best is lowest, and the difference and EVPI are what
    /// it saves
    #[test]
    fn minimize_takes_the_lowest_and_counts_savings() {
        let d = decide(
            "cost",
            true,
            &options(&[("a", &[10.0, 2.0]), ("b", &[4.0, 4.0]), ("c", &[9.0, 9.0])]),
        )
        .unwrap();
        // Means 6, 4 and 9: b is best and a the runner-up
        assert_eq!(d.best, "b");
        assert_eq!(d.runner_up.name, "a");
        assert!(close(d.runner_up.difference, 2.0));
        // At the second draw a costs 2 against b's 4: knowing saves 1 a draw
        assert!(close(d.evpi, 1.0));
        assert!(close(d.options[0].best_share, 0.5));
        assert!(close(d.options[1].best_share, 0.5));
        assert!(close(d.options[2].best_share, 0.0));
        assert!(d.minimize);
    }

    /// A tie goes to the option written first, in the means and at a draw;
    /// two options that tie cannot be told apart
    #[test]
    fn a_tie_goes_to_the_option_written_first() {
        let d = decide(
            "x",
            false,
            &options(&[("first", &[5.0, 5.0]), ("second", &[5.0, 5.0])]),
        )
        .unwrap();
        assert_eq!(d.best, "first");
        assert_eq!(d.runner_up.name, "second");
        assert!(close(d.options[0].best_share, 1.0));
        assert_eq!(d.evpi.to_bits(), 0.0_f64.to_bits());
        assert!(!d.runner_up.told_apart);
    }

    /// One draw has a mean and no spread, so it tells no two options apart
    #[test]
    fn one_draw_has_no_standard_error_and_tells_nothing_apart() {
        let d = decide("x", false, &options(&[("a", &[1.0]), ("b", &[3.0])])).unwrap();
        assert_eq!(d.best, "b");
        assert_eq!(d.runs, 1);
        assert!(close(d.runner_up.difference, 2.0));
        assert_eq!(d.runner_up.standard_error.to_bits(), 0.0_f64.to_bits());
        assert!(!d.runner_up.told_apart);
    }

    #[test]
    fn a_decision_needs_two_options_with_the_same_draws() {
        let cases: [&[(&str, &[f64])]; 3] = [
            &[("a", &[1.0])],
            &[("a", &[]), ("b", &[])],
            &[("a", &[1.0, 2.0]), ("b", &[1.0])],
        ];
        let said = [
            "A decision needs two options or more, each with the same draws: 1 options, with [1] draws",
            "A decision needs two options or more, each with the same draws: 2 options, with [0, 0] draws",
            "A decision needs two options or more, each with the same draws: 2 options, with [2, 1] draws",
        ];
        for (case, message) in cases.iter().zip(said) {
            assert_eq!(decide("x", false, &options(case)), Err(message.to_string()));
        }
    }
}
