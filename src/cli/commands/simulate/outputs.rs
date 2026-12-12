//! The outputs of a simulation: which ones a run is asked for, a table
//! column as one output per row, and the results a game or the network gives
//! once the model is calculated.

use crate::error::{ForgeError, ForgeResult};

/// A simulation that would draw nothing, or report nothing, is refused,
/// saying what to add (E-SIMULATE-NOTHING-TO-REPORT): it used to run 10,000
/// times and print "Simulation complete" over no figures. A model with a
/// `decision:` section being decided reports that, so it needs no output,
/// and compares its options even with nothing uncertain. Whether anything is
/// uncertain is asked of the model as written (`as_read`), before a scenario
/// that may fix its uncertain inputs.
///
/// # Errors
///
/// Returns an error when no input is drawn from a distribution, or when
/// nothing is reported.
pub(super) fn something_to_simulate(
    config: &crate::monte_carlo::MonteCarloConfig,
    (model, as_read): (&crate::types::ParsedModel, &crate::types::ParsedModel),
    deciding: bool,
) -> ForgeResult<()> {
    // A distribution that cannot be read is said where it is drawn
    let drawn = crate::monte_carlo::uncertain::uncertain_inputs(as_read);
    if !deciding && drawn.is_ok_and(|u| u.is_empty()) {
        return Err(ForgeError::Validation(
            "Nothing to simulate: no input of the model is drawn from a distribution, so every \
             run would give the same figures. Write an uncertain input as one, as in \
             price: {value: 4, formula: \"=MC.Triangular(3.5, 4, 5)\"}"
                .to_string(),
        ));
    }
    if config.outputs.is_empty() && !deciding {
        let ends = crate::core::ArrayCalculator::new(model.clone()).graph_ends();
        return Err(ForgeError::Validation(nothing_to_report(&ends)));
    }
    Ok(())
}

/// What a simulation with no output says: the section to add, with the
/// formulas nothing else reads (the model's results) to choose from.
fn nothing_to_report(ends: &[String]) -> String {
    let first = ends
        .first()
        .map_or("<a formula of the model>", String::as_str);
    let said = format!(
        "Nothing to report: monte_carlo: names no output. Name one under it, as in\n  \
         monte_carlo:\n    outputs:\n      - variable: {first}"
    );
    match ends.len() {
        0 => said,
        n if n <= 8 => format!("{said}\nnaming a result of the model: {}", ends.join(", ")),
        n => format!(
            "{said}\nnaming a result of the model: {}, and {} more",
            ends[..8].join(", "),
            n - 8
        ),
    }
}

/// The outputs as simulated: a table column (`months.profit`) becomes one
/// output per row (`months.profit (row 1)`, ...), and each output learns
/// from the model whether its highest results are the worst (`better: lower`).
///
/// # Errors
///
/// Returns an error naming an output that is neither a scalar nor a column.
pub(super) fn expand_outputs(
    outputs: &[crate::monte_carlo::config::OutputConfig],
    model: &crate::types::ParsedModel,
) -> ForgeResult<Vec<crate::monte_carlo::config::OutputConfig>> {
    let mut expanded = Vec::new();
    for output in outputs {
        let var = &output.variable;
        let column = var.split_once('.').and_then(|(table, col)| {
            let t = model.tables.get(table)?;
            let meta = t
                .columns
                .get(col)
                .map(|c| c.metadata.clone())
                .or_else(|| t.row_formulas.contains_key(col).then(Default::default))?;
            Some((t.row_count(), meta))
        });
        if let Some((rows, metadata)) = column {
            for row in 0..rows {
                let mut one = output.clone();
                one.variable = format!("{var} (row {})", row + 1);
                one.row = Some((var.clone(), row));
                one.higher_is_worse = metadata.better.as_deref() == Some("lower");
                expanded.push(one);
            }
            continue;
        }
        let scalar = model
            .scalars
            .get(var)
            .or_else(|| model.scalars.get(&format!("outputs.{var}")))
            .or_else(|| model.scalars.get(&format!("scalars.{var}")));
        let Some(scalar) = scalar else {
            // A game's or the network's result is a scalar once calculated
            if model.names_calculated_result(var) {
                expanded.push(output.clone());
                continue;
            }
            return Err(ForgeError::Validation(format!(
                "monte_carlo output '{var}' is neither a scalar nor a table column of the model"
            )));
        };
        let mut one = output.clone();
        one.higher_is_worse = scalar.metadata.better.as_deref() == Some("lower");
        expanded.push(one);
    }
    Ok(expanded)
}

