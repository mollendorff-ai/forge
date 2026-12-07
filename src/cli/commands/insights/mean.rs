//! Check 3 of ADR-082: the mean is not the plan. For each simulated scalar
//! output, the mean is on the other side of 0 from the plan's figure, or
//! differs from it by at least 10% of it, and by at least three standard
//! errors of the mean, so that sampling alone cannot give the finding. The
//! simulation is the model's own: its runs, seed and sampling, so `forge
//! simulate` prints the same mean.

use super::{figure, word, Finding, Run, MEAN_GAP, SEED, STANDARD_ERRORS};
use crate::cli::commands::simulate::{prepare, simulate_core, SimulateOptions};
use crate::core::precision::count;
use crate::monte_carlo::{SimulationResult, Statistics};
use serde::Serialize;

/// An uncertain input whose simulated mean is above or below its plan
/// figure: why the output's mean moved.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lopsided {
    pub input: String,
    pub plan: f64,
    pub mean: f64,
}

/// The figures of a mean that is not the plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    pub mean: f64,
    /// The mean less the plan's figure
    pub gap: f64,
    /// The standard error of the mean (standard deviation over the square
    /// root of the runs)
    pub standard_error: f64,
    pub runs: usize,
    /// The uncertain inputs whose mean is not their plan figure, the most
    /// lopsided (for its spread) first
    pub lopsided: Vec<Lopsided>,
}

impl Figures {
    /// The same mean and gap.
    pub(super) const fn alike(&self, other: &Self) -> bool {
        self.mean.to_bits() == other.mean.to_bits() && self.gap.to_bits() == other.gap.to_bits()
    }

    #[cfg(test)]
    pub(super) const fn for_test(mean: f64) -> Self {
        Self {
            mean,
            gap: 0.0,
            standard_error: 0.0,
            runs: 0,
            lopsided: Vec::new(),
        }
    }
}

/// A simulation of the model, with the seed it was given when the model has
/// none: what check 4 reads the drivers from.
pub(super) struct Simulated {
    pub result: SimulationResult,
    pub seed: Option<u64>,
}

/// The simulated means far from the plan, of the model in `run.file`, and
/// the simulation when it ran.
pub(super) fn check(run: &mut Run<'_>) -> (Vec<Finding>, Option<Simulated>) {
    let prepared = prepare(run.file, SimulateOptions::default());
    let config = match prepared {
        // Nothing uncertain: no mean to tell from the plan, and nothing to say
        Ok((_, model))
            if crate::monte_carlo::uncertain::uncertain_inputs(&model)
                .is_ok_and(|u| u.is_empty()) =>
        {
            return (Vec::new(), None);
        },
        Ok((config, _)) => config,
        Err(e) => {
            run.skip("monte_carlo", format!("was not simulated: {e}"));
            return (Vec::new(), None);
        },
    };
    let outputs: Vec<String> = config
        .outputs
        .iter()
        .filter(|o| o.row.is_none())
        .map(|o| o.variable.clone())
        .collect();
    if outputs.is_empty() {
        return (Vec::new(), None);
    }
    let seed = config.seed.is_none().then_some(SEED);
    let options = SimulateOptions {
        seed,
        outputs: &outputs,
        ..SimulateOptions::default()
    };
    let result = match simulate_core(run.file, options) {
        Ok(result) => result,
        Err(e) => {
            run.skip("monte_carlo", format!("was not simulated: {e}"));
            return (Vec::new(), None);
        },
    };
    run.runs += result.iterations_completed;
    let lopsided = lopsided(&result);
    let findings = outputs
        .iter()
        .filter_map(|output| on_output(&result, output, &lopsided, seed, run))
        .collect();
    (findings, Some(Simulated { result, seed }))
}

/// `forge simulate` of one output, with the seed the check gave it.
pub(super) fn command(run: &Run<'_>, output: &str, seed: Option<u64>) -> String {
    format!(
        "forge simulate {} --output-var {}{}",
        run.file(),
        word(output),
        seed.map_or_else(String::new, |s| format!(" --seed {s}")),
    )
}

