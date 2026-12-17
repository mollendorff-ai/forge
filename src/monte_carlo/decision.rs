//! A decision on a simulation's draws, and what it is worth to find out.
//!
//! The best choice between a decision's options, the expected value of
//! perfect information (ADR-083, decision 3), and the value of knowing each
//! uncertain input alone (decision 4).
//!
//! Each option's objective is known at every draw, the draws being the same
//! for every option. The best choice has the best mean. Draw by draw, the
//! runner-up's difference from it gives a standard error, and the option
//! best at each draw gives what knowing every uncertain input before
//! choosing would add (EVPI). For `minimize`, best is lowest, and both the
//! difference and EVPI are what the best choice saves: never below 0.
//!
//! An input's value is estimated by cross-fitted groups. The draws are
//! grouped by the input, by value when it takes at most [`GROUPS`] values
//! and in [`GROUPS`] blocks of its ranks otherwise. In each group the option
//! chosen for half the draws is the best on the other half, so noise cannot
//! make the choice look better than it is. The halves are split [`SPLITS`]
//! ways, and the standard error counts how the estimate moves between them
//! as well as the spread of the draws (ADR-083, the addendum on the
//! standard error).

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
    /// The objective under it at each draw, for `--draws`; not in the JSON
    pub draws: Vec<f64>,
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

/// The number of blocks an input of many values is cut into, and the most
/// values an input may take to be grouped by value instead (ADR-083,
/// question 1)
pub const GROUPS: usize = 20;

/// The number of ways each group is split into halves.
///
/// The first is the estimate's, and the spread of the estimate over all of
/// them is part of its standard error (ADR-083, the addendum on the
/// standard error). A power of two, so that the splits are the Walsh
/// functions of its bits, each as unlike the others as any can be
pub const SPLITS: usize = 8;
const _: () = assert!(SPLITS.is_power_of_two());

/// An uncertain input's name and its draws
pub type InputDraws<'a> = (&'a str, &'a [f64]);

/// How many standard errors an estimate must be above 0 to be reported
/// (ADR-083, question 2)
const STANDARD_ERRORS: f64 = 3.0;

/// The value of knowing one uncertain input before choosing (its EVPPI)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputValue {
    /// The input, as the simulation names it
    pub input: String,
    /// The value reported: the estimate when it is more than three standard
    /// errors, and 0 otherwise
    pub value: f64,
    /// The mean gain over the draws
    pub estimate: f64,
    /// The standard error of the estimate, over the draws
    pub standard_error: f64,
    /// Whether the draws were grouped by the input's value, rather than cut
    /// into blocks of its ranks
    pub by_value: bool,
    /// The number of groups
    pub groups: usize,
}

impl InputValue {
    /// The most the input may be worth when the runs cannot tell its value
    /// from 0 (F-VALUE-OF-INFORMATION-UNSURE-ZERO, ADR-083's addendum of
    /// 2026-12-17): its estimate, or 0 below 0, plus three standard errors.
    /// `None` when the value is reported, and when no draw gains anything
    /// over another (a standard error of 0), where 0 is the value exactly
    #[must_use]
    pub fn under(&self) -> Option<f64> {
        (self.value == 0.0 && self.standard_error > 0.0)
            .then(|| STANDARD_ERRORS.mul_add(self.standard_error, self.estimate.max(0.0)))
    }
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
    /// Each uncertain input's value, largest first; among those reported as
    /// 0, the largest [`InputValue::under`] first; by name between equals
    pub inputs: Vec<InputValue>,
    /// The uncertain inputs worth 0 without an estimate: the objective reads
    /// none of them, and no correlation joins one to an input it reads
    pub not_read: Vec<String>,
    /// The uncertain columns, which are many inputs and are not valued
    pub not_checked: Vec<String>,
}

