//! `forge elasticity`: how many percent an output moves for 1% on each input,
//! at the file's values, ranked (ADR-091).

use crate::cli::commands::names::scalar_name;
use crate::cli::commands::results::AuditDep;
use crate::cli::commands::{audit_core, display_number};
use crate::cli::console::outln;
use crate::cli::Console;
use crate::core::ArrayCalculator;
use crate::error::{ForgeError, ForgeResult};
use crate::parser;
use colored::Colorize;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// How far either side of the input the output is calculated: 1%
const STEP: f64 = 0.01;

/// An input and its elasticity
#[derive(Debug, Clone, Serialize)]
pub struct ElasticityRow {
    /// The scalar's full name
    pub input: String,
    /// Its value in the file
    pub value: f64,
    /// `(dY / Y) / (dX / X)`; none when the row says why in `note`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elasticity: Option<f64>,
    /// Why there is no elasticity
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The elasticity of an output to each input it reads
#[derive(Debug, Clone, Serialize)]
pub struct ElasticityResult {
    /// The output's full name
    pub output: String,
    /// The output's value at the file's inputs
    pub output_value: f64,
    /// The inputs with an elasticity, the largest in size first, then those
    /// with none, by name
    pub rows: Vec<ElasticityRow>,
}

/// An input the output reads: its value, and whether it is a date
type Leaves = BTreeMap<String, (f64, bool)>;

/// The scalars typed in (a value, no formula) under `deps`, each once
fn leaves(deps: &[AuditDep], found: &mut Leaves) {
    for dep in deps {
        let scalar = dep.dep_type == "Scalar" || dep.dep_type == "Included scalar";
        if let (true, None, Some(value)) = (scalar, &dep.formula, dep.value) {
            found.insert(dep.name.clone(), (value, dep.date.is_some()));
        }
        leaves(&dep.children, found);
    }
}

/// Whether `value` is 0, as `-0` is
fn is_zero(value: f64) -> bool {
    value.abs().total_cmp(&0.0).is_eq()
}

/// The output with `input` at `value`
fn calculated_at(
    model: &crate::types::ParsedModel,
    (input, value): (&str, f64),
    output: &str,
) -> Result<f64, String> {
    let mut model = model.clone();
    model.set_input(input, value)?;
    ArrayCalculator::new(model)
        .calculate_scalar(output)
        .map_err(|e| e.to_string())
}

/// One input's row: the output at 1% either side of it
fn row(
    model: &crate::types::ParsedModel,
    (output, output_value): (&str, f64),
    (input, (value, date)): (&str, (f64, bool)),
) -> ElasticityRow {
    let line = |elasticity, note: Option<String>| ElasticityRow {
        input: input.to_string(),
        value,
        elasticity,
        note,
    };
    if date {
        return line(None, Some("A date has no elasticity".to_string()));
    }
    if is_zero(value) {
        return line(
            None,
            Some("The input is 0: 1% of 0 is no change, so it has no elasticity".to_string()),
        );
    }
    if is_zero(output_value) {
        return line(
            None,
            Some(
                "The output is 0: a change is no share of it, so it has no elasticity".to_string(),
            ),
        );
    }
    let at = |side: f64| calculated_at(model, (input, value * side), output);
    match (at(1.0 + STEP), at(1.0 - STEP)) {
        (Ok(high), Ok(low)) => line(Some((high - low) / (2.0 * STEP * output_value)), None),
        (Err(e), _) | (_, Err(e)) => line(
            None,
            Some(format!(
                "The output cannot be calculated 1% either side: {e}"
            )),
        ),
    }
}

/// The elasticity of `output` to each input it reads, at the file's values,
/// ranked by size (no printing).
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, `output` is not a scalar,
/// the model has uncertain inputs and `plan` is not set, or the model does not
/// calculate.
pub fn elasticity_core(file: &Path, output: &str, plan: bool) -> ForgeResult<ElasticityResult> {
    let mut model = parser::parse_model(file)?;
    crate::cli::commands::plan::at_plan_or_refused(&mut model, plan, "elasticity")?;
    let output = scalar_name(&model, output, false)?;
    let output_value = ArrayCalculator::new(model.clone()).calculate_scalar(&output)?;

    let mut found = Leaves::new();
    leaves(&audit_core(file, &output, plan)?.dependencies, &mut found);
    let mut rows: Vec<ElasticityRow> = found
        .iter()
        .map(|(name, input)| row(&model, (&output, output_value), (name, *input)))
        .collect();
    // Those with an elasticity first (`None` is the smallest), the largest in
    // size first; the names break ties, so a model prints the same ranking
    rows.sort_by(|a, b| {
        let size = |r: &ElasticityRow| r.elasticity.map_or(-1.0, f64::abs);
        size(b)
            .total_cmp(&size(a))
            .then_with(|| a.input.cmp(&b.input))
    });
    Ok(ElasticityResult {
        output,
        output_value,
        rows,
    })
}

/// Execute the elasticity command: the ranking as a table, or as JSON
///
/// # Errors
///
/// As [`elasticity_core`].
pub fn elasticity(
    c: &mut Console<'_>,
    file: &Path,
    output: &str,
    (format, plan): (&str, bool),
) -> ForgeResult<()> {
    if format == "json" {
        let result = elasticity_core(file, output, plan)?;
        let json = serde_json::to_string_pretty(&crate::core::precision::Rounded(&result))
            .map_err(|e| ForgeError::Validation(e.to_string()))?;
        outln!(c, "{json}");
        return Ok(());
    }
    outln!(c, "{}", "📐 Forge - Elasticity".bold().green());
    outln!(c, "   File: {}", file.display());
    outln!(c);
    crate::cli::commands::plan::print_what_if_plan(c, plan);
    let result = elasticity_core(file, output, plan)?;
    outln!(
        c,
        "   Output: {} = {}",
        result.output.bright_blue(),
        display_number(result.output_value).bold()
    );
    outln!(
        c,
        "   1% more of an input moves the output by this many percent:"
    );
    outln!(c);
    let width = result
        .rows
        .iter()
        .map(|r| r.input.chars().count())
        .max()
        .unwrap_or(0);
    for r in &result.rows {
        let shown = r
            .elasticity
            .map_or_else(|| "none".to_string(), |e| format!("{e:.4}"));
        outln!(
            c,
            "   {:width$}  {:>9}  (input {})",
            r.input.bright_blue(),
            shown.bold(),
            display_number(r.value)
        );
        if let Some(note) = &r.note {
            outln!(c, "   {:width$}  {}", "", note.yellow());
        }
    }
    outln!(c);
    outln!(c, "{}", "✅ Elasticity complete".bold().green());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{elasticity_core, ElasticityResult};
    use crate::cli::forge;
    use std::path::Path;

    /// A model file in a temporary folder
    fn model(text: &str) -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, format!("_forge_version: \"5.4.0\"\n{text}")).unwrap();
        let path = path.to_str().unwrap().to_string();
        (dir, path)
    }

    fn core(path: &str, output: &str) -> ElasticityResult {
        elasticity_core(Path::new(path), output, false).unwrap()
    }

    /// The `(input, elasticity)` of each row
    fn ranking(result: &ElasticityResult) -> Vec<(&str, Option<f64>)> {
        result
            .rows
            .iter()
            .map(|r| (r.input.as_str(), r.elasticity))
            .collect()
    }

    fn assert_close(got: Option<f64>, want: f64, tolerance: f64) {
        let got = got.expect("an elasticity");
        assert!((got - want).abs() < tolerance, "{got} against {want}");
    }

    /// [`LINEAR`] and a zero input the profit reads
    const WITH_ZERO: &str = "a: {value: 0}\nprice: {value: 100}\nvolume: {value: 1000}\nfixed_cost: {value: 50000}\nprofit: {formula: \"=1000 * price + 100 * volume - fixed_cost + a\"}\n";

    const LINEAR: &str = "price: {value: 100}\nvolume: {value: 1000}\nfixed_cost: {value: 50000}\nprofit: {formula: \"=1000 * price + 100 * volume - fixed_cost\"}\n";

    /// R comparison spec `elasticity_rankings` (validation/r/tests/analytics/sensitivity.yaml):
    /// Y = 1000 price + 100 volume - `fixed_cost` at 100, 1000 and 50000 is
    /// 150000; each elasticity is coefficient * value / Y by hand:
    /// 1000 * 100 / 150000 = 0.667, 100 * 1000 / 150000 = 0.667 and
    /// -1 * 50000 / 150000 = -0.333. A tie is ranked by name.
    #[test]
    fn the_linear_spec_gives_its_three_elasticities_ranked() {
        let (_dir, path) = model(LINEAR);
        let result = core(&path, "profit");
        assert_eq!(result.output, "profit");
        assert_close(Some(result.output_value), 150_000.0, 1e-9);
        let names: Vec<&str> = result.rows.iter().map(|r| r.input.as_str()).collect();
        assert_eq!(names, ["price", "volume", "fixed_cost"]);
        let want = [2.0 / 3.0, 2.0 / 3.0, -1.0 / 3.0];
        for (row, want) in result.rows.iter().zip(want) {
            assert_close(row.elasticity, want, 1e-9);
            assert_eq!(row.note, None);
        }
        assert_close(Some(result.rows[2].value), 50_000.0, 1e-9);
    }

    /// R comparison spec `elasticity_unit`: Y = X^1 at 100 has elasticity 1.
    #[test]
    fn the_unit_spec_gives_one() {
        let (_dir, path) = model("x: {value: 100}\ny: {formula: \"=x^1\"}\n");
        let result = core(&path, "y");
        assert_eq!(ranking(&result).len(), 1);
        assert_close(result.rows[0].elasticity, 1.0, 1e-9);
    }

    /// R comparison spec `elasticity_cobb_douglas`: Y = L^0.7 K^0.3 at 100 and
    /// 200. The central difference of 1% is Python's
    /// `(1.01**.7 - .99**.7) / .02` = 0.7000045501726837 and
    /// `(1.01**.3 - .99**.3) / .02` = 0.30000595029722743 (the exact 0.7 and
    /// 0.3 are within the spec's tolerance of 0.01 and ADR-091's 0.00001).
    #[test]
    fn the_cobb_douglas_spec_gives_its_exponents() {
        let (_dir, path) =
            model("labor: {value: 100}\ncapital: {value: 200}\ny: {formula: \"=labor^0.7 * capital^0.3\"}\n");
        let result = core(&path, "y");
        let names: Vec<&str> = result.rows.iter().map(|r| r.input.as_str()).collect();
        assert_eq!(names, ["labor", "capital"]);
        assert_close(result.rows[0].elasticity, 0.700_004_550_172_683_7, 1e-9);
        assert_close(result.rows[1].elasticity, 0.300_005_950_297_227_43, 1e-9);
        assert_close(result.rows[0].elasticity, 0.7, 1e-5);
    }

    /// A negative input and a negative output keep the sign of (dY/Y)/(dX/X):
    /// Y = 3 x at x = -10 is -30, and its elasticity is 1.
    #[test]
    fn a_negative_input_and_output_still_give_the_elasticity() {
        let (_dir, path) = model("x: {value: -10}\ny: {formula: \"=3 * x\"}\n");
        assert_close(core(&path, "y").rows[0].elasticity, 1.0, 1e-9);
    }

    /// An input the output does not read is not listed: `unused` is no input of
    /// `profit`.
    #[test]
    fn an_input_the_output_does_not_read_is_not_listed() {
        let (_dir, path) = model(&format!("unused: {{value: 5}}\n{LINEAR}"));
        let result = core(&path, "profit");
        assert_eq!(result.rows.len(), 3);
        assert!(result.rows.iter().all(|r| r.input != "unused"));
    }

    /// An input at 0 and an output at 0 have no elasticity: the row says so, and
    /// comes after those that have one, by name.
    #[test]
    fn an_input_at_zero_has_no_elasticity_and_is_listed_last() {
        let (_dir, path) = model(
            "a: {value: 0}\nb: {value: 10}\nc: {value: 4}\ny: {formula: \"=a + 2 * b + c\"}\n",
        );
        let result = core(&path, "y");
        let ranked: Vec<(&str, bool)> = result
            .rows
            .iter()
            .map(|r| (r.input.as_str(), r.elasticity.is_some()))
            .collect();
        assert_eq!(ranked, [("b", true), ("c", true), ("a", false)]);
        assert_eq!(
            result.rows[2].note.as_deref(),
            Some("The input is 0: 1% of 0 is no change, so it has no elasticity")
        );
        // Y = 24: b is 2 * 10 / 24, c is 4 / 24
        assert_close(result.rows[0].elasticity, 20.0 / 24.0, 1e-9);
        assert_close(result.rows[1].elasticity, 4.0 / 24.0, 1e-9);
    }

    #[test]
    fn an_output_at_zero_gives_no_elasticity_to_any_input() {
        let (_dir, path) = model("a: {value: 3}\nb: {value: 3}\ny: {formula: \"=a - b\"}\n");
        let result = core(&path, "y");
        assert_eq!(ranking(&result), [("a", None), ("b", None)]);
        for row in &result.rows {
            assert_eq!(
                row.note.as_deref(),
                Some("The output is 0: a change is no share of it, so it has no elasticity")
            );
        }
    }

    /// A date has no elasticity (ADR-060): it is listed, with its note.
    #[test]
    fn a_date_input_is_listed_with_no_elasticity() {
        let (_dir, path) = model("inputs:\n  last_actual: 2026-10-31\nout:\n  next:\n    formula: \"=EOMONTH(inputs.last_actual, 1)\"\n");
        let result = core(&path, "out.next");
        assert_eq!(ranking(&result), [("inputs.last_actual", None)]);
        assert_eq!(
            result.rows[0].note.as_deref(),
            Some("A date has no elasticity")
        );
    }

    /// An output that calculates at the file's values but not 1% on one side
    /// of an input gives that input a note, not a failure: `IF(x > 100, 1 / 0, 5)`
    /// fails above and `IF(x < 100, 1 / 0, 5)` below.
    #[test]
    fn an_output_that_fails_on_one_side_of_an_input_says_so() {
        for (formula, side) in [("x > 100", "above"), ("x < 100", "below")] {
            let (_dir, path) = model(&format!(
                "x: {{value: 100}}\ny: {{formula: \"=IF({formula}, 1 / 0, 5)\"}}\n"
            ));
            let result = core(&path, "y");
            assert_eq!(ranking(&result), [("x", None)], "{side}");
            let note = result.rows[0].note.as_deref().unwrap();
            assert!(
                note.starts_with("The output cannot be calculated 1% either side: "),
                "{side}: {note}"
            );
        }
    }

    /// A name that is not a scalar, a model that does not calculate, and a
    /// model with an uncertain input without `--plan` are refused.
    #[test]
    fn what_cannot_be_ranked_is_refused() {
        let (_dir, path) = model(LINEAR);
        let err = elasticity_core(Path::new(&path), "nope", false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("nope"), "{err}");
        let (_dir2, broken) = model("x: {value: 1}\ny: {formula: \"=1 / (x - 1)\"}\n");
        let err = elasticity_core(Path::new(&broken), "y", false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Division by zero"), "{err}");
        let (_dir3, uncertain) =
            model("u: {formula: \"=MC.Normal(100, 10)\"}\ny: {formula: \"=2 * u\"}\n");
        let err = elasticity_core(Path::new(&uncertain), "y", false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("elasticity"), "{err}");
        assert!(err.contains("--plan"), "{err}");
    }

    /// At plan, an uncertain input is its plan figure, an input like another:
    /// Y = 2 u at u = 100 is 200 and its elasticity 1.
    #[test]
    fn at_plan_an_uncertain_input_is_ranked_at_its_plan_figure() {
        let (_dir, path) =
            model("u: {formula: \"=MC.Normal(100, 10)\"}\ny: {formula: \"=2 * u\"}\n");
        let result = elasticity_core(Path::new(&path), "y", true).unwrap();
        assert_close(Some(result.output_value), 200.0, 1e-9);
        assert_eq!(result.rows.len(), 1);
        assert_close(result.rows[0].elasticity, 1.0, 1e-9);
        let ran = forge(&["elasticity", &path, "--output", "y", "--plan"]);
        assert!(ran.success(), "{}", ran.both());
        let text = ran.printed();
        assert!(text.contains("plan"), "{text}");
    }

    /// An included file's input is ranked under its `@` name: the bagel's
    /// year profit reads `@costs.` inputs.
    #[test]
    fn an_included_files_inputs_are_ranked_too() {
        let result = core("examples/bagel/bagel.yaml", "year.profit");
        assert!(
            result.rows.iter().any(|r| r.input.starts_with("@costs.")),
            "{:?}",
            ranking(&result)
        );
        assert!(result.rows.iter().all(|r| r.elasticity.is_some()));
    }

    #[test]
    fn the_command_prints_the_ranking() {
        let (_dir, path) = model(WITH_ZERO);
        let ran = forge(&["elasticity", &path, "--output-var", "profit"]);
        assert!(ran.success(), "{}", ran.both());
        let text = ran.printed();
        assert!(text.contains("Output: profit = 150,000.00"), "{text}");
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let price = lines
            .iter()
            .position(|l| l.starts_with("price") && l.contains("0.6667"))
            .expect("price line");
        let volume = lines
            .iter()
            .position(|l| l.starts_with("volume") && l.contains("0.6667"))
            .expect("volume line");
        let fixed = lines
            .iter()
            .position(|l| l.starts_with("fixed_cost") && l.contains("-0.3333"))
            .expect("fixed_cost line");
        assert!(price < volume && volume < fixed, "{text}");
        assert!(text.contains("(input 50,000.00)"), "{text}");
        assert!(
            text.contains("none  (input 0.00)") && text.contains("The input is 0"),
            "{text}"
        );
        assert!(text.contains("Elasticity complete"), "{text}");
    }

    #[test]
    fn the_command_prints_json_that_leaves_out_what_is_not_there() {
        let (_dir, path) = model(WITH_ZERO);
        let ran = forge(&[
            "elasticity",
            &path,
            "--output",
            "profit",
            "--format",
            "json",
        ]);
        assert!(ran.success(), "{}", ran.both());
        let json: serde_json::Value = serde_json::from_str(&ran.printed()).unwrap();
        assert_eq!(json["output"], "profit");
        assert_eq!(json["rows"].as_array().unwrap().len(), 4);
        assert_eq!(json["rows"][0]["input"], "price");
        assert!(json["rows"][0].get("note").is_none());
        assert_eq!(json["rows"][3]["input"], "a");
        assert!(json["rows"][3].get("elasticity").is_none());
        assert!(json["rows"][3]["note"].is_string());
    }

    #[test]
    fn a_refused_output_fails_the_command() {
        let (_dir, path) = model(LINEAR);
        for format in ["table", "json"] {
            let ran = forge(&["elasticity", &path, "--output", "nope", "--format", format]);
            assert!(!ran.success(), "{format}");
            assert!(ran.both().contains("nope"), "{}", ran.both());
        }
    }
}
