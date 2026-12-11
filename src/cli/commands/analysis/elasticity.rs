//! `forge elasticity`: how many percent an output moves for 1% on each input,
//! at the file's values, ranked (ADR-091).

use crate::cli::commands::names::scalar_name;
use crate::cli::commands::results::AuditDep;
use crate::cli::commands::{audit_core, display_number};
use crate::cli::console::outln;
use crate::cli::Console;
use crate::core::ArrayCalculator;
use crate::error::ForgeResult;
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

/// The value of the scalar `name` stands for in `model`, an included file's
/// as `@alias.name` too
fn input_at(model: &crate::types::ParsedModel, name: &str) -> Option<u64> {
    crate::cli::commands::names::scalar(model, name)
        .and_then(|scalar| scalar.value)
        .map(f64::to_bits)
}

/// Whether `name` is another name of an input that `kept` already has: a file
/// that two includes reach is one input, and setting it at one sets it at the
/// other (`ParsedModel::set_input`), so both would be listed with the figure
/// of the two together
fn is_copy(
    model: &crate::types::ParsedModel,
    kept: &[(&String, &(f64, bool))],
    name: &str,
) -> bool {
    name.starts_with('@')
        && kept.iter().any(|(other, (value, _))| {
            let mut moved = model.clone();
            moved.set_input(other, value.next_up()).is_ok()
                && input_at(&moved, name) != input_at(model, name)
        })
}

