//! Check 4 of ADR-082: a driver's sign is borrowed. A simulated driver is in
//! a `correlations:` entry, and its rank correlation with the output has the
//! opposite sign from the output's own move across the input's sweep, with
//! everything else at plan: a dearer cord of wood shows as a positive driver
//! of profit because it rides on the cold winters it is correlated with
//! (F-DRIVERS-CORRELATED). A correlated driver whose signs agree gives
//! nothing, and neither does one whose rank correlation is within three
//! standard errors of 0, where its sign is sampling.

use super::mean::{command, Simulated};
use super::{figure, sweep, Finding, Run, STANDARD_ERRORS};
use crate::cli::commands::analysis::calculate_with_override;
use crate::core::precision::count;
use crate::monte_carlo::Driver;
use crate::types::ParsedModel;
use serde::Serialize;

/// An input a driver is correlated with, and the coefficient.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Correlated {
    pub input: String,
    pub coefficient: f64,
}

/// The figures of a borrowed sign.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    /// The driver's rank correlation with the output, in the simulation
    pub rank_correlation: f64,
    /// The output at the two ends of the input's sweep, everything else at
    /// plan, and the sweep
    pub alone: [f64; 2],
    pub range: sweep::Range,
    pub correlated_with: Vec<Correlated>,
    /// `forge sensitivity` over the sweep: the output's own move
    pub alone_command: String,
}

/// The drivers of each simulated output whose sign comes through a
/// correlation, `model` being the model at plan.
pub(super) fn check(model: &ParsedModel, simulated: &Simulated, run: &mut Run<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (output, result) in &simulated.result.outputs {
        let runs = count(result.statistics.count);
        let plan = result.at_plan.unwrap_or_default();
        for driver in &result.drivers {
            let correlated = !driver.correlated_with.is_empty();
            if correlated && driver.rank_correlation.abs() > STANDARD_ERRORS / runs.sqrt() {
                let input_plan = simulated
                    .result
                    .plan_inputs
                    .get(&driver.input)
                    .map_or(0.0, |p| p.value);
                findings.extend(on_driver(
                    model,
                    (output, plan),
                    (driver, input_plan),
                    simulated.seed,
                    run,
                ));
            }
        }
    }
    findings
}

