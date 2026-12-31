//! A model's decision made on its simulation's draws (ADR-083, decisions 3
//! to 5): each option calculated at every draw the simulation made, the
//! same draws for every option, then the best choice, EVPI and each
//! uncertain input's value from those.

use super::iteration::evaluate_iteration;
use crate::core::array_calculator::{ArrayCalculator, CalcPlan};
use crate::error::{ForgeError, ForgeResult};
use crate::monte_carlo::decision::{decide, DecisionFigures, InputDraws};
use crate::monte_carlo::SimulationResult;
use crate::types::{parse_row_input_name, Decision, ParsedModel};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// The uncertain inputs of `result` sorted for valuing `objective`, each in
/// name order (ADR-083, decision 5):
/// - those to value, with their draws;
/// - those worth 0 unvalued: `objective` reads none of them, and no chain of
///   `correlations:` entries joins one to an input it reads, or to a row of
///   an uncertain column;
/// - the uncertain columns (`t.shock` for its rows), which are many inputs
///   and are not valued.
///
/// The objective reads the same inputs under every option, since an option
/// sets values and no formula.
fn uncertain_inputs<'a>(
    model: &ParsedModel,
    objective: &str,
    result: &'a SimulationResult,
) -> (Vec<InputDraws<'a>>, Vec<String>, Vec<String>) {
    let rows = result
        .input_samples
        .keys()
        .filter(|name| parse_row_input_name(name).is_some())
        .cloned();
    // The rows of a column count as read for a correlation's sake: a column
    // is not valued, but an input correlated with one of its rows is
    let mut read: BTreeSet<String> = ArrayCalculator::new(model.clone())
        .inputs_of_scalar(objective)
        .into_iter()
        .chain(rows)
        .collect();
    while let Some((a, b, _)) = result
        .correlations
        .iter()
        .find(|(a, b, _)| read.contains(a) != read.contains(b))
    {
        read.insert(a.clone());
        read.insert(b.clone());
    }
    let mut names: Vec<&String> = result.input_samples.keys().collect();
    names.sort();
    let mut valued = Vec::new();
    let mut not_read = Vec::new();
    let mut columns: Vec<String> = Vec::new();
    for name in names {
        if let Some((table, column, _)) = parse_row_input_name(name) {
            columns.push(format!("{table}.{column}"));
        } else if read.contains(name) {
            valued.push((name.as_str(), result.input_samples[name].as_slice()));
        } else {
            not_read.push(name.clone());
        }
    }
    columns.dedup();
    (valued, not_read, columns)
}

/// `decision` of `model`, on the draws of `result`, the model's simulation.
///
/// An option that sets nothing uses the simulation's own runs when it has
/// the objective as an output; every other option is calculated again at
/// each draw.
///
/// # Errors
///
/// Returns an error if the objective is not a scalar of the model, an
/// option sets an input it cannot (see [`ParsedModel::with_option`]), or an
/// option fails at a draw, naming the option and the draw.
pub(super) fn on_draws(
    model: &ParsedModel,
    decision: &Decision,
    plan: &Rc<CalcPlan>,
    result: &SimulationResult,
) -> ForgeResult<DecisionFigures> {
    let objective = model
        .resolve_scalar_name(&decision.objective)
        .map_err(|_| {
            ForgeError::Validation(format!(
                "The decision's objective '{}' is not a scalar of the model (ADR-083)",
                decision.objective
            ))
        })?;
    let outputs = [(objective.clone(), None)];
    let runs = result.iterations_completed;
    let options = decision
        .options
        .iter()
        .map(|(name, option)| {
            let own = result
                .outputs
                .get(&objective)
                .filter(|_| option.scalars.is_empty());
            if let Some(simulated) = own {
                return Ok((name.clone(), simulated.samples.clone()));
            }
            let chosen = model.with_option(name).map_err(ForgeError::Validation)?;
            let draws = (0..runs)
                .map(|n| {
                    let inputs: HashMap<String, f64> = result
                        .input_samples
                        .iter()
                        .map(|(input, draws)| (input.clone(), draws[n]))
                        .collect();
                    evaluate_iteration(&chosen, plan, &outputs, &inputs, true)
                        .map(|mut values| values.remove(&objective).unwrap_or_default())
                        .map_err(|e| {
                            ForgeError::Eval(format!(
                                "Option '{name}' of the decision, at draw {}: {e}",
                                n + 1
                            ))
                        })
                })
                .collect::<ForgeResult<Vec<f64>>>()?;
            Ok((name.clone(), draws))
        })
        .collect::<ForgeResult<Vec<_>>>()?;
    let (inputs, not_read, not_checked) = uncertain_inputs(model, &objective, result);
    decide(&objective, decision.minimize, &options, &inputs)
        .map(|figures| DecisionFigures {
            not_read,
            not_checked,
            ..figures
        })
        .map_err(ForgeError::Validation)
}