impl DecisionFigures {
    /// The figures for simulate's JSON, under `decision` (ADR-083, decision
    /// 6): the method, the groups and each standard error, and no draws
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        json!({
            "objective": self.objective,
            "goal": if self.minimize { "minimize" } else { "maximize" },
            "runs": self.runs,
            "options": self.options.iter().map(|o| json!({
                "name": o.name,
                "mean": o.mean,
                "best_share": o.best_share,
            })).collect::<Vec<_>>(),
            "best": self.best,
            "runner_up": {
                "name": self.runner_up.name,
                "difference": self.runner_up.difference,
                "standard_error": self.runner_up.standard_error,
                "told_apart": self.runner_up.told_apart,
            },
            "evpi": {
                "value": self.evpi,
                "standard_error": self.evpi_standard_error,
            },
            "inputs": {
                "method": "cross_fitted_groups",
                "reported_above_standard_errors": STANDARD_ERRORS,
                "values": self.inputs.iter().map(|i| json!({
                    "input": i.input,
                    "value": i.value,
                    "under": i.under(),
                    "estimate": i.estimate,
                    "standard_error": i.standard_error,
                    "grouped_by": if i.by_value { "value" } else { "rank" },
                    "groups": i.groups,
                })).collect::<Vec<_>>(),
                "not_read": self.not_read,
                "not_checked": self.not_checked,
            },
        })
    }
}

