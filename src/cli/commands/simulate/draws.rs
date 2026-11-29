//! `forge simulate --draws`: a decision's draws in a CSV (ADR-083, decision
//! 6), so its arithmetic can be checked from them, as `validation/r` does.

use crate::error::{ForgeError, ForgeResult};
use crate::monte_carlo::SimulationResult;
use std::fmt::Write;

/// A CSV field, quoted when it holds a comma, a quote or a line break
fn field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// The draws of `result`'s decision, one row per draw: each uncertain input
/// in name order (a row of an uncertain column as the simulation names it),
/// then the objective under each option, in the file's order, headed
/// `objective[option]`. Each number is written in full, so it reads back
/// bit for bit.
///
/// # Errors
///
/// Returns an error if `result` has no decision.
pub(super) fn draws_csv(result: &SimulationResult) -> ForgeResult<String> {
    let decision = result.decision.as_ref().ok_or_else(|| {
        ForgeError::Validation(
            "--draws writes a decision's draws, and this model has no decision: section \
             (format 5.7.0, ADR-083)"
                .to_string(),
        )
    })?;
    let mut inputs: Vec<(&String, &Vec<f64>)> = result.input_samples.iter().collect();
    inputs.sort_by(|a, b| a.0.cmp(b.0));
    let header: Vec<String> = inputs
        .iter()
        .map(|(name, _)| field(name))
        .chain(
            decision
                .options
                .iter()
                .map(|o| field(&format!("{}[{}]", decision.objective, o.name))),
        )
        .collect();
    let mut csv = header.join(",");
    csv.push('\n');
    for n in 0..decision.runs {
        let row: Vec<String> = inputs
            .iter()
            .map(|(_, draws)| draws[n])
            .chain(decision.options.iter().map(|o| o.draws[n]))
            .map(|v| v.to_string())
            .collect();
        let _ = writeln!(csv, "{}", row.join(","));
    }
    Ok(csv)
}

#[cfg(test)]
mod tests {
    use super::super::decision::tests::STALL;
    use super::*;
    use crate::cli::{simulate_core, SimulateOptions};

    #[test]
    fn a_field_is_quoted_only_when_it_must_be() {
        assert_eq!(field("stall.weather"), "stall.weather");
        assert_eq!(field("t.shock (row 2)"), "t.shock (row 2)");
        assert_eq!(field("a,b"), "\"a,b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(field("two\nlines"), "\"two\nlines\"");
        assert_eq!(field("two\rlines"), "\"two\rlines\"");
    }

    fn simulated(text: &str) -> SimulationResult {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model.yaml");
        std::fs::write(&path, text).unwrap();
        let options = SimulateOptions {
            decision: true,
            ..SimulateOptions::default()
        };
        simulate_core(&path, options).unwrap()
    }

    /// The stall of ADR-083, at 100 draws: each draw's row has the inputs,
    /// then open's profit and closed's, which are the profit of the model's
    /// formula at those inputs
    #[test]
    fn each_draw_is_a_row_of_the_inputs_then_each_option() {
        let text = STALL.replace("iterations: 1000", "iterations: 100");
        let result = simulated(&text);
        let csv = draws_csv(&result).unwrap_or_default();
        let mut lines = csv.lines();
        assert_eq!(
            lines.next(),
            Some("stall.cost,stall.weather,season.profit[open],season.profit[closed]")
        );
        let rows: Vec<Vec<f64>> = lines
            .map(|l| {
                l.split(',')
                    .map(|v| v.parse().unwrap_or(f64::NAN))
                    .collect()
            })
            .collect();
        assert_eq!(rows.len(), 100);
        for (n, row) in rows.iter().enumerate() {
            let (cost, weather) = (row[0], row[1]);
            assert_eq!(
                cost.to_bits(),
                result.input_samples["stall.cost"][n].to_bits()
            );
            assert!((weather - 0.3).abs() < 1e-12 || (weather - 0.6).abs() < 1e-12);
            let open = 2_000.0f64.mul_add(-cost, 30_000.0f64.mul_add(weather, -12_000.0));
            assert!((row[2] - open).abs() < 1e-9, "{row:?}");
            assert!(2_000.0f64.mul_add(cost, row[3]).abs() < 1e-9, "{row:?}");
        }
    }

    #[test]
    fn a_model_with_no_decision_has_no_draws_to_write() {
        let text = STALL.split("decision:").next().unwrap_or_default();
        let result = simulated(text);
        assert!(result.decision.is_none());
        let err = draws_csv(&result).map_err(|e| e.to_string());
        assert!(
            matches!(&err, Err(e) if e.contains("no decision: section")),
            "{err:?}"
        );
    }

    /// `forge simulate --draws` writes the CSV and says so, with `-o` beside
    /// it giving the decision in the JSON; a path it cannot write is an error
    #[test]
    fn the_command_writes_the_draws_and_the_decision() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stall.yaml");
        std::fs::write(&path, STALL).unwrap();
        let (json, csv) = (dir.path().join("o.json"), dir.path().join("d.csv"));
        let options = SimulateOptions {
            decision: true,
            ..SimulateOptions::default()
        };
        let files = (Some(json.clone()), Some(csv.clone()));
        let (result, printed) = crate::cli::console::capture(|c| {
            super::super::simulate(c, &path, options, files, false)
        });
        assert!(result.is_ok(), "{result:?}");
        assert!(printed.out.contains("💾 Draws written to"), "{printed:?}");
        let written = std::fs::read_to_string(&csv).unwrap();
        assert_eq!(written.lines().count(), 1001);
        let figures: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        let decision = &figures["monte_carlo_results"]["decision"];
        assert_eq!(decision["best"], "open");
        assert_eq!(decision["goal"], "maximize");
        assert_eq!(decision["evpi"]["value"], 1500.0);
        assert_eq!(decision["inputs"]["values"][0]["input"], "stall.weather");
        assert_eq!(decision["inputs"]["values"][0]["grouped_by"], "value");
        assert_eq!(decision["inputs"]["values"][1]["grouped_by"], "rank");
        assert_eq!(decision["options"][1]["name"], "closed");
        assert!(decision["options"][0].get("draws").is_none());
        let nowhere = (None, Some(dir.path().join("nodir").join("d.csv")));
        let (result, _) = crate::cli::console::capture(|c| {
            super::super::simulate(c, &path, options, nowhere, false)
        });
        assert!(result.is_err());
        // A model with no decision has no draws to write
        std::fs::write(&path, STALL.split("decision:").next().unwrap_or_default()).unwrap();
        let only_draws = (None, Some(csv));
        let (result, _) = crate::cli::console::capture(|c| {
            super::super::simulate(c, &path, options, only_draws, false)
        });
        assert!(
            result.is_err_and(|e| e.to_string().contains("no decision: section")),
            "--draws without a decision"
        );
    }
}