fn on_output(
    result: &SimulationResult,
    output: &str,
    lopsided: &[Lopsided],
    seed: Option<u64>,
    run: &mut Run<'_>,
) -> Option<Finding> {
    let simulated = &result.outputs[output];
    let Some(plan) = simulated.at_plan else {
        run.skip(output, "is not calculated at plan".to_string());
        return None;
    };
    run.output(output);
    let stats = &simulated.statistics;
    let runs = stats.count;
    let standard_error = stats.std_dev / count(runs).sqrt();
    let gap = stats.mean - plan;
    let across = stats.mean * plan < 0.0;
    let far = across || gap.abs() >= MEAN_GAP * plan.abs();
    if !far || gap.abs() <= STANDARD_ERRORS * standard_error {
        return None;
    }
    let side = if gap < 0.0 { "below" } else { "above" };
    let why = if lopsided.is_empty() {
        "no uncertain input's mean is off its plan figure, so the model is not linear in them"
            .to_string()
    } else {
        let named: Vec<String> = lopsided
            .iter()
            .map(|l| format!("{} {} against {}", l.input, figure(l.mean), figure(l.plan)))
            .collect();
        format!(
            "the uncertain inputs whose mean is not their plan figure: {}",
            named.join("; ")
        )
    };
    let says = format!(
        "{output} averages {} over {runs} runs against {} at plan, {} {side} it ({:.0} standard \
         errors); {why}.",
        figure(stats.mean),
        figure(plan),
        figure(gap.abs()),
        gap.abs() / standard_error,
    );
    let command = command(run, output, seed);
    Some(Finding {
        check: "mean_is_not_plan",
        output: output.to_string(),
        also: Vec::new(),
        input: None,
        plan,
        figures: super::Figures::Mean(Figures {
            mean: stats.mean,
            gap,
            standard_error,
            runs,
            lopsided: lopsided.to_vec(),
        }),
        says,
        command,
        weight: if plan == 0.0 {
            f64::INFINITY
        } else {
            gap.abs() / plan.abs()
        },
    })
}