/// One input's row: the output at 1% either side of it
fn row(
    model: &crate::types::ParsedModel,
    (output, output_value, output_is_date): (&str, f64, bool),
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
    if output_is_date {
        return line(
            None,
            Some("The output is a date: a percent of its day number means nothing".to_string()),
        );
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
    // An included file's included file is named by the audit without the
    // chain of aliases (`@rates.x`), which finds another input, or none
    if input_at(model, input).is_some_and(|found| found != value.to_bits()) {
        return line(
            None,
            Some(
                "The name finds another input in the model: the input is in an include inside an include"
                    .to_string(),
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

    // The output was found and calculated, so the audit of it does not fail
    let (dependencies, output_is_date) = audit_core(file, &output, plan)
        .map(|audit| (audit.dependencies, audit.calculated_date.is_some()))
        .unwrap_or_default();
    let mut found = Leaves::new();
    leaves(&dependencies, &mut found);
    let inputs = found.iter().fold(Vec::new(), |mut kept, (name, input)| {
        if !is_copy(&model, &kept, name) {
            kept.push((name, input));
        }
        kept
    });
    let mut rows: Vec<ElasticityRow> = inputs
        .iter()
        .map(|(name, input)| {
            row(
                &model,
                (&output, output_value, output_is_date),
                (name, **input),
            )
        })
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
            .unwrap_or_default();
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
    if result.rows.is_empty() {
        outln!(
            c,
            "   {}",
            "No input to rank: the output is a value itself, or a formula that reads no input"
                .yellow()
        );
    } else {
        outln!(
            c,
            "   1% more of an input moves the output by this many percent:"
        );
    }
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

    /// Blind cases 28 and 29 (an output that is an input, one that reads none)
    /// are questions of the agent's; the answer given is a line that says so,
    /// the exit code 0, and no row.
    #[test]
    fn an_output_that_reads_no_input_says_so() {
        let (_dir, path) = model("a: {value: 3}\ny: {formula: \"=7\"}\n");
        for output in ["y", "a"] {
            let ran = forge(&["elasticity", &path, "--output", output]);
            assert!(ran.success(), "{}", ran.both());
            let text = ran.printed();
            assert!(text.contains("No input to rank"), "{text}");
            assert!(!text.contains("moves the output"), "{text}");
        }
        assert!(core(&path, "y").rows.is_empty());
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

#[cfg(test)]
mod includes_and_dates {
    //! What the review of the change found (ADR-090): a file that two includes
    //! reach, an include inside an include, an output that is a date, and a
    //! file that is not there.

    use super::elasticity_core;
    use crate::cli::forge;
    use std::path::Path;

    /// The files in a temporary folder, and the path of the first
    fn folder(files: &[(&str, &str)]) -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(
                dir.path().join(name),
                format!("_forge_version: \"5.4.0\"\n{text}"),
            )
            .unwrap();
        }
        let first = dir.path().join(files[0].0).to_str().unwrap().to_string();
        (dir, first)
    }

    const SHARED: (&str, &str) = ("shared.yaml", "x: {value: 10}\n");

    /// One file included twice is one input: `y = x + x` at 10 is 20, and
    /// 1% more of it moves y by 1%, listed once under the first alias.
    #[test]
    fn a_file_two_includes_reach_is_one_input() {
        let (_dir, path) = folder(&[
            (
                "main.yaml",
                "_includes:\n  - file: shared.yaml\n    as: a\n  - file: shared.yaml\n    as: b\ny: {formula: \"=@a.x + @b.x\"}\n",
            ),
            SHARED,
        ]);
        let result = elasticity_core(Path::new(&path), "y", false).unwrap();
        let rows: Vec<(&str, f64)> = result
            .rows
            .iter()
            .map(|r| (r.input.as_str(), r.elasticity.unwrap()))
            .collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].0, "@a.x");
        assert!((rows[0].1 - 1.0).abs() < 1e-9, "{rows:?}");
    }

    /// Two files, each included once, are two inputs: `y = x + z` at 10 and 30
    /// is 40, and the elasticities are 10 / 40 and 30 / 40.
    #[test]
    fn two_files_are_two_inputs() {
        let (_dir, path) = folder(&[
            (
                "main.yaml",
                "_includes:\n  - file: shared.yaml\n    as: a\n  - file: third.yaml\n    as: b\ny: {formula: \"=@a.x + @b.z\"}\n",
            ),
            SHARED,
            ("third.yaml", "z: {value: 30}\n"),
        ]);
        let result = elasticity_core(Path::new(&path), "y", false).unwrap();
        let rows: Vec<(&str, f64)> = result
            .rows
            .iter()
            .map(|r| (r.input.as_str(), r.elasticity.unwrap()))
            .collect();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(rows[0].0, "@b.z");
        assert!((rows[0].1 - 0.75).abs() < 1e-9, "{rows:?}");
        assert_eq!(rows[1].0, "@a.x");
        assert!((rows[1].1 - 0.25).abs() < 1e-9, "{rows:?}");
    }

    const NESTED: [(&str, &str); 4] = [
        (
            "main.yaml",
            "_includes:\n  - file: costs.yaml\n    as: costs\ny: {formula: \"=@costs.total\"}\n",
        ),
        (
            "costs.yaml",
            "_includes:\n  - file: rates.yaml\n    as: rates\ntotal: {formula: \"=@rates.x * 2\"}\n",
        ),
        ("rates.yaml", "x: {value: 5}\n"),
        ("other.yaml", "x: {value: 7}\n"),
    ];

    /// An include inside an include is named by the audit as `@rates.x`, which
    /// the main file does not know: the row says it cannot be calculated, and
    /// does not give a figure of nothing.
    #[test]
    fn an_include_inside_an_include_is_not_given_a_figure_it_cannot_calculate() {
        let (_dir, path) = folder(&NESTED);
        let result = elasticity_core(Path::new(&path), "y", false).unwrap();
        assert_eq!(result.rows.len(), 1);
        assert_eq!(result.rows[0].input, "@rates.x");
        assert_eq!(result.rows[0].elasticity, None);
        let note = result.rows[0].note.as_deref().unwrap();
        assert!(
            note.starts_with("The output cannot be calculated 1% either side: "),
            "{note}"
        );
    }

    /// With an include of the main file called `rates` too (x = 7, which `y`
    /// does not read), `@rates.x` finds that one: moving it would give 0.
    #[test]
    fn a_name_that_finds_another_input_is_not_given_that_ones_figure() {
        let mut files = NESTED.to_vec();
        files[0].1 = "_includes:\n  - file: costs.yaml\n    as: costs\n  - file: other.yaml\n    as: rates\ny: {formula: \"=@costs.total\"}\n";
        let (_dir, path) = folder(&files);
        let result = elasticity_core(Path::new(&path), "y", false).unwrap();
        assert_eq!(result.rows.len(), 1);
        assert_eq!(result.rows[0].elasticity, None);
        assert_eq!(
            result.rows[0].note.as_deref(),
            Some("The name finds another input in the model: the input is in an include inside an include")
        );
    }

    /// An output that is a date has no elasticity to any input: a percent of a
    /// day number means nothing (ADR-060).
    #[test]
    fn a_date_output_has_no_elasticity() {
        let (_dir, path) = folder(&[(
            "date.yaml",
            "inputs:\n  start: 2026-01-01\n  n: {value: 12}\nout:\n  end: {formula: \"=EDATE(inputs.start, inputs.n)\"}\n",
        )]);
        let result = elasticity_core(Path::new(&path), "out.end", false).unwrap();
        assert_eq!(result.rows.len(), 2);
        for row in &result.rows {
            assert_eq!(row.elasticity, None, "{}", row.input);
        }
        let n = result.rows.iter().find(|r| r.input == "inputs.n").unwrap();
        assert_eq!(
            n.note.as_deref(),
            Some("The output is a date: a percent of its day number means nothing")
        );
    }

    #[test]
    fn a_file_that_is_not_there_stops_the_command() {
        let ran = forge(&["elasticity", "/nonexistent/m.yaml", "--output", "y"]);
        assert!(!ran.success());
        assert!(ran.both().contains("/nonexistent/m.yaml"), "{}", ran.both());
    }
}

#[cfg(test)]
mod blind_cases {
    //! The blind cases of ADR-090: a fresh Opus agent, given only the roadmap
    //! item, ADR-091's decision and `forge elasticity --help`, and never the
    //! code, wrote each model and its figure, the central difference
    //! `(Y(1.01 x) - Y(0.99 x)) / (0.02 Y)` worked by hand and checked with a
    //! script of its own (`fractions.Fraction` for the rational ones). The
    //! figures are as it wrote them, to 6 significant digits, so each is held
    //! to 5e-6 relative (half a unit of its sixth digit; the agent's own 1e-6
    //! is tighter than the rounding of the figures it wrote: case 5's
    //! 3.33333 is 3.3333333) unless a case says otherwise; a tie lists its
    //! names in order (the agent asked only for a stable order).

    use super::elasticity_core;
    use std::path::Path;

    /// A case: the model, the output, and each input of the ranking in order
    /// with its elasticity (`None` for none), and the relative tolerance.
    struct Case {
        name: &'static str,
        model: &'static str,
        output: &'static str,
        rows: &'static [(&'static str, Option<f64>)],
        tolerance: f64,
    }

    fn case(
        name: &'static str,
        model: &'static str,
        output: &'static str,
        rows: &'static [(&'static str, Option<f64>)],
    ) -> Case {
        Case {
            name,
            model,
            output,
            rows,
            tolerance: 5e-6,
        }
    }

    fn cases() -> Vec<Case> {
        vec![
        // 1. Product of two inputs: Y linear in each, E = price * volume / Y = 1
        case("1 product", "_forge_version: \"5.4.0\"\nprice: {value: 100}\nvolume: {value: 1000}\nrevenue: {formula: \"=price * volume\"}\n", "revenue", &[("price", Some(1.0)), ("volume", Some(1.0))]),
        // 2. One input only: 3 * 5 / 15
        case("2 one input", "_forge_version: \"5.4.0\"\nx: {value: 5}\ny: {formula: \"=3 * x\"}\n", "y", &[("x", Some(1.0))]),
        // 3. A constant in the output: 2 * 5 / 20
        case("3 affine", "_forge_version: \"5.4.0\"\nx: {value: 5}\ny: {formula: \"=2 * x + 10\"}\n", "y", &[("x", Some(0.5))]),
        // 4. A sum: 30 / 100 and 70 / 100
        case("4 sum", "_forge_version: \"5.4.0\"\na: {value: 30}\nb: {value: 70}\ntotal: {formula: \"=a + b\"}\n", "total", &[("b", Some(0.7)), ("a", Some(0.3))]),
        // 5. Profit 3000: 10 * 1000 / 3000, -6 * 1000 / 3000, (10 - 6) * 1000 / 3000, -1000 / 3000, by size
        case("5 profit", "_forge_version: \"5.4.0\"\nprice: {value: 10}\nvolume: {value: 1000}\nunit_cost: {value: 6}\nfixed: {value: 1000}\nprofit: {formula: \"=price * volume - unit_cost * volume - fixed\"}\n", "profit", &[("price", Some(3.33333)), ("unit_cost", Some(-2.0)), ("volume", Some(1.33333)), ("fixed", Some(-0.333_333))]),
        // 6. A square: (9.1809 - 8.8209) / 0.18 = 2
        case("6 square", "_forge_version: \"5.4.0\"\nx: {value: 3}\ny: {formula: \"=x ^ 2\"}\n", "y", &[("x", Some(2.0))]),
        // 7. A cube: (8.242408 - 7.762392) / 0.16 = 3.0001, the derivative's 3 is 1e-4 off
        case("7 cube", "_forge_version: \"5.4.0\"\nx: {value: 2}\ny: {formula: \"=x ^ 3\"}\n", "y", &[("x", Some(3.0001))]),
        // 8. A square root: Python's (sqrt(16.16) - sqrt(15.84)) / 0.08
        case("8 square root", "_forge_version: \"5.4.0\"\nx: {value: 16}\ny: {formula: \"=SQRT(x)\"}\n", "y", &[("x", Some(0.500_006))]),
        // 9. Cobb-Douglas: the ADR's 0.700005, and Python's 0.300006
        case("9 cobb-douglas", "_forge_version: \"5.4.0\"\nL: {value: 100}\nK: {value: 50}\nQ: {formula: \"=L ^ 0.7 * K ^ 0.3\"}\n", "Q", &[("L", Some(0.700_005)), ("K", Some(0.300_006))]),
        // 10. A ratio: a is linear; (1/1.01 - 1/0.99) / 0.02 = -1.0001 for b
        case("10 ratio", "_forge_version: \"5.4.0\"\na: {value: 10}\nb: {value: 4}\nr: {formula: \"=a / b\"}\n", "r", &[("b", Some(-1.0001)), ("a", Some(1.0))]),
        // 11. An inverse square: -0.04 / (0.99980001 * 0.02)
        case("11 inverse square", "_forge_version: \"5.4.0\"\nx: {value: 2}\ny: {formula: \"=1 / x ^ 2\"}\n", "y", &[("x", Some(-2.0004))]),
        // 12. A negative input: ((-5.05 * 4) - (-4.95 * 4)) / (0.02 * -20) = 1
        case("12 negative input", "_forge_version: \"5.4.0\"\na: {value: -5}\nb: {value: 4}\ny: {formula: \"=a * b\"}\n", "y", &[("a", Some(1.0)), ("b", Some(1.0))]),
        // 13. A negative input under an even power: 0.36 / 0.18
        case("13 negative square", "_forge_version: \"5.4.0\"\nx: {value: -3}\ny: {formula: \"=x ^ 2\"}\n", "y", &[("x", Some(2.0))]),
        // 14. A negative output: 40 / -60 and -100 / -60
        case("14 negative output", "_forge_version: \"5.4.0\"\na: {value: 40}\nb: {value: 100}\ny: {formula: \"=a - b\"}\n", "y", &[("b", Some(1.66667)), ("a", Some(-0.666_667))]),
        // 15. An input the output does not read is not listed
        case("15 unread input", "_forge_version: \"5.4.0\"\nprice: {value: 100}\nvolume: {value: 1000}\nheadcount: {value: 12}\nrevenue: {formula: \"=price * volume\"}\nstaff_cost: {formula: \"=headcount * 50000\"}\n", "revenue", &[("price", Some(1.0)), ("volume", Some(1.0))]),
        // 16. A chain of formulas, no formula an input: Y = 1000 (1 - t), -1000 * 0.25 / 750
        case("16 chain", "_forge_version: \"5.4.0\"\np: {value: 20}\nq: {value: 50}\nt: {value: 0.25}\nrate_fixed: {formula: \"=0.1\"}\ngross: {formula: \"=p * q\"}\nnet: {formula: \"=gross * (1 - t)\"}\nafter_fee: {formula: \"=net * (1 - rate_fixed) / 0.9\"}\n", "after_fee", &[("p", Some(1.0)), ("q", Some(1.0)), ("t", Some(-0.333_333))]),
        // 17. An input at 0 has none and is last; Y does not move with b while a is 0
        case("17 input at zero", "_forge_version: \"5.4.0\"\na: {value: 0}\nb: {value: 5}\nc: {value: 10}\ny: {formula: \"=a * b + c\"}\n", "y", &[("c", Some(1.0)), ("b", Some(0.0)), ("a", None)]),
        // 18. An output at 0: none for each input
        case("18 output at zero", "_forge_version: \"5.4.0\"\na: {value: 5}\nb: {value: 5}\ny: {formula: \"=a - b\"}\n", "y", &[("a", None), ("b", None)]),
        // 19. An output that does not move: (7 - 7) / 0.14
        case("19 constant output", "_forge_version: \"5.4.0\"\na: {value: 3}\ny: {formula: \"=a * 0 + 7\"}\n", "y", &[("a", Some(0.0))]),
        // 20. A tie
        case("20 tie", "_forge_version: \"5.4.0\"\nb: {value: 3}\na: {value: 2}\ny: {formula: \"=a * b\"}\n", "y", &[("a", Some(1.0)), ("b", Some(1.0))]),
        // 21. A kink: MAX(10.1, 10) - MAX(9.9, 10) = 0.1, over 0.2
        case("21 kink", "_forge_version: \"5.4.0\"\na: {value: 10}\nb: {value: 10}\ny: {formula: \"=MAX(a, b)\"}\n", "y", &[("a", Some(0.5)), ("b", Some(0.5))]),
        // 22. A very small input is not an input at 0: 1e-9 / 1.000000001
        case("22 very small input", "_forge_version: \"5.4.0\"\na: {value: 0.000000001}\nb: {value: 1}\ny: {formula: \"=a + b\"}\n", "y", &[("b", Some(1.0)), ("a", Some(1e-9))]),
        // 24. A single very large input: 2 * 1.01e300 is finite
        case("24 very large input", "_forge_version: \"5.4.0\"\nx: {value: 1e300}\ny: {formula: \"=2 * x\"}\n", "y", &[("x", Some(1.0))]),
        // 25. Compound growth: p linear, Python's central differences for n and g
        case("25 compound growth", "_forge_version: \"5.4.0\"\np: {value: 1000}\ng: {value: 0.05}\nn: {value: 10}\nfv: {formula: \"=p * (1 + g) ^ n\"}\n", "fv", &[("p", Some(1.0)), ("n", Some(0.487_904)), ("g", Some(0.476_192))]),
        // 23, a very large input and one far smaller: the difference of two numbers
        // near 1e9 loses about 7 digits in a double, so the agent held it to 1e-4
        Case {
            name: "23 large and small",
            model: "_forge_version: \"5.4.0\"\na: {value: 1000000000}\nb: {value: 1}\ny: {formula: \"=a + b\"}\n",
            output: "y",
            rows: &[("a", Some(1.0)), ("b", Some(1e-9))],
            tolerance: 1e-4,
        },
        // 26, the first R spec's shape: a 0.666672, c 0.666672 and b -0.333351
        // (the derivative's -1/3 is 1.7e-5 off)
        case(
            "26 first R spec",
            "_forge_version: \"5.4.0\"\na: {value: 8}\nb: {value: 27}\nc: {value: 8}\ny: {formula: \"=a ^ (2/3) * c ^ (2/3) / b ^ (1/3)\"}\n",
            "y",
            &[("a", Some(0.666_672)), ("c", Some(0.666_672)), ("b", Some(-0.333_351))],
        ),
    ]
    }

    fn run(case: &Case) -> Vec<(String, Option<f64>)> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, case.model).unwrap();
        let result = elasticity_core(Path::new(&path), case.output, false).expect(case.name);
        result
            .rows
            .into_iter()
            .map(|r| (r.input, r.elasticity))
            .collect()
    }

    fn assert_case(case: &Case) {
        let got = run(case);
        let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
        let want_names: Vec<&str> = case.rows.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, want_names, "{}: {got:?}", case.name);
        for ((name, got), (_, want)) in got.iter().zip(case.rows) {
            assert_eq!(
                got.is_some(),
                want.is_some(),
                "{} {name}: {got:?}",
                case.name
            );
            let close = got
                .zip(*want)
                .is_none_or(|(got, want)| (got - want).abs() <= case.tolerance * want.abs());
            assert!(close, "{} {name}: {got:?} against {want:?}", case.name);
        }
    }

    #[test]
    fn the_agents_cases_give_its_figures_in_its_order() {
        let cases = cases();
        assert_eq!(cases.len(), 26);
        for case in &cases {
            assert_case(case);
        }
    }

    fn refused(model: &str, output: &str, plan: bool) -> String {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, model).unwrap();
        elasticity_core(Path::new(&path), output, plan)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    }

    /// 27: an unknown output is refused, naming it
    #[test]
    fn an_unknown_output_is_refused_by_name() {
        let message = refused(cases()[0].model, "revnue", false);
        assert!(message.contains("revnue"), "{message}");
    }

    /// 30: an `MC.*` input is refused without `--plan`, and at plan is its
    /// plan figure, the Triangular's mode 100: revenue 100000, each input 1
    #[test]
    fn an_uncertain_input_needs_the_plan_and_then_is_ranked() {
        let model = "_forge_version: \"5.4.0\"\nprice: {formula: \"=MC.Triangular(80, 100, 130)\"}\nvolume: {value: 1000}\nrevenue: {formula: \"=price * volume\"}\n";
        let message = refused(model, "revenue", false);
        assert!(message.contains("--plan"), "{message}");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, model).unwrap();
        let result = elasticity_core(Path::new(&path), "revenue", true).unwrap();
        assert!((result.output_value - 100_000.0).abs() < 1e-6);
        let rows: Vec<(&str, f64)> = result
            .rows
            .iter()
            .map(|r| (r.input.as_str(), r.elasticity.unwrap()))
            .collect();
        assert_eq!(rows.len(), 2, "{rows:?}");
        for (name, got) in rows {
            assert!((got - 1.0).abs() < 1e-6, "{name}: {got}");
        }
    }
}