fn on_driver(
    model: &ParsedModel,
    (output, plan): (&str, f64),
    (driver, input_plan): (&Driver, f64),
    seed: Option<u64>,
    run: &mut Run<'_>,
) -> Option<Finding> {
    let input = &driver.input;
    let range = sweep::of(run, input, input_plan)?;
    let (text, _, range) = sweep::points(range, input_plan)?;
    run.calculations += 2;
    let at = |x: f64| calculate_with_override(model, input, x, output).ok();
    let (Some(first), Some(last)) = (at(range.low), at(range.high)) else {
        run.skip(
            input,
            format!("was not moved alone: {output} fails at an end of its sweep"),
        );
        return None;
    };
    let alone = [first, last];
    let own = alone[1] - alone[0];
    if own * driver.rank_correlation >= 0.0 {
        return None;
    }
    let sign = |x: f64| if x > 0.0 { "positive" } else { "negative" };
    let way = if own > 0.0 { "raises" } else { "lowers" };
    let with: Vec<String> = driver
        .correlated_with
        .iter()
        .map(|(other, coefficient)| format!("{coefficient} with {other}"))
        .collect();
    let says = format!(
        "{input} shows as a {} driver of {output} (rank correlation {:.3}), yet moving it alone \
         from {} to {} {way} {output} by {}: its sign comes through its correlation of {}.",
        sign(driver.rank_correlation),
        driver.rank_correlation,
        figure(range.low),
        figure(range.high),
        figure(own.abs()),
        with.join(" and "),
    );
    Some(Finding {
        check: "borrowed_sign",
        output: output.to_string(),
        also: Vec::new(),
        input: Some(input.clone()),
        plan,
        command: command(run, output, seed),
        says,
        weight: driver.rank_correlation.abs(),
        figures: super::Figures::Borrowed(Figures {
            rank_correlation: driver.rank_correlation,
            alone,
            range,
            correlated_with: driver
                .correlated_with
                .iter()
                .map(|(input, coefficient)| Correlated {
                    input: input.clone(),
                    coefficient: *coefficient,
                })
                .collect(),
            alone_command: sweep::command(run, input, &text, output),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{files, of};
    use super::super::{Figures as Any, Finding};
    use super::*;
    use crate::cli::forge;

    fn borrowed(finding: &Finding) -> Option<&Figures> {
        match &finding.figures {
            Any::Borrowed(f) => Some(f),
            _ => None,
        }
    }

    fn signs(found: &super::super::Insights) -> Vec<&Finding> {
        found
            .findings
            .iter()
            .filter(|f| f.check == "borrowed_sign")
            .collect()
    }

    /// A sauna's year: cold winters bring visitors, and the wood that heats
    /// it costs more in a cold winter. Wood only ever lowers profit, yet it
    /// moves with the winter, which raises it more. The staff hours are
    /// correlated with an input nothing reads, and move profit too little
    /// for their rank correlation to be more than sampling.
    const WINTER: &str = "_forge_version: \"5.1.0\"
a:
  winter_lift:
    value: 0.5
    formula: \"=MC.Uniform(0, 1)\"
  wood_per_cord:
    value: 300
    formula: \"=MC.Normal(300, 30)\"
  cords: 40
  hours: {value: 10, formula: \"=MC.Uniform(8, 12)\"}
  spare: {value: 1, formula: \"=MC.Uniform(0, 2)\"}
year:
  profit:
    formula: \"=50000 * a.winter_lift - a.wood_per_cord * a.cords - a.hours * 10\"
monte_carlo:
  iterations: 2000
  seed: 11
  correlations:
    - variables: [a.winter_lift, a.wood_per_cord]
      coefficient: 0.8
    - variables: [a.hours, a.spare]
      coefficient: 0.5
  outputs:
    - variable: year.profit
";

    #[test]
    fn dearer_wood_shows_as_a_positive_driver_through_the_cold_winters() {
        let (_dir, file) = files(&[("m.yaml", WINTER)]);
        let found = of(&file);
        let all = signs(&found);
        assert_eq!(all.len(), 1, "{:?}", found.findings);
        let wood = all[0];
        assert_eq!(wood.input.as_deref(), Some("a.wood_per_cord"));
        let f = borrowed(wood).unwrap();
        assert!(f.rank_correlation > 0.3, "{f:?}");
        assert!(f.alone[1] < f.alone[0], "{f:?}");
        assert_eq!(f.range.from, "distribution");
        assert!(
            wood.says
                .starts_with("a.wood_per_cord shows as a positive driver of year.profit"),
            "{}",
            wood.says
        );
        assert!(
            wood.says.contains(
                " lowers year.profit by 4,000: its sign comes through its \
                 correlation of 0.8 with a.winter_lift."
            ),
            "{}",
            wood.says
        );
        let words: Vec<&str> = wood.command.split_whitespace().skip(1).collect();
        let out = forge(&words).printed();
        assert!(out.contains("(correlated 0.8 with a.winter_lift)"), "{out}");
        assert!(f.alone_command.ends_with(" --plan"), "{}", f.alone_command);
        // A break-even is not a borrowed sign
        let bagel = of(std::path::Path::new("examples/bagel/bagel.yaml"));
        assert!(borrowed(&bagel.findings[0]).is_none());
    }

    #[test]
    fn a_negative_sign_borrowed_and_signs_that_agree() {
        // Each cord is sold on, so it raises profit alone; and it is cheaper
        // in a cold winter, so it shows as a negative driver
        let model = WINTER
            .replace("- a.wood_per_cord * a.cords", "+ a.wood_per_cord * a.cords")
            .replace("coefficient: 0.8", "coefficient: -0.8");
        let (_dir, file) = files(&[("m.yaml", &model)]);
        let found = of(&file);
        let all = signs(&found);
        assert_eq!(all.len(), 1, "{:?}", found.findings);
        assert!(
            all[0].says.contains("shows as a negative driver"),
            "{}",
            all[0].says
        );
        assert!(
            all[0].says.contains(" raises year.profit by "),
            "{}",
            all[0].says
        );
        // Bought, and cheaper in a cold winter: its sign is its own
        let model = WINTER.replace("coefficient: 0.8", "coefficient: -0.8");
        let (_dir, file) = files(&[("m.yaml", &model)]);
        assert_eq!(signs(&of(&file)).len(), 0);
    }

    #[test]
    fn a_driver_with_no_sweep_or_one_that_fails_at_an_end_is_left_alone() {
        let simulated = Simulated {
            result: crate::monte_carlo::SimulationResult {
                config: crate::monte_carlo::MonteCarloConfig::default(),
                iterations_completed: 0,
                execution_time_ms: 0,
                outputs: indexmap::IndexMap::new(),
                input_samples: std::collections::HashMap::new(),
                plan_inputs: indexmap::IndexMap::new(),
                correlations: Vec::new(),
                decision: None,
                warnings: Vec::new(),
            },
            seed: None,
        };
        // Swept half to one and a half times: low fails at 1, high at 3
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 0
  low: 2
  high: 2
  y: {formula: \"=1 / (low - 1) + 1 / (high - 3) + x\"}
",
        )]);
        let model = crate::parser::parse_model(&file).unwrap_or_default();
        let mut run = Run::new(&file);
        let driver = |input: &str| Driver {
            input: input.to_string(),
            rank_correlation: 0.5,
            correlated_with: vec![("a.z".to_string(), 0.5)],
        };
        let left = |input: &str, plan: f64, run: &mut Run<'_>| {
            on_driver(&model, ("a.y", 1.0), (&driver(input), plan), None, run)
        };
        assert_eq!(left("a.x", 0.0, &mut run), None);
        assert_eq!(left("a.low", 2.0, &mut run), None);
        assert_eq!(left("a.high", 2.0, &mut run), None);
        assert!(
            run.not_checked
                .iter()
                .any(|n| n.name == "a.low" && n.why.contains("fails at an end of its sweep")),
            "{:?}",
            run.not_checked
        );
        // A range of no width has no points
        run.ranges.insert(
            "a.low".to_string(),
            sweep::Range {
                low: 2.0,
                high: 2.0,
                from: "tornado",
            },
        );
        assert_eq!(left("a.low", 2.0, &mut run), None);
        assert_eq!(check(&model, &simulated, &mut run), Vec::<Finding>::new());
    }
}