/// The uncertain inputs whose sampled mean is more than three standard
/// errors from their plan figure, the most lopsided for its spread first.
fn lopsided(result: &SimulationResult) -> Vec<Lopsided> {
    let mut found: Vec<(f64, Lopsided)> = result
        .plan_inputs
        .iter()
        .filter_map(|(input, plan)| {
            // The engine samples every input it plans
            let samples = result
                .input_samples
                .get(input)
                .map_or(&[][..], Vec::as_slice);
            let stats = Statistics::from_samples(samples);
            let standard_error = stats.std_dev / count(stats.count).sqrt();
            let gap = (stats.mean - plan.value).abs();
            (gap > STANDARD_ERRORS * standard_error).then(|| {
                (
                    gap / stats.std_dev,
                    Lopsided {
                        input: input.clone(),
                        plan: plan.value,
                        mean: stats.mean,
                    },
                )
            })
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.input.cmp(&b.1.input)));
    found.into_iter().map(|(_, l)| l).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{files, of};
    use super::super::{Figures as Any, Finding};
    use super::*;
    use crate::cli::forge;
    use std::path::Path;

    fn mean_of(finding: &Finding) -> Option<&Figures> {
        match &finding.figures {
            Any::Mean(f) => Some(f),
            _ => None,
        }
    }

    fn means(found: &super::super::Insights) -> Vec<&Finding> {
        found
            .findings
            .iter()
            .filter(|f| f.check == "mean_is_not_plan")
            .collect()
    }

    #[test]
    fn the_bagels_simulated_mean_is_a_loss_against_a_profit_at_plan() {
        let found = of(Path::new("examples/bagel/bagel_simulate.yaml"));
        // The worst month too: a mean of minimums is lower than the minimum
        // at plan, -9,205.27 against -7,935.53
        let all = means(&found);
        assert_eq!(all.len(), 2, "{:?}", found.findings);
        let (profit, worst) = (all[0], all[1]);
        // The break-even before them is not a mean
        assert!(mean_of(&found.findings[0]).is_none());
        assert_eq!(profit.output, "year.profit");
        assert_eq!(worst.output, "year.worst_month_profit");
        assert_eq!(figure(mean_of(worst).unwrap().mean), "-9,205.27");
        let f = mean_of(profit).unwrap();
        assert_eq!(figure(f.mean), "-15,925.94");
        assert_eq!(figure(profit.plan), "786.32");
        assert_eq!(f.runs, 5000);
        assert_eq!(found.checked.runs, 5000);
        assert!((f.standard_error - 538.2).abs() < 1.0, "{f:?}");
        let names: Vec<&str> = f.lopsided.iter().map(|l| l.input.as_str()).collect();
        // The demand's PERT is even about its plan: it is not named
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(!names.contains(&"assumptions.opening_dozens_per_day"));
        assert!(profit.says.starts_with(
            "year.profit averages -15,925.94 over 5000 runs against 786.32 at plan, 16,712.26 \
             below it ("
        ));
        assert_eq!(
            profit.command,
            "forge simulate examples/bagel/bagel_simulate.yaml --output-var year.profit"
        );
        let words: Vec<&str> = profit.command.split_whitespace().skip(1).collect();
        let out = forge(&words).printed();
        assert!(out.contains("Mean:      -15,925.94"), "{out}");
        assert!(out.contains("At plan:   786.32"), "{out}");
    }

    const SKEWED: &str = "_forge_version: \"5.1.0\"
a:
  cost:
    value: 10
    formula: \"=MC.Triangular(9, 10, 20)\"
  even:
    value: 5
    formula: \"=MC.Uniform(4, 6)\"
  profit: {formula: \"=100 - cost * 5 + even * 0\"}
  steady: {formula: \"=100 + even\"}
monte_carlo:
  iterations: 2000
  sampling: latin_hypercube
  outputs:
    - variable: a.profit
    - variable: a.steady
";

    #[test]
    fn a_model_without_a_seed_is_simulated_with_one_and_the_command_carries_it() {
        // profit is 50 at plan; its mean is 100 - 13 * 5 = 35, 30% below
        let (_dir, file) = files(&[("m.yaml", SKEWED)]);
        let found = of(&file);
        let all = means(&found);
        assert_eq!(all.len(), 1, "{:?}", found.findings);
        let profit = all[0];
        assert!(profit.command.ends_with("--output-var a.profit --seed 1"));
        let f = mean_of(profit).unwrap();
        assert!((f.mean - 35.0).abs() < 0.1, "{f:?}");
        assert_eq!(f.lopsided[0].input, "a.cost");
        assert_eq!(f.lopsided.len(), 1);
        // steady's mean is its plan: nothing on it
        assert_eq!(found.checked.outputs, 2);
        assert_eq!(found.checked.runs, 2000);
    }

    #[test]
    fn a_curved_model_moves_the_mean_with_no_input_lopsided() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x:
    value: 0
    formula: \"=MC.Uniform(-1, 1)\"
  y: {formula: \"=x ^ 2 * 10 + 1\"}
monte_carlo:
  iterations: 1000
  seed: 3
  outputs:
    - variable: a.y
",
        )]);
        let found = of(&file);
        let all = means(&found);
        assert_eq!(all.len(), 1, "{:?}", found.findings);
        let y = all[0];
        assert_eq!(mean_of(y).unwrap().lopsided, Vec::<Lopsided>::new());
        assert!(
            y.says.contains("the model is not linear in them"),
            "{}",
            y.says
        );
        assert!(!y.command.contains("--seed"));
    }

    #[test]
    fn a_plan_at_zero_ranks_first_and_a_mean_on_the_other_side_counts() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x:
    value: 0
    formula: \"=MC.Triangular(-1, 0, 5)\"
  y: {formula: \"=x\"}
  z: {formula: \"=x * 100 - 1\"}
monte_carlo:
  iterations: 1000
  seed: 3
  outputs:
    - variable: a.y
    - variable: a.z
",
        )]);
        let found = of(&file);
        let order: Vec<&str> = means(&found).iter().map(|f| f.output.as_str()).collect();
        // y is 0 at plan; z's mean, about 132, is across 0 from its -1
        assert_eq!(order, ["a.y", "a.z"]);
    }

    #[test]
    fn a_simulation_that_cannot_run_or_has_no_scalar_output_gives_no_mean() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: {value: 1, formula: \"=MC.Uniform(0, 2)\"}
monte_carlo:
  iterations: 100
  outputs:
    - variable: a.nothing
",
        )]);
        let found = of(&file);
        assert!(
            found.not_checked.iter().any(|n| n.name == "monte_carlo"),
            "{:?}",
            found.not_checked
        );
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: {value: 1, formula: \"=MC.Uniform(0, 2)\"}
t:
  n: [1, 2]
  m: \"=n * a.x\"
monte_carlo:
  iterations: 100
  outputs:
    - variable: t.m
",
        )]);
        assert_eq!(of(&file).checked.runs, 0);
    }

    /// A model with a simulation and no uncertain input has no mean apart
    /// from its plan: insights says nothing of it, as before simulate refused
    /// such a model (E-SIMULATE-NOTHING-TO-REPORT)
    #[test]
    fn a_simulation_with_nothing_uncertain_is_passed_over_quietly() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 4
  y: {formula: \"=x * 2\"}
monte_carlo:
  iterations: 100
  outputs:
    - variable: a.y
",
        )]);
        let found = of(&file);
        assert!(
            !found.not_checked.iter().any(|n| n.name == "monte_carlo"),
            "{:?}",
            found.not_checked
        );
        assert_eq!(found.checked.runs, 0);
    }

    #[test]
    fn a_run_that_fails_or_an_output_with_no_plan_is_not_checked() {
        // y fails at plan (x is 0 there) and in no run, so the simulation
        // runs but has no figure at plan; a bad sampling fails the run
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: {value: 0, formula: \"=MC.Uniform(1, 2)\"}
  y: {formula: \"=1 / x\"}
monte_carlo:
  iterations: 100
  seed: 1
  outputs:
    - variable: a.y
",
        )]);
        let found = of(&file);
        assert!(
            found
                .not_checked
                .iter()
                .any(|n| n.name == "a.y" && n.why == "is not calculated at plan"),
            "{:?}",
            found.not_checked
        );
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: {value: 1, formula: \"=MC.Uniform(0, 2)\"}
  y: {formula: \"=1 / (x - x)\"}
monte_carlo:
  iterations: 100
  seed: 1
  outputs:
    - variable: a.y
",
        )]);
        let found = of(&file);
        assert!(
            found.not_checked.iter().any(|n| n.name == "monte_carlo"),
            "{:?}",
            found.not_checked
        );
    }
}