/// The outputs of `outputs` that `names` choose, in the order configured: a
/// name is an output's variable, or its last part when only one output ends
/// with it (`profit` for `year.profit`). No names chooses all of them.
///
/// # Errors
///
/// Returns an error for a name that is not an output, or that ends more than
/// one, listing the outputs.
pub(super) fn select_outputs(
    outputs: &[crate::monte_carlo::config::OutputConfig],
    names: &[String],
) -> ForgeResult<Vec<crate::monte_carlo::config::OutputConfig>> {
    if names.is_empty() {
        return Ok(outputs.to_vec());
    }
    let listed = || {
        outputs
            .iter()
            .map(|o| o.variable.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut chosen = vec![false; outputs.len()];
    for name in names {
        let index = if let Some(i) = outputs.iter().position(|o| &o.variable == name) {
            i
        } else {
            let suffix = format!(".{name}");
            let ends: Vec<usize> = (0..outputs.len())
                .filter(|&i| outputs[i].variable.ends_with(&suffix))
                .collect();
            match ends.as_slice() {
                [i] => *i,
                [] => {
                    return Err(ForgeError::Validation(format!(
                        "--output-var {name}: not an output of monte_carlo (outputs: {})",
                        listed()
                    )))
                },
                _ => {
                    let names: Vec<&str> =
                        ends.iter().map(|&i| outputs[i].variable.as_str()).collect();
                    return Err(ForgeError::Validation(format!(
                        "--output-var {name}: more than one output ends with it ({}); write \
                         the whole name",
                        names.join(", ")
                    )));
                },
            }
        };
        chosen[index] = true;
    }
    Ok(outputs
        .iter()
        .zip(chosen)
        .filter(|(_, keep)| *keep)
        .map(|(o, _)| o.clone())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::{simulate_core, SimulateOptions};

    fn write(dir: &std::path::Path, name: &str, text: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    /// The investigator's two cases of 2026-12-07 (E-SIMULATE-NOTHING-TO-REPORT):
    /// a model with no MC. input and one with no output each printed
    /// "Simulation complete" after 10,000 runs, over nothing.
    #[test]
    fn a_model_with_nothing_to_draw_or_nothing_to_report_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let refused = |name: &str, text: &str| {
            let path = write(dir.path(), name, text);
            simulate_core(&path, SimulateOptions::default())
                .map(|_| ())
                .unwrap_err()
                .to_string()
        };
        let fixed = "_forge_version: \"5.1.0\"\nprice: 4\nunits: 100\nprofit:\n  formula: \"=price * units\"\nmonte_carlo:\n  outputs:\n    - variable: profit\n";
        assert_eq!(
            refused("fixed.yaml", fixed),
            "Validation error: Nothing to simulate: no input of the model is drawn from a distribution, so every run would give the same figures. Write an uncertain input as one, as in price: {value: 4, formula: \"=MC.Triangular(3.5, 4, 5)\"}"
        );
        // A scenario does not excuse a model with nothing uncertain as written
        let path = write(
            dir.path(),
            "scenario.yaml",
            &format!("{fixed}scenarios:\n  dear:\n    price: 5\n"),
        );
        let options = SimulateOptions {
            scenario: Some("dear"),
            ..SimulateOptions::default()
        };
        let said = simulate_core(&path, options)
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert!(
            said.starts_with("Validation error: Nothing to simulate:"),
            "{said}"
        );
        let silent = "_forge_version: \"5.1.0\"\nprice:\n  formula: \"=MC.Triangular(3.5, 4, 5)\"\nunits: 100\nrevenue:\n  formula: \"=price * units\"\nprofit:\n  formula: \"=revenue - 300\"\n";
        assert_eq!(
            refused("silent.yaml", silent),
            "Validation error: Nothing to report: monte_carlo: names no output. Name one under it, as in\n  monte_carlo:\n    outputs:\n      - variable: profit\nnaming a result of the model: profit"
        );
    }

    /// With no formula the section is all it can show; past eight results
    /// the rest are counted
    #[test]
    fn the_results_to_choose_from_are_listed_up_to_eight() {
        assert_eq!(
            super::nothing_to_report(&[]),
            "Nothing to report: monte_carlo: names no output. Name one under it, as in\n  monte_carlo:\n    outputs:\n      - variable: <a formula of the model>"
        );
        let ends: Vec<String> = (1..=10).map(|i| format!("r{i}")).collect();
        assert!(super::nothing_to_report(&ends).ends_with(
            "\nnaming a result of the model: r1, r2, r3, r4, r5, r6, r7, r8, and 2 more"
        ));
    }

    /// The README's uncertain month (`examples/bagel/bagel_mini_simulate.yaml`),
    /// worked out without Forge. Its profit is linear in the dozens a day `d`:
    /// 403.2 d - 26,174 (a margin of 16 - 2.56 on 30 days, staff of 680.80 a
    /// day and 5,750 of rent). `d` is triangular on 40, 55 and 90, whose
    /// distribution and its inverse are closed forms: P(d > x) is
    /// (90 - x)^2 / (50 * 35) above 55, the p-quantile is 40 + sqrt(p * 50 * 15)
    /// below 0.3 and 90 - sqrt((1 - p) * 50 * 35) above, and the mean is
    /// 185 / 3. The 10,000 draws land within sampling error of each.
    #[test]
    fn the_readmes_uncertain_month_is_the_triangulars_closed_form() {
        let result = simulate_core(
            std::path::Path::new("examples/bagel/bagel_mini_simulate.yaml"),
            SimulateOptions::default(),
        )
        .unwrap();
        let profit = &result.outputs["month.profit"];
        let at = |d: f64| 403.2f64.mul_add(d, -26_174.0);
        let break_even: f64 = 26_174.0 / 403.2;
        let chance = (90.0 - break_even).powi(2) / 1750.0;
        assert!((profit.threshold_probabilities["> 0"] - chance).abs() < 0.002);
        assert!((profit.statistics.mean - at(185.0 / 3.0)).abs() < 5.0);
        let p5 = at(40.0 + (0.05f64 * 750.0).sqrt());
        let p95 = at(90.0 - (0.05f64 * 1750.0).sqrt());
        assert!((profit.statistics.percentiles[&5] - p5).abs() < 5.0);
        assert!((profit.statistics.percentiles[&95] - p95).abs() < 5.0);
        assert!(profit.at_plan.is_some_and(|v| (v - at(55.0)).abs() < 1e-9));
    }

    /// A network's posterior is an output, and a prior that reads an MC.*
    /// input moves with it (ADR-074, step 6): in each run, by Bayes' rule,
    /// the partner is a defector after one defection with
    /// p (1 - e) / (p (1 - e) + (1 - p) e), for that run's share p.
    #[test]
    fn a_prior_that_reads_an_uncertain_input_moves_run_by_run() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            "m.yaml",
            r#"_forge_version: "5.6.0"
i:
  p:
    formula: "=MC.Uniform(0.01, 0.3)"
  e: 0.05
bayesian_network:
  nodes:
    partner: {states: [cooperator, defector], prior: [=1 - i.p, =i.p]}
    move: {states: [cooperate, defect], parents: [partner], cpt: {cooperator: [=1 - i.e, =i.e], defector: [=i.e, =1 - i.e]}}
  queries:
    one: {node: partner, evidence: {move: defect}}
monte_carlo:
  iterations: 100
  seed: 11
  outputs:
    - variable: bayesian_network.one.defector
"#,
        );
        let result = simulate_core(&path, SimulateOptions::default()).unwrap();
        let posterior = &result.outputs["bayesian_network.one.defector"].samples;
        let share = &result.input_samples["i.p"];
        assert_eq!(posterior.len(), 100);
        let mut seen = std::collections::BTreeSet::new();
        for (got, p) in posterior.iter().zip(share) {
            let by_hand = p * 0.95 / (1.0 - p).mul_add(0.05, p * 0.95);
            assert!((got - by_hand).abs() < 1e-12, "{got} at {p}");
            seen.insert(got.to_bits());
        }
        let moved = seen.len();
        assert!(moved > 90, "the posterior moves: {moved}");
    }

    /// A column of data and a column of row formulas are each one output
    /// per row: 2 and 3 times a run's draw of u
    #[test]
    fn a_column_is_an_output_for_each_row() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            "m.yaml",
            "_forge_version: \"5.1.0\"\ni:\n  u:\n    formula: \"=MC.Uniform(0, 1)\"\nt:\n  x: [2, 3]\n  y: \"=x * i.u\"\nmonte_carlo:\n  iterations: 100\n  seed: 3\n  outputs:\n    - variable: t.x\n    - variable: t.y\n",
        );
        let result = simulate_core(&path, SimulateOptions::default()).unwrap();
        let mut names: Vec<&String> = result.outputs.keys().collect();
        names.sort();
        assert_eq!(
            names,
            ["t.x (row 1)", "t.x (row 2)", "t.y (row 1)", "t.y (row 2)"]
        );
        let draws = &result.input_samples["i.u"];
        for (y, u) in result.outputs["t.y (row 2)"].samples.iter().zip(draws) {
            assert!((y - 3.0 * u).abs() < 1e-12, "{y} at {u}");
        }
    }

    /// The R comparison's spec `exponential_slow`
    /// (`validation/r/tests/analytics/monte_carlo.yaml`): R's `rexp(n, 0.1)`
    /// has mean and sd 1/rate = 10 and median ln(2)/rate = 6.93, its 5th
    /// and 95th percentiles 0.51 and 29.96 (`qexp`), each within the spec's
    /// tolerance: 2% for the mean, 10% for the sd, 5% for a percentile
    /// (ADR-091)
    #[test]
    fn an_exponential_input_is_simulated_as_r_draws_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            "wait.yaml",
            "_forge_version: \"5.1.0\"\nwait:\n  formula: \"=MC.Exponential(10)\"\ndays:\n  formula: \"=wait * 1\"\nmonte_carlo:\n  iterations: 10000\n  seed: 42\n  outputs:\n    - variable: days\n",
        );
        let result = simulate_core(&path, SimulateOptions::default()).unwrap();
        let stats = &result.outputs["days"].statistics;
        let near = |got: f64, r: f64, tolerance: f64| (got - r).abs() <= tolerance * r;
        assert!(near(stats.mean, 10.0, 0.02), "mean {}", stats.mean);
        assert!(near(stats.std_dev, 10.0, 0.10), "sd {}", stats.std_dev);
        for (p, r) in [(5, 0.51), (50, 6.93), (95, 29.96)] {
            let got = stats.percentiles[&p];
            assert!(near(got, r, 0.05), "P{p} {got}");
        }
        // Its plan figure is its mean, 10
        let plan = &result.plan_inputs["wait"];
        assert_eq!(
            (plan.value.to_bits(), plan.from),
            (10.0_f64.to_bits(), "mean")
        );
    }
}
