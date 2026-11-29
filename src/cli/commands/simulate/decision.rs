//! A model's decision made on its simulation's draws (ADR-083, decision 3):
//! each option calculated at every draw the simulation made, the same draws
//! for every option, then the best choice and EVPI from those.

use super::iteration::evaluate_iteration;
use crate::core::array_calculator::CalcPlan;
use crate::error::{ForgeError, ForgeResult};
use crate::monte_carlo::decision::{decide, DecisionFigures};
use crate::monte_carlo::SimulationResult;
use crate::types::{Decision, ParsedModel};
use std::collections::HashMap;
use std::rc::Rc;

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
    decide(&objective, decision.minimize, &options).map_err(ForgeError::Validation)
}

#[cfg(test)]
mod tests {
    use crate::cli::{simulate_core, SimulateOptions};
    use crate::monte_carlo::decision::DecisionFigures;

    /// The summer stall of ADR-083: open or closed, the weather decides
    /// (half the draws each, with Latin hypercube sampling), and a common
    /// cost is paid either way
    const STALL: &str = "_forge_version: \"5.7.0\"\nstall:\n  open: 1\n  weather:\n    value: 0.45\n    \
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

    /// The decision a file gives, as `simulate_core` makes it
    fn figures(text: &str) -> DecisionFigures {
        let decided = decided(text);
        assert!(matches!(decided, Ok(Some(_))), "{decided:?}");
        decided.unwrap_or_default().unwrap_or_default()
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