#[cfg(test)]
pub(super) mod tests {
    use crate::cli::{simulate_core, SimulateOptions};
    use crate::monte_carlo::decision::DecisionFigures;

    /// The summer stall of ADR-083: open or closed, the weather decides
    /// (half the draws each, with Latin hypercube sampling), and a common
    /// cost is paid either way
    pub(in crate::cli::commands::simulate) const STALL: &str = "_forge_version: \"5.7.0\"\nstall:\n  open: 1\n  weather:\n    value: 0.45\n    \
                         formula: \"=MC.Discrete({0.3, 0.6}, {0.5, 0.5})\"\n  cost:\n    value: 1\n    \
                         formula: \"=MC.Uniform(0.9, 1.1)\"\nseason:\n  profit: {formula: \"=stall.open * \
                         (30000 * stall.weather - 12000) - 2000 * stall.cost\"}\nmonte_carlo:\n  \
                         iterations: 1000\n  seed: 7\n  sampling: latin_hypercube\n  outputs:\n    - \
                         variable: season.profit\ndecision:\n  maximize: season.profit\n  options:\n    \
                         open: {}\n    closed: {scalars: {stall.open: 0}}\n";

    fn decided(text: &str) -> Result<Option<DecisionFigures>, String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stall.yaml");
        std::fs::write(&path, text).unwrap();
        let options = SimulateOptions {
            decision: true,
            ..SimulateOptions::default()
        };
        simulate_core(&path, options)
            .map(|r| r.decision)
            .map_err(|e| e.to_string())
    }

    fn close(a: f64, b: f64, within: f64) -> bool {
        (a - b).abs() <= within
    }

    /// The decision a file gives, as `simulate_core` makes it. Knowing one
    /// input never gains more than knowing them all, so no input's estimate
    /// is above the EVPI, on any file (ADR-083, decision 5).
    fn figures(text: &str) -> DecisionFigures {
        let decided = decided(text);
        assert!(matches!(decided, Ok(Some(_))), "{decided:?}");
        let d = decided.unwrap_or_default().unwrap_or_default();
        for input in &d.inputs {
            assert!(input.estimate <= d.evpi, "{input:?} above {}", d.evpi);
            assert!(input.value <= d.evpi, "{input:?} above {}", d.evpi);
        }
        d
    }

    /// An example of `examples/questions/`, made format 5.7.0, with `group`
    /// and `decision` added at its end
    fn example(text: &str, group: &str, decision: &str) -> String {
        format!(
            "{}{group}{decision}",
            text.replace("_forge_version: \"5.1.0\"", "_forge_version: \"5.7.0\"")
        )
    }

    /// The stall at 730 / 1,500 of its size: open earns 14,600 x 0.3 - 5,840
    /// = -1,460 or 14,600 x 0.6 - 5,840 = 2,920, 730 on average, and knowing
    /// the weather 1,460, so the lead and the EVPI are 730 by hand. Each was
    /// printed as "about 73" (E-SIMULATE-ABOUT-DROPS-ZEROS)
    #[test]
    fn an_evpi_of_730_is_printed_as_730() {
        let d = figures(&STALL.replace("30000", "14600").replace("12000", "5840"));
        let lines = super::super::decision_print::decision_lines(&d);
        for line in [
            "Best: open, ahead of closed by about 730; the simulation tells the two apart",
            "Knowing every uncertain input before choosing (EVPI) is worth about 730; a study that costs more is not worth buying",
        ] {
            assert!(lines.iter().any(|l| l == line), "{line}: {lines:#?}");
        }
    }

    #[test]
    fn the_stall_by_hand_on_the_simulations_draws() {
        let d = figures(STALL);
        assert_eq!(d.best, "open");
        assert_eq!(d.runs, 1000);
        // Open −500 against closed −2,000, the common cost's mean apart
        assert!(close(d.options[0].mean, -500.0, 1.0), "{d:?}");
        assert!(close(d.options[1].mean, -2_000.0, 1.0), "{d:?}");
        // Exactly half the draws are a bad summer, where closing saves 3,000
        assert!(close(d.evpi, 1_500.0, 1e-6), "{}", d.evpi);
        assert!(close(d.options[1].best_share, 0.5, 1e-12));
        assert!(close(d.runner_up.difference, 1_500.0, 1e-6));
        assert!(d.runner_up.told_apart, "{:?}", d.runner_up);
    }

    /// The weather takes two values, so its draws are grouped by value, and
    /// its value is the EVPI, 1,500: in a bad summer closing gains 3,000.
    /// The common cost is paid under both options and never changes the
    /// choice: 0, in 20 blocks of its ranks.
    #[test]
    fn the_stall_s_weather_is_worth_the_evpi_and_its_cost_nothing() {
        let d = figures(STALL);
        let names: Vec<&str> = d.inputs.iter().map(|v| v.input.as_str()).collect();
        assert_eq!(names, ["stall.weather", "stall.cost"]);
        let (weather, cost) = (&d.inputs[0], &d.inputs[1]);
        assert!(close(weather.value, 1_500.0, 1e-6), "{weather:?}");
        assert_eq!(weather.estimate.to_bits(), d.evpi.to_bits());
        assert_eq!((weather.by_value, weather.groups), (true, 2));
        assert_eq!(cost.value.to_bits(), 0.0_f64.to_bits());
        assert_eq!((cost.by_value, cost.groups), (false, 20));
        assert_eq!((d.not_read.len(), d.not_checked.len()), (0, 0));
    }

    /// F-VALUE-OF-INFORMATION-UNSURE-ZERO: at 5,000 runs an input worth
    /// little is not told from 0, and its line says so rather than 0. Going
    /// earns 0.02 + x + 0.05 y, x and y standard normals, against 0 for
    /// stopping. Knowing y first, one goes when 0.02 + 0.05 y > 0, so y is
    /// worth E[max(0.02 + 0.05 Z, 0)] less 0.02, which is 0.02 Phi(0.4) +
    /// 0.05 phi(0.4) less 0.02 = 0.02 * 0.655422 + 0.05 * 0.368270 less
    /// 0.02 = 0.0115219, by hand (scipy.stats.norm gives the same). z is
    /// read by nothing: 0.
    #[test]
    fn an_input_the_runs_cannot_tell_from_0_is_not_printed_as_0() {
        let text = "_forge_version: \"5.7.0\"\nplan:\n  go: 1\n  x:\n    value: 0\n    \
                    formula: \"=MC.Normal(0, 1)\"\n  y:\n    value: 0\n    formula: \
                    \"=MC.Normal(0, 1)\"\n  z:\n    value: 0\n    formula: \"=MC.Normal(0, \
                    1)\"\nresult:\n  profit: {formula: \"=plan.go * (0.02 + plan.x + 0.05 * \
                    plan.y)\"}\nmonte_carlo:\n  iterations: 5000\n  seed: 5\n  sampling: \
                    latin_hypercube\n  outputs:\n    - variable: result.profit\ndecision:\n  \
                    maximize: result.profit\n  options:\n    go: {}\n    stop: {scalars: \
                    {plan.go: 0}}\n";
        let d = figures(text);
        let y = d.inputs.iter().find(|i| i.input == "plan.y").unwrap();
        assert_eq!(y.value.to_bits(), 0.0_f64.to_bits(), "{y:?}");
        let under = y.under().unwrap();
        assert!(under > 0.011_521_9, "{y:?}");
        let lines = super::super::decision_print::decision_lines(&d);
        let line = lines.iter().find(|l| l.contains("plan.y")).unwrap();
        assert!(
            line.ends_with("plan.y  under about 0.0491, which 5,000 runs cannot tell from 0"),
            "{line}"
        );
        assert!(
            lines.contains(&"Not read by result.profit, worth 0: plan.z".to_string()),
            "{lines:?}"
        );
    }

    /// The blind cases' models (ADR-090), written by a fresh agent from
    /// ADR-083's addendum alone: going earns `profit` against 0 for
    /// stopping, at 5,000 runs, with `inputs` the extra lines of plan
    fn blind(inputs: &str, profit: &str, seed: u64, goal: &str) -> DecisionFigures {
        figures(&format!(
            "_forge_version: \"5.7.0\"\nplan:\n  go: 1\n  x: {{value: 0, formula: \"=MC.Normal(0, \
             1)\"}}\n{inputs}result:\n  profit: {{formula: \"={profit}\"}}\nmonte_carlo:\n  \
             iterations: 5000\n  seed: {seed}\n  sampling: latin_hypercube\n  outputs:\n    - \
             variable: result.profit\ndecision:\n  {goal}: result.profit\n  options:\n    go: \
             {{}}\n    stop: {{scalars: {{plan.go: 0}}}}\n"
        ))
    }

    fn input<'a>(
        d: &'a DecisionFigures,
        name: &str,
    ) -> &'a crate::monte_carlo::decision::InputValue {
        d.inputs.iter().find(|i| i.input == name).unwrap()
    }

    /// A value is told within 4 standard errors of the truth, or bounded
    /// at or above it
    fn covers(i: &crate::monte_carlo::decision::InputValue, truth: f64) -> bool {
        i.under().map_or_else(
            || (i.value - truth).abs() <= 4.0 * i.standard_error,
            |b| b >= truth,
        )
    }

    /// Model A: 0.02 + x. EVPPI(x) = 0.02 Phi(0.02) + phi(0.02) - 0.02 =
    /// 0.389022 (scipy). Never printed as 0; told or bounded in 48 seeds of 50
    #[test]
    fn blind_model_a_one_input() {
        let mut held = 0;
        for seed in 1..=50 {
            let d = blind("", "plan.go * (0.02 + plan.x)", seed, "maximize");
            assert_eq!(d.best, "go");
            let x = input(&d, "plan.x");
            assert!(
                [x.value > 0.0, x.under().is_some()].contains(&true),
                "{x:?}"
            );
            held += usize::from(covers(x, 0.389_022));
        }
        assert!(held >= 48, "{held}");
    }

    /// Model B: 10 + u, u uniform on 0 to 1, never below stopping's 0, so
    /// u's value is exactly 0: never printed as a positive value told
    /// apart; the same when minimizing the cost
    #[test]
    fn blind_model_b_an_input_that_never_changes_the_choice() {
        let u = "  u: {value: 0.5, formula: \"=MC.Uniform(0, 1)\"}\n";
        for (profit, goal) in [
            ("plan.go * (10 + plan.u)", "maximize"),
            ("-plan.go * (10 + plan.u)", "minimize"),
        ] {
            let d = blind(u, profit, 5, goal);
            let u = input(&d, "plan.u");
            assert_eq!(u.value.to_bits(), 0.0_f64.to_bits(), "{u:?}");
        }
        let max = blind(u, "plan.go * (10 + plan.u)", 5, "maximize");
        let min = blind(u, "-plan.go * (10 + plan.u)", 5, "minimize");
        assert_eq!(input(&max, "plan.u").under(), input(&min, "plan.u").under());
    }

    /// Model C: z read by nothing is listed as not read; read as 0 * z it
    /// is valued, and is 0 or bounded, never a positive value
    #[test]
    fn blind_model_c_an_input_read_and_one_not() {
        let z = "  z: {value: 0, formula: \"=MC.Normal(0, 1)\"}\n";
        let d = blind(z, "plan.go * (0.02 + plan.x)", 5, "maximize");
        assert_eq!(d.not_read, ["plan.z"]);
        assert!(d.inputs.iter().all(|i| i.input != "plan.z"));
        assert!(covers(input(&d, "plan.x"), 0.389_022));
        let read = blind(z, "plan.go * (0.02 + plan.x + 0 * plan.z)", 5, "maximize");
        assert!(read.not_read.is_empty(), "{:?}", read.not_read);
        assert_eq!(input(&read, "plan.z").value.to_bits(), 0.0_f64.to_bits());
    }

    /// Model D: 0.02 + x + 0.1 w. EVPPI(x) 0.389022, and EVPPI(w) is 0.1
    /// times (phi(0.2) plus 0.2 Phi(0.2)) less 0.02 = 0.030689 (scipy). x
    /// first; w told or bounded at or above its value in 48 seeds of 50
    #[test]
    fn blind_model_d_a_large_and_a_small_input() {
        let w = "  w: {value: 0, formula: \"=MC.Normal(0, 1)\"}\n";
        let mut held = 0;
        for seed in 1..=50 {
            let d = blind(
                w,
                "plan.go * (0.02 + plan.x + 0.1 * plan.w)",
                seed,
                "maximize",
            );
            assert_eq!(d.inputs[0].input, "plan.x", "{seed}");
            assert!(covers(input(&d, "plan.x"), 0.389_022), "{seed}");
            held += usize::from(covers(input(&d, "plan.w"), 0.030_689));
        }
        assert!(held >= 48, "{held}");
    }

    /// Model E: 0.5 + x + 0.1 w. EVPPI(x) = 0.197797, EVPPI(w) = 5.3e-9
    /// (scipy): w is 0 or bounded, never a value told apart
    #[test]
    fn blind_model_e_a_tiny_value() {
        let w = "  w: {value: 0, formula: \"=MC.Normal(0, 1)\"}\n";
        let d = blind(w, "plan.go * (0.5 + plan.x + 0.1 * plan.w)", 5, "maximize");
        assert!(covers(input(&d, "plan.x"), 0.197_797));
        assert_eq!(input(&d, "plan.w").value.to_bits(), 0.0_f64.to_bits());
    }

    /// Four inputs and a column. Demand decides whether to go; a survey the
    /// profit does not read is correlated 0.8 with demand, so knowing it
    /// tells about demand and is worth something, less than demand; the
    /// cost is paid either way; rain is read by nothing and correlated with
    /// nothing, so it is worth 0 unvalued. The column of shocks is many
    /// inputs, not valued.
    const FOUR: &str = "_forge_version: \"5.7.0\"\nplan:\n  go: 1\n  demand:\n    value: 0\n    \
                        formula: \"=MC.Normal(0, 1)\"\n  survey:\n    value: 0\n    formula: \
                        \"=MC.Normal(0, 1)\"\n  cost:\n    value: 1\n    formula: \"=MC.Uniform(0.9, \
                        1.1)\"\n  rain:\n    value: 0\n    formula: \"=MC.Normal(0, 1)\"\nt:\n  n: [1, \
                        2, 3]\n  shock: \"=MC.Normal(0, 0.1)\"\nresult:\n  profit: {formula: \"=plan.go \
                        * (plan.demand - 0.2) - plan.cost + SUM(t.shock)\"}\nmonte_carlo:\n  \
                        iterations: 5000\n  seed: 11\n  sampling: latin_hypercube\n  outputs:\n    - \
                        variable: result.profit\n  correlations:\n    - variables: [plan.demand, \
                        plan.survey]\n      coefficient: 0.8\ndecision:\n  maximize: result.profit\n  \
                        options:\n    go: {}\n    stop: {scalars: {plan.go: 0}}\n";

    #[test]
    fn a_correlated_input_not_read_is_valued_and_one_joined_to_nothing_is_not() {
        let d = figures(FOUR);
        assert_eq!(d.best, "stop");
        let names: Vec<&str> = d.inputs.iter().map(|v| v.input.as_str()).collect();
        assert_eq!(names, ["plan.demand", "plan.survey", "plan.cost"]);
        let [demand, survey, cost] = [&d.inputs[0], &d.inputs[1], &d.inputs[2]];
        // Knowing demand is knowing all that matters, less the estimate's
        // lean: within three standard errors of the EVPI
        assert!(
            d.evpi - demand.value <= 3.0 * demand.standard_error,
            "{demand:?}"
        );
        assert!(
            survey.value > 0.0 && survey.value < demand.value,
            "{survey:?}"
        );
        assert_eq!(cost.value.to_bits(), 0.0_f64.to_bits());
        assert_eq!(d.not_read, ["plan.rain"]);
        assert_eq!(d.not_checked, ["t.shock"]);
    }

    /// Without the correlation, the survey is read by nothing and joined to
    /// nothing: worth 0 unvalued, as rain is. A correlation joins through a
    /// chain: rain, correlated with the survey, is then valued too.
    #[test]
    fn a_chain_of_correlations_joins_an_input_to_one_the_objective_reads() {
        let alone = figures(&FOUR.replace(
            "  correlations:\n    - variables: [plan.demand, plan.survey]\n      coefficient: \
             0.8\n",
            "",
        ));
        assert_eq!(alone.not_read, ["plan.rain", "plan.survey"]);
        let chain = figures(&FOUR.replace(
            "      coefficient: 0.8\n",
            "      coefficient: 0.8\n    - variables: [plan.rain, plan.survey]\n      \
             coefficient: 0.5\n",
        ));
        assert_eq!(chain.not_read, Vec::<String>::new());
        assert!(
            chain.inputs.iter().any(|v| v.input == "plan.rain"),
            "{chain:?}"
        );
        // Rain correlated with one row of the column, which the profit reads
        let row = figures(&FOUR.replace(
            "      coefficient: 0.8\n",
            "      coefficient: 0.8\n    - variables: [plan.rain, \"t.shock (row 1)\"]\n      \
             coefficient: 0.5\n",
        ));
        assert_eq!(row.not_read, Vec::<String>::new());
        assert_eq!(row.not_checked, ["t.shock"]);
    }

    /// The mortgage or the TFSA: the fund's return is the one uncertain
    /// input, so knowing it is knowing everything. Its value is within three
    /// standard errors of the EVPI, and not above it (an R copy of the model
    /// gave 2,956.31 against 2,957.49, at 10,000 runs).
    #[test]
    fn the_mortgage_s_one_input_is_worth_about_the_evpi() {
        let text = example(
            include_str!("../../../../examples/questions/mortgage_or_tfsa.yaml"),
            "\ndecide:\n  in_tfsa: 1\n  ahead:\n    formula: \"=in_tfsa * after.tfsa_ahead\"\n",
            "decision:\n  maximize: decide.ahead\n  options:\n    tfsa: {}\n    mortgage:\n      \
             scalars: {decide.in_tfsa: 0}\n",
        );
        let d = figures(&text);
        assert_eq!(d.inputs.len(), 1, "{d:?}");
        let value = &d.inputs[0];
        assert_eq!(value.input, "tfsa.yearly_return");
        assert!(
            d.evpi - value.value <= 3.0 * value.standard_error,
            "{value:?} {}",
            d.evpi
        );
        assert!((d.evpi - 2_957.0).abs() < 100.0, "{}", d.evpi);
    }

    /// The job offer, with a gap of 600,000 over the four years: only the
    /// largest exit, 3 draws in 100, pays the options more. The exit takes
    /// four values and is grouped by value, so that state keeps its value,
    /// all of the EVPI; the dilution never changes the choice.
    #[test]
    fn the_job_offer_s_rare_exit_keeps_its_value() {
        let text = example(
            &include_str!("../../../../examples/questions/job_offer.yaml")
                .replace("salary_gap: 25000 ", "salary_gap: 150000"),
            "\ndecide:\n  take: 1\n  ahead:\n    formula: \"=take * result.options_ahead\"\n",
            "decision:\n  maximize: decide.ahead\n  options:\n    startup: {}\n    other: \
             {scalars: {decide.take: 0}}\n",
        );
        let d = figures(&text);
        assert_eq!(d.best, "other");
        let (exit, dilution) = (&d.inputs[0], &d.inputs[1]);
        assert_eq!(exit.input, "company.exit_value");
        assert_eq!((exit.by_value, exit.groups), (true, 4));
        assert_eq!(exit.value.to_bits(), d.evpi.to_bits());
        assert!(d.evpi > 0.0);
        assert_eq!(dilution.input, "company.dilution");
        assert_eq!(dilution.value.to_bits(), 0.0_f64.to_bits());
    }

    /// The food truck: run the season or stay home. Given the demand d, the
    /// season's profit is linear in the days out, whose mean is 110 (130
    /// less the PERT's mean, 20): 52,852.8 d − 53,500, which turns positive
    /// above d = 1.01226. Knowing d first gains the mean of its positive
    /// part, 52,852.8 times the triangle's upper tail, w³ / 0.2025 with
    /// w = 1.15 − 1.01226: 682. Even the best weather, 8 days lost, leaves
    /// the season at −813 at the mean demand, so the weather alone never
    /// changes the choice, and is worth exactly 0.
    #[test]
    fn the_food_truck_s_demand_is_worth_knowing_and_its_weather_not() {
        let d = figures(include_str!(
            "../../../../examples/questions/food_truck_decision.yaml"
        ));
        assert_eq!(d.best, "stay_home");
        let names: Vec<&str> = d.inputs.iter().map(|v| v.input.as_str()).collect();
        assert_eq!(names, ["street.demand", "weather.days_lost"]);
        let (demand, weather) = (&d.inputs[0], &d.inputs[1]);
        assert!(
            (demand.value - 682.0).abs() <= 3.0 * demand.standard_error,
            "{demand:?}"
        );
        assert_eq!(weather.value.to_bits(), 0.0_f64.to_bits());
        // It never changes the choice: worth 0 exactly, not a bound, as the
        // guide's page shows (F-VALUE-OF-INFORMATION-UNSURE-ZERO)
        assert_eq!(weather.under(), None, "{weather:?}");
        assert!(d.evpi > demand.value, "{} {demand:?}", d.evpi);
    }

    /// The option that sets nothing is the simulation's own output, and an
    /// objective that is not an output is calculated for every option, on
    /// the same draws: the same figures either way. A model with no seed
    /// gives each option the draws the simulation made.
    #[test]
    fn every_option_is_on_the_simulations_own_draws() {
        let calculated = STALL.replace(
            "  outputs:\n    - variable: season.profit\n",
            "  outputs:\n    - variable: stall.cost\n",
        );
        assert_eq!(figures(&calculated), figures(STALL));
        let unseeded = figures(&STALL.replace("  seed: 7\n", ""));
        assert_eq!(unseeded.best, "open");
        assert!(close(unseeded.evpi, 1_500.0, 1e-6), "{}", unseeded.evpi);
    }

    #[test]
    fn minimize_takes_the_lowest_mean() {
        let cost = STALL
            .replace("maximize: season.profit", "minimize: season.profit")
            .replace("  seed: 7\n", "  seed: 8\n");
        let d = figures(&cost);
        assert!(d.minimize);
        assert_eq!(d.best, "closed");
        // Closed is lower by 1,500 on average. In a bad summer, half the
        // draws, open is lower by 3,000: knowing first saves 1,500
        assert!(close(d.runner_up.difference, 1_500.0, 1e-6), "{d:?}");
        assert!(close(d.evpi, 1_500.0, 1e-6), "{}", d.evpi);
        assert!(close(d.options[0].best_share, 0.5, 1e-12));
    }

    #[test]
    fn the_decision_is_made_only_when_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stall.yaml");
        std::fs::write(&path, STALL).unwrap();
        let off = simulate_core(&path, SimulateOptions::default()).map(|r| r.decision);
        assert!(matches!(off, Ok(None)), "{off:?}");
        let none = decided(
            &STALL
                .split("decision:")
                .next()
                .unwrap_or_default()
                .replace("5.7.0", "5.6.0"),
        );
        assert!(matches!(none, Ok(None)), "{none:?}");
    }

    #[test]
    fn a_decision_that_cannot_be_made_says_why() {
        let cases = [
            (
                STALL.replace("maximize: season.profit", "maximize: season.margin"),
                "The decision's objective 'season.margin' is not a scalar of the model (ADR-083)",
            ),
            (
                STALL.replace("{stall.open: 0}", "{stall.weather: 0.6}"),
                "Option 'closed' of the decision: 'stall.weather' is uncertain",
            ),
            (
                STALL.replace(
                    "- 2000 * stall.cost\"",
                    "- 2000 * stall.cost + SQRT(stall.open - 0.5) * 0\"",
                ),
                "Option 'closed' of the decision, at draw 1:",
            ),
        ];
        for (text, message) in cases {
            let decided = decided(&text);
            assert!(decided.is_err(), "{decided:?}");
            let err = decided.err().unwrap_or_default();
            assert!(err.contains(message), "{message}\n{err}");
        }
    }
}