impl DecisionFigures {
    /// The figures as the lines of simulate's YAML, under `decision:`, in
    /// the same keys as the JSON. Indented two spaces, to follow
    /// `monte_carlo_results:`
    #[must_use]
    pub fn to_yaml(&self) -> String {
        let yaml = yaml_serde::to_string(&crate::core::precision::Rounded(
            &serde_json::json!({ "decision": self.to_json() }),
        ))
        .unwrap_or_default();
        let mut indented = String::new();
        for line in yaml.lines() {
            indented.push_str("  ");
            indented.push_str(line);
            indented.push('\n');
        }
        indented
    }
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

/// The first of `count` options with the highest score, so a tie goes to the
/// option written first
fn first_best(count: usize, score: &dyn Fn(usize) -> f64) -> usize {
    (1..count).fold(0, |best, d| if score(d) > score(best) { d } else { best })
}

/// The draws in groups by `input`: by value, in the values' order, when it
/// takes at most [`GROUPS`] values (the same value bit for bit), and
/// otherwise in [`GROUPS`] blocks of consecutive ranks, which differ in size
/// by one draw at most. Ties are ranked in the draws' order. The second
/// figure says whether the groups are by value.
fn groups_of(input: &[f64]) -> (Vec<Vec<usize>>, bool) {
    let mut order: Vec<usize> = (0..input.len()).collect();
    order.sort_by(|&a, &b| input[a].total_cmp(&input[b]));
    let mut by_value: Vec<Vec<usize>> = Vec::new();
    for &n in &order {
        match by_value.last_mut() {
            Some(group) if input[group[0]].to_bits() == input[n].to_bits() => group.push(n),
            _ => by_value.push(vec![n]),
        }
    }
    if by_value.len() <= GROUPS {
        return (by_value, true);
    }
    let n = order.len();
    let blocks = (0..GROUPS)
        .map(|b| order[b * n / GROUPS..(b + 1) * n / GROUPS].to_vec())
        .collect();
    (blocks, false)
}

/// The two halves of a group in split `split`. The group's draws are taken
/// in pairs, in their order (the first and second, the third and fourth,
/// ...), and each pair gives one draw to each half, so the halves differ by
/// one rank or none. In split 0 the first of every pair goes to the first
/// half; split s swaps pair j when j and s have an odd number of bits in
/// common (a Walsh function). In a group of at least [`SPLITS`] pairs, any
/// two splits halve half the pairs alike and the other half the other way;
/// a smaller group has fewer distinct splits, and a group of three draws or
/// fewer only one. A last draw with no pair goes to the half its pair's
/// first would.
fn halves(group: &[usize], split: usize) -> (Vec<usize>, Vec<usize>) {
    let mut first = Vec::with_capacity(group.len().div_ceil(2));
    let mut second = Vec::with_capacity(group.len() / 2);
    for (position, &n) in group.iter().enumerate() {
        let swapped = ((position / 2) & split).count_ones() % 2 == 1;
        if (position % 2 == 1) == swapped {
            first.push(n);
        } else {
            second.push(n);
        }
    }
    (first, second)
}

/// Each draw's gain from knowing the input that made `groups` before
/// choosing: the option of its group, chosen on the other half of the group
/// (the halves of split `split`), against option `best`, `better(d, n)`
/// being option d's objective at draw n, higher better. A group of one draw
/// keeps option `best`, a gain of 0.
fn gains_of_knowing(
    groups: &[Vec<usize>],
    count: usize,
    better: &dyn Fn(usize, usize) -> f64,
    best: usize,
    split: usize,
) -> Vec<f64> {
    let runs = groups.iter().map(Vec::len).sum();
    let mut gains = vec![0.0; runs];
    for group in groups.iter().filter(|g| g.len() > 1) {
        let (first, second) = halves(group, split);
        let chosen_on = |half: &[usize]| {
            let size = crate::core::precision::count(half.len());
            first_best(count, &|d| {
                half.iter().map(|&n| better(d, n)).sum::<f64>() / size
            })
        };
        for (scored, chosen) in [(&second, chosen_on(&first)), (&first, chosen_on(&second))] {
            for &n in scored {
                gains[n] = better(chosen, n) - better(best, n);
            }
        }
    }
    gains
}

/// The standard deviation of the estimate over the [`SPLITS`] splits, split
/// 0's being `first`: how much the choices made on each half move the
/// estimate, which the spread of the draws does not count (ADR-083, the
/// addendum on the standard error)
fn spread_over_splits(first: f64, estimate_of: &dyn Fn(usize) -> f64) -> f64 {
    let estimates: Vec<f64> = std::iter::once(first)
        .chain((1..SPLITS).map(estimate_of))
        .collect();
    let (_, error) = mean_and_error(&estimates);
    error * crate::core::precision::count(SPLITS).sqrt()
}

/// The value of knowing `input`, named `name`, before choosing between
/// `count` options, of which `best` is the best choice
fn value_of(
    name: &str,
    input: &[f64],
    count: usize,
    better: &dyn Fn(usize, usize) -> f64,
    best: usize,
) -> InputValue {
    let (groups, by_value) = groups_of(input);
    let (estimate, over_draws) = mean_and_error(&gains_of_knowing(&groups, count, better, best, 0));
    let standard_error = over_draws.hypot(spread_over_splits(estimate, &|split| {
        mean_and_error(&gains_of_knowing(&groups, count, better, best, split)).0
    }));
    InputValue {
        input: name.to_string(),
        value: if estimate > STANDARD_ERRORS * standard_error {
            estimate
        } else {
            0.0
        },
        estimate,
        standard_error,
        by_value,
        groups: groups.len(),
    }
}

/// The decision over `options`, with the value of knowing each of `inputs`.
///
/// Each option is its name and its objective at every draw, in the file's
/// order; each input its name and its draws. The best is the highest mean, or the lowest when `minimize`; a tie goes
/// to the option written first. `not_read` and `not_checked` are left empty,
/// for the caller, who knows the model.
///
/// # Errors
///
/// Returns an error if there are fewer than two options, no draws, or
/// options or inputs with different numbers of draws: each is a decision
/// this cannot make, and none can come from a simulation.
pub fn decide(
    objective: &str,
    minimize: bool,
    options: &[(String, Vec<f64>)],
    inputs: &[InputDraws<'_>],
) -> Result<DecisionFigures, String> {
    let runs = options.first().map_or(0, |(_, draws)| draws.len());
    if options.len() < 2
        || runs == 0
        || options.iter().any(|(_, d)| d.len() != runs)
        || inputs.iter().any(|(_, d)| d.len() != runs)
    {
        return Err(format!(
            "A decision needs two options or more, each with the same draws, and inputs with \
             as many: {} options, with {:?} draws; inputs with {:?}",
            options.len(),
            options.iter().map(|(_, d)| d.len()).collect::<Vec<_>>(),
            inputs.iter().map(|(_, d)| d.len()).collect::<Vec<_>>()
        ));
    }
    // Better is higher, on the objective turned round for `minimize`
    let sign = if minimize { -1.0 } else { 1.0 };
    let better = |d: usize, n: usize| sign * options[d].1[n];
    let means: Vec<f64> = options
        .iter()
        .map(|(_, draws)| mean_and_error(draws).0)
        .collect();
    let count = options.len();
    let best = first_best(count, &|d| sign * means[d]);
    let runner = first_best(count, &|d| {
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
        let at_best = first_best(count, &|d| better(d, n));
        wins[at_best] += 1;
        gains.push(better(at_best, n) - better(best, n));
        differences.push(better(best, n) - better(runner, n));
    }
    let (evpi, evpi_standard_error) = mean_and_error(&gains);
    let (difference, standard_error) = mean_and_error(&differences);
    let share = |w: usize| crate::core::precision::count(w) / crate::core::precision::count(runs);
    let mut values: Vec<InputValue> = inputs
        .iter()
        .map(|(name, draws)| value_of(name, draws, count, &better, best))
        .collect();
    // The values reported, largest first; then those the runs cannot tell
    // from 0, by the most each may be worth; then those worth 0
    values.sort_by(|a, b| {
        b.value
            .total_cmp(&a.value)
            .then_with(|| {
                b.under()
                    .unwrap_or(0.0)
                    .total_cmp(&a.under().unwrap_or(0.0))
            })
            .then_with(|| a.input.cmp(&b.input))
    });
    Ok(DecisionFigures {
        objective: objective.to_string(),
        minimize,
        options: options
            .iter()
            .zip(&means)
            .zip(&wins)
            .map(|(((name, draws), mean), w)| OptionFigures {
                name: name.clone(),
                mean: *mean,
                best_share: share(*w),
                draws: draws.clone(),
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
        inputs: values,
        not_read: Vec::new(),
        not_checked: Vec::new(),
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

    /// The decision over `list`, with no input to value
    fn decide_on(
        objective: &str,
        minimize: bool,
        list: &[(String, Vec<f64>)],
    ) -> Result<DecisionFigures, String> {
        decide(objective, minimize, list, &[])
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
        let d = decide_on(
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
        let d = decide_on(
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
        let d = decide_on(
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
        let json = d.to_json();
        assert_eq!(json["goal"], "minimize");
        assert_eq!(json["best"], "b");
        assert_eq!(json["evpi"]["value"], 1.0);
        assert_eq!(json["runner_up"]["name"], "a");
        assert_eq!(json["options"][2]["mean"], 9.0);
        assert_eq!(json["inputs"]["values"], serde_json::json!([]));
    }

    /// A tie goes to the option written first, in the means and at a draw;
    /// two options that tie cannot be told apart
    #[test]
    fn a_tie_goes_to_the_option_written_first() {
        let d = decide_on(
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
        let d = decide_on("x", false, &options(&[("a", &[1.0]), ("b", &[3.0])])).unwrap();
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
            "1 options, with [1] draws; inputs with []",
            "2 options, with [0, 0] draws; inputs with []",
            "2 options, with [2, 1] draws; inputs with []",
        ];
        let needs = "A decision needs two options or more, each with the same draws, and inputs \
                     with as many: ";
        for (case, message) in cases.iter().zip(said) {
            assert_eq!(
                decide_on("x", false, &options(case)),
                Err(format!("{needs}{message}"))
            );
        }
        let short = decide(
            "x",
            false,
            &options(&[("a", &[1.0, 2.0]), ("b", &[2.0, 1.0])]),
            &[("w", &[1.0])],
        );
        assert_eq!(
            short,
            Err(format!(
                "{needs}2 options, with [2, 2] draws; inputs with [1]"
            ))
        );
    }

    /// Each option's name and its objective at every draw
    type Options = Vec<(String, Vec<f64>)>;

    /// The stall's four draws of `the_stall_by_hand`, with its two inputs
    fn the_stall() -> (Options, [f64; 4], [f64; 4]) {
        let q = [0.9, 1.1, 1.05, 0.95];
        let w = [0.3, 0.6, 0.3, 0.6];
        let open: Vec<f64> = (0..4)
            .map(|n| 2_000.0_f64.mul_add(-q[n], 30_000.0_f64.mul_add(w[n], -12_000.0)))
            .collect();
        let closed: Vec<f64> = q.iter().map(|q| -2_000.0 * q).collect();
        (options(&[("open", &open), ("closed", &closed)]), w, q)
    }

    /// One option best in every draw: knowing any input changes nothing, so
    /// each is worth 0 exactly, with no bound, and equals go by name
    #[test]
    fn inputs_worth_0_exactly_are_in_name_order() {
        let list = options(&[("a", &[2.0, 3.0, 2.0, 3.0]), ("b", &[1.0, 1.0, 1.0, 1.0])]);
        let d = decide(
            "x",
            false,
            &list,
            &[("v", &[1.0, 2.0, 3.0, 4.0]), ("u", &[4.0, 3.0, 2.0, 1.0])],
        )
        .unwrap();
        let names: Vec<(&str, Option<f64>)> = d
            .inputs
            .iter()
            .map(|i| (i.input.as_str(), i.under()))
            .collect();
        assert_eq!(names, [("u", None), ("v", None)]);
    }

    /// The weather takes two values, so its draws are grouped by value: in a
    /// bad summer both halves choose closed, which gains 3,000 on open, and
    /// in a good one open, which gains nothing. Its estimate is EVPI's
    /// 1,500, but four draws are too few to report it: three standard
    /// errors are 2,598. The cost takes four values, a group of one draw
    /// each, which keeps the best choice: 0 exactly. Both are reported as
    /// 0, but the runs cannot tell the weather from 0: it may be worth up to
    /// 1,500 + 2,598.08 = 4,098.08, by hand, and comes first
    /// (F-VALUE-OF-INFORMATION-UNSURE-ZERO)
    #[test]
    fn the_stall_s_weather_and_cost_by_hand() {
        let (list, w, q) = the_stall();
        let d = decide("season.profit", false, &list, &[("w", &w), ("q", &q)]).unwrap();
        assert_eq!(d.inputs.len(), 2, "{d:?}");
        let (second, first) = (&d.inputs[0], &d.inputs[1]);
        assert_eq!((second.input.as_str(), first.input.as_str()), ("w", "q"));
        let under = second.under().unwrap();
        assert!((under - 4_098.076_211_353_316).abs() < 1e-6, "{under}");
        assert_eq!(first.under(), None);
        assert!(close(second.estimate, 1_500.0), "{second:?}");
        assert!(close(second.standard_error, 3_000_000_f64.sqrt() / 2.0));
        assert_eq!(second.value.to_bits(), 0.0_f64.to_bits());
        assert_eq!((second.by_value, second.groups), (true, 2));
        assert_eq!(first.estimate.to_bits(), 0.0_f64.to_bits());
        assert_eq!(first.standard_error.to_bits(), 0.0_f64.to_bits());
        assert_eq!((first.by_value, first.groups), (true, 4));
        assert_eq!(
            (d.not_read.len(), d.not_checked.len()),
            (0, 0),
            "left to the caller"
        );
    }

    /// One group of four draws, in which the even-ranked draws choose b and
    /// the odd-ranked a. Each half is scored with the other's choice: −5 and
    /// 1 on the even draws, 0 on the odd, a mean of −1, reported as 0. Scored
    /// on the draws that chose it, it would have been +0.5.
    #[test]
    fn each_half_of_a_group_is_scored_with_the_other_half_s_choice() {
        let list = options(&[("a", &[0.0; 4]), ("b", &[5.0, -1.0, -1.0, -1.0])]);
        let d = decide("x", false, &list, &[("same", &[2.0; 4])]).unwrap();
        assert_eq!(d.best, "b");
        assert!(close(d.inputs[0].estimate, -1.0), "{:?}", d.inputs);
        assert_eq!(d.inputs[0].value.to_bits(), 0.0_f64.to_bits());
        assert_eq!((d.inputs[0].by_value, d.inputs[0].groups), (true, 1));
    }

    /// Split 0 gives the first of each pair to the first half; split s swaps
    /// pair j when j and s share an odd number of bits. Each pair gives one
    /// draw to each half, whatever the split, and a last draw with no pair
    /// goes where its pair's first would
    #[test]
    fn each_split_takes_one_draw_of_each_pair_into_each_half() {
        let group: Vec<usize> = (10..17).collect();
        assert_eq!(halves(&group, 0), (vec![10, 12, 14, 16], vec![11, 13, 15]));
        // Pairs 1 and 3 swap in split 1 (bit 0); pairs 2 and 3 in split 2
        assert_eq!(halves(&group, 1), (vec![10, 13, 14], vec![11, 12, 15, 16]));
        assert_eq!(halves(&group, 2), (vec![10, 12, 15], vec![11, 13, 14, 16]));
        assert_eq!(halves(&group, 3).0, vec![10, 13, 15, 16]);
        assert_eq!(halves(&group[..5], 2), (vec![10, 12], vec![11, 13, 14]));
    }

    /// One group of four draws, b at 5, −1, −1, −2 against a at 0, so b is
    /// best (a mean of 0.25). Splits 0, 2, 4 and 6 halve it as {1st, 3rd}
    /// and {2nd, 4th}: the first half chooses b, the second a, and the
    /// gains are −5, 0, 1 and 0, a mean of −1. The odd splits swap the
    /// second pair, {1st, 4th} and {2nd, 3rd}: gains −5, 0, 0 and 2, a
    /// mean of −0.75. The standard error is the square root of the draws'
    /// variance of the mean, 22/12, plus the eight splits' variance, 0.125/7
    #[test]
    fn the_standard_error_counts_the_choices_moving_between_splits() {
        let list = options(&[("a", &[0.0; 4]), ("b", &[5.0, -1.0, -1.0, -2.0])]);
        let d = decide("x", false, &list, &[("same", &[2.0; 4])]).unwrap();
        let value = &d.inputs[0];
        assert!(close(value.estimate, -1.0), "{value:?}");
        let by_hand = (22.0_f64 / 12.0 + 0.125 / 7.0).sqrt();
        assert!(close(value.standard_error, by_hand), "{value:?}");
    }

    /// An input of 100 values, x = 0.00 to 0.99 in a shuffled order, with b
    /// at x − 0.5 and a at 0: a is best (b's mean is −0.005), and knowing x
    /// gains x − 0.5 above 0.5. The draws are cut into 20 blocks of five
    /// ranks, the block from 0.50 chooses b on both halves, and the
    /// estimate is EVPI's: 0.1225, by hand
    #[test]
    fn an_input_of_many_values_is_cut_into_twenty_blocks_of_its_ranks() {
        let x: Vec<f64> = (0..100_u32)
            .map(|k| f64::from(k * 37 % 100) / 100.0)
            .collect();
        let b: Vec<f64> = x.iter().map(|x| x - 0.5).collect();
        let list = options(&[("a", &[0.0; 100]), ("b", &b)]);
        let d = decide("x", false, &list, &[("x", &x)]).unwrap();
        assert_eq!(d.best, "a");
        assert!(close(d.evpi, 0.1225), "{}", d.evpi);
        let value = &d.inputs[0];
        assert!(close(value.estimate, 0.1225), "{value:?}");
        assert_eq!(value.value.to_bits(), value.estimate.to_bits());
        assert_eq!((value.by_value, value.groups), (false, 20));
    }

    /// Blocks of consecutive ranks that differ in size by one draw at most
    /// when the draws are not a multiple of 20, ties ranked in the draws'
    /// order; at most 20 values are groups of each value, in their order
    #[test]
    fn the_groups_of_an_input() {
        let x: Vec<f64> = (0..45_u32).map(|k| f64::from(44 - k / 2)).collect();
        let (blocks, by_value) = groups_of(&x);
        assert!(!by_value);
        let sizes: Vec<usize> = blocks.iter().map(Vec::len).collect();
        assert_eq!(
            sizes,
            [2, 2, 2, 3, 2, 2, 2, 3, 2, 2, 2, 3, 2, 2, 2, 3, 2, 2, 2, 3]
        );
        let ranked: Vec<usize> = blocks.concat();
        let sorted: Vec<f64> = ranked.iter().map(|&n| x[n]).collect();
        assert!(sorted.windows(2).all(|p| p[0] <= p[1]), "{sorted:?}");
        // x is 22 at draw 44 alone, then 23 at draws 42 and 43, the first
        // drawn ranked first
        assert_eq!(&ranked[..3], [44, 42, 43]);
        let (groups, by_value) = groups_of(&[2.0, 1.0, 2.0, 1.0, 3.0]);
        assert!(by_value);
        assert_eq!(groups, [vec![1, 3], vec![0, 2], vec![4]]);
    }

    /// Knowing one input never gains more than knowing every input, draw by
    /// draw, whatever the groups (ADR-083, decision 5). It holds by how a
    /// gain is made, an option's objective against the best choice's, and
    /// this keeps it so; the groups are tested on their own above.
    #[test]
    fn knowing_one_input_gains_no_more_than_knowing_all_at_any_draw() {
        let x: Vec<f64> = (0..200_u32).map(|k| f64::from(k * 73 % 200)).collect();
        let noise: Vec<f64> = (0..200_u32).map(|k| f64::from(k * 31 % 17) - 8.0).collect();
        let b: Vec<f64> = x
            .iter()
            .zip(&noise)
            .map(|(x, e)| x / 20.0 - 5.0 + e)
            .collect();
        let c: Vec<f64> = noise.iter().map(|e| 1.0 - e / 2.0).collect();
        let list = options(&[("a", &[0.0; 200]), ("b", &b), ("c", &c)]);
        let better = |d: usize, n: usize| list[d].1[n];
        for input in [&x, &noise, &vec![1.0; 200]] {
            let (groups, _) = groups_of(input);
            for (n, gain) in gains_of_knowing(&groups, 3, &better, 2, 0)
                .iter()
                .enumerate()
            {
                let all = (0..3)
                    .map(|d| better(d, n))
                    .fold(f64::NEG_INFINITY, f64::max);
                assert!(*gain <= all - better(2, n), "draw {n}: {gain}");
            }
        }
    }

    /// For `minimize` an input's value is what knowing it saves, and the
    /// inputs are listed largest first
    #[test]
    fn minimize_values_what_knowing_an_input_saves() {
        let x: Vec<f64> = (0..100_u32)
            .map(|k| f64::from(k * 37 % 100) / 100.0)
            .collect();
        let b: Vec<f64> = x.iter().map(|x| 0.5 - x).collect();
        let list = options(&[("a", &[0.0; 100]), ("b", &b)]);
        let d = decide("cost", true, &list, &[("same", &[1.0; 100]), ("x", &x)]).unwrap();
        // b costs 0.005 on average, so a is best, and knowing x saves x − 0.5
        // above 0.5
        assert_eq!(d.best, "a");
        assert_eq!(d.inputs[0].input, "x");
        assert!(close(d.inputs[0].value, 0.1225), "{:?}", d.inputs);
        assert_eq!(d.inputs[1].value.to_bits(), 0.0_f64.to_bits());
    }
}
