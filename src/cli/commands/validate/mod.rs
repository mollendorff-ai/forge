//! `forge validate`: whether the stored values still follow their formulas,
//! and whether the model still gives what its `expect:` says, in the file as
//! written and in each scenario that has one (ADR-074). One function,
//! [`validate_core`], does the checking for the command line, the MCP
//! server, the REST API and Forge Studio; the command prints what it returns.

use super::names::{expected_name, scalar};
use super::results::{ExpectationCheck, ValidationMismatch, ValidationResult};
use super::{apply_scenario, plan};
use crate::cli::console::outln;
use crate::cli::Console;
use crate::core::precision::to_15_digits;
use crate::core::ArrayCalculator;
use crate::error::{ForgeError, ForgeResult};
use crate::parser;
use crate::types::{Expected, ParsedModel};
use colored::Colorize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod report;
use report::report_validation;

/// How far a stored `value:` may be from its formula's result
const STORED_TOLERANCE: f64 = 0.0001;

/// Whether `got` is what an expectation says, within 10⁻⁶ × max(1, |expected|):
/// absolute below 1, relative above it (ADR-074, question 3).
#[must_use]
pub fn meets(expected: f64, got: f64) -> bool {
    (got - expected).abs() <= 1e-6 * expected.abs().max(1.0)
}

/// Validate a file and return structured results (no printing): its stored
/// values, and its expectations in the file as written and in each scenario.
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, a table's columns differ
/// in length, the model, or a scenario with an `expect:`, does not
/// calculate, or a model of only a decision tree has a broken tree.
pub fn validate_core(file: &Path) -> ForgeResult<ValidationResult> {
    validate_core_with(file, true)
}

/// As [`validate_core`], with the expectations checked or not.
///
/// Forge Studio checks an edit without them: an edit that moves a figure
/// away from its expectation is how a model is explored (ADR-074, question 6).
///
/// # Errors
///
/// As [`validate_core`].
pub fn validate_core_with(file: &Path, expectations: bool) -> ForgeResult<ValidationResult> {
    let model = ModelToValidate::read(file)?;
    // A tree is checked whatever else the file holds (games, a network)
    if has_decision_tree(file) {
        super::decision_tree_core(file)?;
    }
    model.check_lengths().map_err(ForgeError::Validation)?;
    model.check(expectations)
}

/// A model file read for validation: the steps of [`validate_core`], one by
/// one, so that `forge validate` can say what it found before a step fails.
pub struct ModelToValidate {
    model: ParsedModel,
    at_plan: BTreeMap<String, f64>,
}

impl ModelToValidate {
    /// The model in `file`. Each `MC.*` input is at its plan figure, as
    /// `forge calculate --plan` sets it (ADR-076): the model is validated at
    /// plan, and says so.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be parsed or a distribution does
    /// not parse.
    pub fn read(file: &Path) -> ForgeResult<Self> {
        let mut model = parser::parse_model(file)?;
        let at_plan = plan::set_at_plan(&mut model)?;
        Ok(Self { model, at_plan })
    }

    /// The plan figure of each uncertain input, by name; empty when the
    /// model has none.
    #[must_use]
    pub const fn at_plan(&self) -> &BTreeMap<String, f64> {
        &self.at_plan
    }

    /// What the file holds, as `forge validate` says it: its tables and
    /// scalars, then its games and its Bayesian network when it has them
    #[must_use]
    pub fn found(&self) -> String {
        let model = &self.model;
        let mut found = format!(
            "{} tables, {} scalars",
            model.tables.len(),
            model.scalars.len()
        );
        if !model.games.is_empty() {
            found.push_str(", ");
            found.push_str(&games(model.games.len()));
        }
        if model.network.is_some() {
            found.push_str(", a Bayesian network");
        }
        found
    }

    /// How many games it has
    #[must_use]
    pub fn game_count(&self) -> usize {
        self.model.games.len()
    }

    /// Whether there is nothing to check: no table, no scalar, no game, no
    /// Bayesian network and no `expect:`, in the file or in a scenario
    /// (roadmap F-VALIDATE-GAMES-ONLY: games alone are a model).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        let model = &self.model;
        model.tables.is_empty()
            && model.scalars.is_empty()
            && model.games.is_empty()
            && model.network.is_none()
            && model.expect.is_empty()
            && model.scenarios.values().all(|s| s.expect.is_empty())
    }

    /// Every table's columns are of one length. A table nothing reads would
    /// otherwise pass with columns of different lengths; a formula that reads
    /// one finds out when it runs.
    ///
    /// # Errors
    ///
    /// Names the table and the lengths when they differ.
    pub fn check_lengths(&self) -> Result<(), String> {
        self.model.check_table_lengths()
    }

    /// The formulas with no stored result. An uncertain model stores none
    /// (`forge calculate` refuses it, and `--plan` never writes), so at plan
    /// there is nothing to be missing.
    fn uncalculated(&self) -> Vec<String> {
        if !self.at_plan.is_empty() {
            return Vec::new();
        }
        self.model
            .scalars
            .iter()
            .filter(|(_, v)| v.formula.is_some() && v.value.is_none())
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// The model calculated, its stored values compared with what their
    /// formulas give and, with `expectations`, what its `expect:` says
    /// checked.
    ///
    /// # Errors
    ///
    /// Returns an error if the model, or a scenario with an `expect:`, does
    /// not calculate.
    pub fn check(&self, expectations: bool) -> ForgeResult<ValidationResult> {
        let model = &self.model;
        let calculated = ArrayCalculator::new(model.clone()).calculate_all()?;
        let mismatches = stale_values(model, &calculated);
        let mut result = ValidationResult {
            passed: false,
            scalars_valid: mismatches.is_empty(),
            table_count: model.tables.len(),
            scalar_count: model.scalars.len(),
            mismatches,
            uncalculated: self.uncalculated(),
            expectations_checked: 0,
            base_checked: 0,
            scenarios_checked: 0,
            expectations_met: true,
            expectation_differences: Vec::new(),
            at_plan: self.at_plan.clone(),
        };
        if expectations {
            check_expectations(model, &calculated, &mut result)?;
        }
        result.passed =
            result.scalars_valid && result.uncalculated.is_empty() && result.expectations_met;
        Ok(result)
    }
}

/// Each stored value that is not what its formula gives. A formula with no
/// stored value has nothing to compare; it is in `uncalculated`.
fn stale_values(model: &ParsedModel, calculated: &ParsedModel) -> Vec<ValidationMismatch> {
    model
        .scalars
        .iter()
        .filter_map(|(name, original)| {
            let expected = calculated.scalars.get(name).and_then(|v| v.value);
            let (current_value, expected_value) = original.value.zip(expected)?;
            let diff = (current_value - expected_value).abs();
            (diff > STORED_TOLERANCE).then(|| ValidationMismatch {
                name: name.clone(),
                current_value,
                expected_value,
                diff,
            })
        })
        .collect()
}

/// The expectations of the file as written, against `base` (the model as
/// calculated), then of each scenario that has some, calculated under it, in
/// the order of their names.
fn check_expectations(
    model: &ParsedModel,
    base: &ParsedModel,
    result: &mut ValidationResult,
) -> ForgeResult<()> {
    let mut differences = unmet(checks(None, &model.expect, base));
    let mut checked = model.expect.len();
    let mut names: Vec<&String> = model
        .scenarios
        .iter()
        .filter(|(_, s)| !s.expect.is_empty())
        .map(|(name, _)| name)
        .collect();
    names.sort_unstable();
    for name in &names {
        let mut under = model.clone();
        apply_scenario(&mut under, name)?;
        let calculated = ArrayCalculator::new(under).calculate_all().map_err(|e| {
            ForgeError::Validation(format!("Scenario '{name}' does not calculate: {e}"))
        })?;
        let expect = &model.scenarios[*name].expect;
        differences.extend(unmet(checks(Some(name), expect, &calculated)));
        checked += expect.len();
    }
    result.expectations_checked = checked;
    result.base_checked = model.expect.len();
    result.scenarios_checked = names.len();
    result.expectations_met = differences.is_empty();
    result.expectation_differences = differences;
    Ok(())
}

fn unmet(checks: Vec<ExpectationCheck>) -> Vec<ExpectationCheck> {
    checks.into_iter().filter(|c| !c.met).collect()
}

/// Each expectation of `expect` against `calculated`, the model calculated
/// as the file is written or under `scenario`.
pub(super) fn checks(
    scenario: Option<&str>,
    expect: &[Expected],
    calculated: &ParsedModel,
) -> Vec<ExpectationCheck> {
    expect
        .iter()
        .map(|e| {
            let found = expected_name(calculated, &e.name).and_then(|full| {
                let value = scalar(calculated, &full).and_then(|v| v.value);
                value
                    .map(|got| (full, got))
                    .ok_or_else(|| "the model gives no number by this name".to_string())
            });
            let (path, got, reason) = match found {
                Ok((full, got)) => (Some(full), Some(got), None),
                Err(why) => (None, None, Some(why)),
            };
            // Compared in full, reported to 15 digits as every result is
            ExpectationCheck {
                scenario: scenario.map(str::to_string),
                name: e.name.clone(),
                path,
                met: got.is_some_and(|g| meets(e.value, g)),
                expected: to_15_digits(e.value),
                formula: e.formula.clone(),
                got: got.map(to_15_digits),
                diff: got.map(|g| to_15_digits((g - e.value).abs())),
                reason,
            }
        })
        .collect()
}

/// Whether `file` is a write-up (`.md`, ADR-085) rather than a model; a
/// write-up's receipts need the `cli` feature.
pub(super) fn is_write_up(file: &Path) -> bool {
    cfg!(feature = "cli")
        && file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

/// Execute the validate command for one or more files
///
/// # Errors
///
/// Returns an error if any file fails validation or cannot be parsed.
pub fn validate(c: &mut Console<'_>, files: &[PathBuf]) -> ForgeResult<()> {
    let file_count = files.len();
    let is_batch = file_count > 1;

    if is_batch {
        outln!(
            c,
            "{}",
            format!("✅ Validating {file_count} files").bold().green()
        );
        outln!(c);
    }

    let mut failed_files: Vec<String> = Vec::new();

    for file in files {
        if is_batch {
            outln!(c, "{}", format!("─── {} ───", file.display()).cyan());
        } else {
            let what = if is_write_up(file) {
                "write-up"
            } else {
                "model"
            };
            outln!(c, "{}", format!("✅ Validating {what}").bold().green());
            outln!(c, "   File: {}\n", file.display());
        }

        match validate_single_file(c, file) {
            Ok(()) => {
                if is_batch {
                    outln!(c, "{}", format!("   ✅ {} - OK", file.display()).green());
                    outln!(c);
                }
            },
            Err(e) => {
                if !is_batch {
                    // Single file mode - propagate original error directly
                    return Err(e);
                }
                failed_files.push(format!("{}: {}", file.display(), e));
                outln!(c, "{}", format!("   ❌ {} - FAILED", file.display()).red());
                outln!(c, "      {}", e.to_string().red());
                outln!(c);
            },
        }
    }

    // Summary for batch validation
    if is_batch {
        outln!(c, "{}", "─".repeat(50));
        let passed = file_count - failed_files.len();
        outln!(
            c,
            "   {} passed, {} failed out of {} files",
            passed.to_string().green(),
            failed_files.len().to_string().red(),
            file_count
        );
    }

    if failed_files.is_empty() {
        Ok(())
    } else {
        Err(ForgeError::Validation(format!(
            "{} file(s) failed validation",
            failed_files.len()
        )))
    }
}

/// Validate a single file, printing what each step of [`validate_core`]
/// finds.
fn validate_single_file(c: &mut Console<'_>, file: &Path) -> ForgeResult<()> {
    #[cfg(feature = "cli")]
    if is_write_up(file) {
        return super::write_up::validate(c, file);
    }
    let model = ModelToValidate::read(file)?;
    let tree = has_decision_tree(file);
    if model.is_empty() && tree {
        return validate_tree(c, file);
    }
    if tree {
        super::decision_tree_core(file)?;
    }
    if model.is_empty() {
        outln!(
            c,
            "{}",
            "⚠️  No tables or scalars found in YAML file".yellow()
        );
        return Ok(());
    }

    outln!(c, "   Found {}", model.found());
    if !model.at_plan().is_empty() {
        outln!(
            c,
            "{}",
            "📋 VALIDATED AT PLAN - each uncertain input at its plan figure; stored results are not required, since calculate cannot store them\n".yellow()
        );
        plan::print_at_plan(c, model.at_plan());
    }

    if let Err(why) = model.check_lengths() {
        outln!(c, "\n{}", format!("❌ {why}").bold().red());
        return Err(ForgeError::Validation(why));
    }

    let result = model.check(true).inspect_err(|e| {
        outln!(
            c,
            "\n{}",
            format!("❌ Formula validation failed: {e}").bold().red()
        );
    })?;
    if model.game_count() > 0 {
        outln!(
            c,
            "   Solved {}: forge game {} shows each",
            games(model.game_count()),
            file.display()
        );
    }
    report_validation(c, &result)
}

/// `1 game`, `2 games`
fn games(count: usize) -> String {
    if count == 1 {
        "1 game".to_string()
    } else {
        format!("{count} games")
    }
}

/// Whether `file` has a `decision_tree:` section.
fn has_decision_tree(file: &Path) -> bool {
    parser::read_model_text(file)
        .ok()
        .and_then(|text| parser::read_sections(&text).ok())
        .is_some_and(|value| value.get("decision_tree").is_some())
}

/// A model of only a decision tree: the tree read as `forge decision-tree`
/// reads it, and what that checked said (roadmap E-VALIDATE-TREE-ONLY).
fn validate_tree(c: &mut Console<'_>, file: &Path) -> ForgeResult<()> {
    let tree = super::decision_tree_core(file).inspect_err(|e| {
        outln!(c, "\n{}", format!("❌ The decision tree: {e}").bold().red());
    })?;
    outln!(
        c,
        "   Found the decision tree \"{}\": its root and {} more nodes",
        tree.name,
        tree.node_count
    );
    outln!(
        c,
        "\n{}",
        "✅ The tree is well formed: every node has branches, each chance node's \
         probabilities add up to 1, every next: names a node, and no path loops"
            .bold()
            .green()
    );
    outln!(
        c,
        "   Its best choice and expected value: forge decision-tree {}",
        file.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::calculate_core;
    use super::*;
    use crate::cli::console::capture;
    use std::fs;

    const GOOD: &str = "_forge_version: \"5.0.0\"\ninputs:\n  a:\n    value: 2\n    formula: null\noutputs:\n  b:\n    value: 4\n    formula: \"=a * 2\"\n";

    fn model(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn good_file(dir: &Path) -> PathBuf {
        model(dir, "good.yaml", GOOD)
    }

    /// The models in `dir` and below it, in order of their paths.
    fn yaml_files(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.extend(yaml_files(&path));
            } else if path.extension().is_some_and(|e| e == "yaml") {
                out.push(path);
            }
        }
        out.sort();
        out
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy_tree(&path, &target);
            } else {
                fs::copy(&path, &target).unwrap();
            }
        }
    }

    /// Lesson 2's files are as the lesson has the reader type them, before
    /// anything is calculated; lesson 3 calculates them.
    const WRITTEN_BY_HAND: [&str; 2] =
        ["examples/guide/02-bagel.yaml", "examples/guide/costs.yaml"];

    /// Every example passes `forge validate` as it is committed, and
    /// `forge calculate` makes every one pass: no formula is left without a
    /// result it can store, so the gate can always be met. An uncertain model
    /// is validated at plan, and `forge calculate` refuses it.
    #[test]
    fn every_example_passes_and_calculate_makes_any_model_pass() {
        let copy = tempfile::tempdir().unwrap();
        copy_tree(Path::new("examples"), &copy.path().join("examples"));
        // Each model: its name, whether it passes as committed (or is
        // written by hand), and what validate says once it is calculated
        let mut found = Vec::new();
        let mut uncertain = 0;
        for file in yaml_files(Path::new("examples")) {
            let name = file.to_string_lossy().to_string();
            let committed = validate_core(&file).unwrap();
            if !committed.at_plan.is_empty() {
                assert!(committed.passed, "{name}: {committed:?}");
                assert!(calculate_core(&copy.path().join(&file), false, None)
                    .unwrap_err()
                    .to_string()
                    .contains("forge simulate"));
                uncertain += 1;
                continue;
            }
            let copied = copy.path().join(&file);
            calculate_core(&copied, false, None).unwrap();
            let calculated = validate_core(&copied).unwrap();
            let passes = committed.passed || WRITTEN_BY_HAND.contains(&name.as_str());
            found.push((name, passes, calculated));
        }
        let failing: Vec<&str> = found
            .iter()
            .filter_map(|(name, passes, _)| (!passes).then_some(name.as_str()))
            .collect();
        assert_eq!(failing, Vec::<&str>::new(), "run forge calculate on each");
        let still_failing: Vec<(&str, &[String])> = found
            .iter()
            .filter_map(|(name, _, after)| {
                (!after.passed).then_some((name.as_str(), after.uncalculated.as_slice()))
            })
            .collect();
        assert_eq!(still_failing, Vec::<(&str, &[String])>::new());
        let checked = found.len();
        assert!(
            checked >= 50 && uncertain >= 10,
            "{checked} checked, {uncertain} uncertain"
        );
    }

    #[test]
    fn a_stale_result_and_a_missing_one_are_both_named() {
        let dir = tempfile::tempdir().unwrap();
        let text =
            "_forge_version: \"5.1.0\"\na: 2\nout:\n  b: {formula: \"=a * 2\", value: 5}\n  \
                    c: {formula: \"=a * 3\"}\n  d: {formula: \"=a * 4\"}\n";
        let file = model(dir.path(), "m.yaml", text);
        let found = validate_core(&file).unwrap();
        assert_eq!(found.uncalculated, ["out.c", "out.d"]);
        assert_eq!(found.mismatches.len(), 1);
        assert!(!found.passed);
        let (result, captured) = capture(|c| validate(c, &[file]));
        assert_eq!(
            result.unwrap_err().to_string(),
            "Validation error: Stored values are out of date (the formulas are valid), and 2 \
             formula(s) have no stored result (out.c, out.d): run forge calculate"
        );
        let out = &captured.out;
        let stale_first =
            out.find("value mismatches").unwrap() < out.find("no stored result").unwrap();
        assert!(stale_first, "{out}");
        assert_eq!(out.matches("💡 Run 'forge calculate'").count(), 1, "{out}");
    }

    #[test]
    fn an_uncertain_model_is_validated_at_plan_and_says_so() {
        let file = Path::new("examples/questions/mortgage_or_tfsa.yaml");
        let result = validate_core(file).unwrap();
        assert!(result.passed, "{result:?}");
        assert_eq!(result.uncalculated, Vec::<String>::new());
        assert_eq!(
            result.at_plan.keys().collect::<Vec<_>>(),
            ["tfsa.yearly_return"]
        );
        let (ran, out) = capture(|c| validate(c, &[file.to_path_buf()]));
        let out = out.both();
        assert!(ran.is_ok());
        assert!(out.contains("VALIDATED AT PLAN"), "{out}");
        assert!(out.contains("tfsa.yearly_return = 0.06"), "{out}");
        let certain = validate_core(Path::new("examples/quota_forecast.yaml")).unwrap();
        assert!(certain.at_plan.is_empty());
    }

    #[test]
    fn a_distribution_that_does_not_parse_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = model(
            dir.path(),
            "m.yaml",
            "_forge_version: \"5.0.0\"\nassumptions:\n  growth:\n    value: null\n    formula: \"=MC.Normal(0.15)\"\n",
        );
        let err = validate_core(&file).unwrap_err().to_string();
        assert!(err.contains("assumptions.growth"), "{err}");
    }

    #[test]
    fn an_uncertain_model_with_a_formula_that_fails_does_not_pass() {
        let dir = tempfile::tempdir().unwrap();
        let file = model(
            dir.path(),
            "m.yaml",
            "_forge_version: \"5.0.0\"\nassumptions:\n  growth:\n    value: 0.1\n    formula: \"=MC.Normal(0.15, 0.05)\"\n  total:\n    value: null\n    formula: \"=growth * missing\"\n",
        );
        let err = validate_core(&file).unwrap_err().to_string();
        assert!(err.contains("missing"), "{err}");
        let (ran, out) = capture(|c| validate(c, &[file]));
        let out = out.both();
        assert!(ran.is_err());
        assert!(out.contains("VALIDATED AT PLAN"), "{out}");
    }

    #[test]
    fn an_uncertain_model_is_checked_for_stale_results_and_expectations_at_plan() {
        let dir = tempfile::tempdir().unwrap();
        let text = |stored: &str, expected: &str| {
            format!(
                "_forge_version: \"5.6.0\"\nassumptions:\n  growth:\n    value: 0.1\n    formula: \"=MC.Normal(0.15, 0.05)\"\n  base:\n    value: 100\noutputs:\n  total:\n    value: {stored}\n    formula: \"=base * (1 + growth)\"\nexpect:\n  outputs.total: {expected}\n"
            )
        };
        let good = model(dir.path(), "good.yaml", &text("110", "110"));
        let result = validate_core(&good).unwrap();
        assert!(result.passed, "{result:?}");
        assert_eq!(result.expectations_checked, 1);
        let stale = model(dir.path(), "stale.yaml", &text("999", "110"));
        let result = validate_core(&stale).unwrap();
        assert!(!result.passed && result.mismatches.len() == 1, "{result:?}");
        let off = model(dir.path(), "off.yaml", &text("110", "500"));
        let result = validate_core(&off).unwrap();
        assert!(!result.passed && !result.expectations_met, "{result:?}");
    }

    #[test]
    fn quota_forecast_example_validates() {
        validate_core(Path::new("examples/quota_forecast.yaml"))
            .unwrap()
            .scalars_valid
            .then_some(())
            .expect("stored values match the formulas");
    }

    #[test]
    fn validating_a_batch_says_which_files_failed() {
        let dir = tempfile::tempdir().unwrap();
        let good = model(dir.path(), "good.yaml", GOOD);
        let stale = model(
            dir.path(),
            "stale.yaml",
            &GOOD.replace("value: 4", "value: 5"),
        );
        let (result, captured) = capture(|c| validate(c, &[good.clone(), stale]));
        let message = result.unwrap_err().to_string();
        assert!(message.contains("1 file(s) failed validation"), "{message}");
        for line in [
            "Validating 2 files",
            "good.yaml - OK",
            "stale.yaml - FAILED",
            "1 passed",
            "1 failed out of 2 files",
        ] {
            assert!(captured.out.contains(line), "{line} in {}", captured.out);
        }
        let (result, captured) = capture(|c| validate(c, &[good.clone(), good]));
        result.unwrap();
        assert!(captured.out.contains("2 passed"), "{}", captured.out);
    }

    #[test]
    fn validating_one_file_says_what_it_found() {
        let dir = tempfile::tempdir().unwrap();
        let good = model(dir.path(), "good.yaml", GOOD);
        let (result, captured) = capture(|c| validate(c, &[good]));
        result.unwrap();
        assert!(
            captured.out.contains("All scalar values match"),
            "{}",
            captured.out
        );

        let unstored = model(
            dir.path(),
            "u.yaml",
            &GOOD.replace("value: 4", "value: null"),
        );
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&unstored)));
        assert_eq!(
            result.unwrap_err().to_string(),
            "Validation error: 1 formula(s) have no stored result (outputs.b): run forge calculate"
        );
        let shown = "❌ 1 formula(s) have no stored result!\n   The formulas calculate; the file \
                     does not hold their results yet.\n\n   outputs.b\n\n💡 Run 'forge calculate'";
        assert!(captured.out.contains(shown), "{}", captured.out);
        let found = validate_core(&unstored).unwrap();
        assert_eq!(found.uncalculated, ["outputs.b"]);
        assert!(found.scalars_valid, "nothing stored is out of date");
        assert!(!found.passed);
        assert!(validate_core(&good_file(dir.path())).unwrap().passed);

        let empty = model(dir.path(), "e.yaml", "_forge_version: \"5.0.0\"\n");
        let (result, captured) = capture(|c| validate(c, &[empty]));
        result.unwrap();
        assert!(
            captured.out.contains("No tables or scalars"),
            "{}",
            captured.out
        );

        let stale = model(dir.path(), "s.yaml", &GOOD.replace("value: 4", "value: 5"));
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&stale)));
        assert!(result.unwrap_err().to_string().contains("out of date"));
        assert!(captured.out.contains("Expected: 4"), "{}", captured.out);
        let found = validate_core(&stale).unwrap();
        assert_eq!(found.mismatches.len(), 1);
        assert!(!found.scalars_valid);
    }

    #[test]
    fn a_table_with_columns_of_different_lengths_is_refused_everywhere() {
        let dir = tempfile::tempdir().unwrap();
        let ragged = model(
            dir.path(),
            "r.yaml",
            "_forge_version: \"5.1.0\"\nsales:\n  month: [Jan, Feb, Mar]\n  units: [10, 20]\n",
        );
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&ragged)));
        let err = result.unwrap_err().to_string();
        assert!(err.contains("units") && err.contains("2 rows"), "{err}");
        assert!(captured.out.contains("❌"), "{}", captured.out);
        // The MCP server, the REST API and Studio refuse it too
        let core = validate_core(&ragged).unwrap_err().to_string();
        assert_eq!(core, err);
    }

    #[test]
    fn a_formula_that_fails_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let broken = model(
            dir.path(),
            "b.yaml",
            "_forge_version: \"5.1.0\"\na: 1\nout:\n  b: {formula: \"=a / nothing\"}\n",
        );
        let (result, captured) = capture(|c| validate(c, &[broken]));
        assert!(result.is_err());
        assert!(
            captured.out.contains("❌ Formula validation failed:"),
            "{}",
            captured.out
        );
    }

    /// kinship-protocol's spread game, cut down: w*, a game's result, and
    /// scenarios that move them (ADR-074's first use).
    const STATED: &str = "_forge_version: \"5.6.0\"\nw: 0.6\nc: 0\n\
        payoffs: {T: 5, R: 3, P: 1, S: 0}\n\
        kinship:\n  threshold: {formula: \"=(T - c - R) / (T - P)\", value: 0.5}\n\
        games:\n  dilemma:\n    players: [me, you]\n    strategies: [cooperate, defect]\n    symmetric: true\n    \
        payoffs:\n      cooperate: {cooperate: =R, defect: =S}\n      defect: {cooperate: =T - c, defect: =P - c}\n\
        expect:\n  kinship.threshold: 0.5\n  dilemma.equilibria: 1\n\
        scenarios:\n  costly:\n    scalars: {c: 0.5}\n    expect: {threshold: 0.375, dilemma.equilibria: 1}\n  \
        ruinous:\n    scalars: {c: 1}\n    expect: {kinship.threshold: =1/4}\n  \
        unstated:\n    scalars: {c: 9}\n";

    #[test]
    fn every_expectation_is_checked_in_the_file_and_each_scenario_that_has_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = model(dir.path(), "m.yaml", STATED);
        let found = validate_core(&file).unwrap();
        assert!(
            found.expectations_met,
            "{:?}",
            found.expectation_differences
        );
        assert_eq!(found.expectations_checked, 5);
        assert_eq!(found.base_checked, 2);
        assert_eq!(found.scenarios_checked, 2, "unstated has no expect:");
        let (result, captured) = capture(|c| validate(c, &[file]));
        result.unwrap();
        assert!(
            captured
                .out
                .contains("✅ 5 expected results match (the file as written and 2 scenarios)"),
            "{}",
            captured.out
        );
        // Studio's edit check leaves them out
        let without = validate_core_with(
            &model(dir.path(), "x.yaml", &STATED.replace("0.375", "0.4")),
            false,
        )
        .unwrap();
        assert_eq!(without.expectations_checked, 0);
        assert!(without.expectations_met);
    }

    #[test]
    fn a_difference_names_the_scenario_the_result_and_both_numbers() {
        let dir = tempfile::tempdir().unwrap();
        let broken = STATED
            .replace(
                "{threshold: 0.375, dilemma.equilibria: 1}",
                "{threshold: 0.4, dilemma.equilibria: 2}",
            )
            .replace(
                "kinship.threshold: 0.5",
                "kinship.threshold: 0.5\n  kinship.thresold: 0.5",
            )
            .replace("=1/4", "=1/3");
        let file = model(dir.path(), "m.yaml", &broken);
        let found = validate_core(&file).unwrap();
        assert!(!found.expectations_met);
        let seen: Vec<(Option<&str>, &str, f64, Option<f64>)> = found
            .expectation_differences
            .iter()
            .map(|d| (d.scenario.as_deref(), d.name.as_str(), d.expected, d.got))
            .collect();
        assert_eq!(
            seen,
            [
                (None, "kinship.thresold", 0.5, None),
                (Some("costly"), "threshold", 0.4, Some(0.375)),
                (Some("costly"), "dilemma.equilibria", 2.0, Some(1.0)),
                (
                    Some("ruinous"),
                    "kinship.threshold",
                    0.333_333_333_333_333,
                    Some(0.25)
                ),
            ]
        );
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&file)));
        let err = result.unwrap_err().to_string();
        assert!(err.contains("4 of 6 expected results differ"), "{err}");
        for line in [
            "❌ 4 of 6 expected results differ (the file as written and 2 scenarios)",
            "   the file as written\n      kinship.thresold\n         Expected: 0.5\n         Forge:    the model gives no number by this name",
            "   scenario costly\n      threshold\n         Expected: 0.4\n         Forge:    0.375\n      dilemma.equilibria\n         Expected: 2\n         Forge:    1\n   scenario ruinous",
            "   scenario ruinous\n      kinship.threshold\n         Expected: 0.333333 (=1/3)\n         Forge:    0.25",
            "💡 The model no longer gives what its expect: says",
        ] {
            assert!(captured.out.contains(line), "{line}\n---\n{}", captured.out);
        }
    }

    #[test]
    fn an_ambiguous_name_and_stale_values_are_each_a_problem() {
        let dir = tempfile::tempdir().unwrap();
        let text = "_forge_version: \"5.6.0\"\na: {x: 1}\nb: {x: 2}\nout:\n  \
                    twice: {formula: \"=a.x * 2\", value: 5}\n\
                    scenarios:\n  one:\n    scalars: {a.x: 3}\n    expect: {out.twice: 6, x: 3}\n";
        let file = model(dir.path(), "m.yaml", text);
        let found = validate_core(&file).unwrap();
        let reasons: Vec<&str> = found
            .expectation_differences
            .iter()
            .map(|d| d.reason.as_deref().unwrap())
            .collect();
        assert_eq!(reasons.len(), 1, "out.twice is 6 under the scenario");
        let reason = reasons[0];
        assert!(reason.contains("'x' could be any of a.x, b.x"), "{reason}");
        assert_eq!(found.base_checked, 0);
        let (result, captured) = capture(|c| validate(c, &[file]));
        let err = result.unwrap_err().to_string();
        assert_eq!(
            err,
            "Validation error: Stored values are out of date (the formulas are valid): run \
             forge calculate; and 1 of 2 expected results differ"
        );
        assert!(captured.out.contains("(1 scenario)"), "{}", captured.out);
    }

    #[test]
    fn a_scenario_that_does_not_calculate_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let text = "_forge_version: \"5.6.0\"\nn: 2\nout:\n  r: {formula: \"=SQRT(n - 3)\"}\n\
                    scenarios:\n  bad:\n    scalars: {n: 1}\n    expect: {out.r: 1}\n  gone:\n    \
                    scalars: {nothing: 1}\n    expect: {out.r: 1}\n";
        let err = validate_core(&model(dir.path(), "m.yaml", &text.replace("n: 2", "n: 4")))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Scenario 'bad' does not calculate:"), "{err}");
        let gone = text.replace("bad:\n    scalars: {n: 1}\n    expect: {out.r: 1}\n  ", "");
        let err = validate_core(&model(dir.path(), "g.yaml", &gone.replace("n: 2", "n: 4")))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Scenario 'gone'"), "{err}");
    }

    #[test]
    fn a_file_of_expectations_and_no_scalars_is_still_checked() {
        let dir = tempfile::tempdir().unwrap();
        let text = "_forge_version: \"5.6.0\"\ngames:\n  g:\n    players: [a, b]\n    \
                    strategies: [x, y]\n    symmetric: true\n    payoffs:\n      \
                    x: {x: 1, y: 0}\n      y: {x: 0, y: 1}\nexpect: {g.equilibria: 3}\n";
        let (result, captured) = capture(|c| validate(c, &[model(dir.path(), "m.yaml", text)]));
        result.unwrap();
        assert!(
            captured
                .out
                .contains("✅ 1 expected results match (the file as written)"),
            "{}",
            captured.out
        );
    }

    /// A file of games alone is a model: its games are solved, and a broken
    /// one fails, where validate warned it found nothing and passed
    /// (roadmap F-VALIDATE-GAMES-ONLY); so is a Bayesian network alone
    #[test]
    fn a_file_of_games_alone_is_checked_and_says_what_it_found() {
        let dir = tempfile::tempdir().unwrap();
        let game = "  dilemma:\n    players: [me, you]\n    strategies: [cooperate, defect]\n    \
                    symmetric: true\n    payoffs:\n      cooperate: {cooperate: 3, defect: 0}\n      \
                    defect: {cooperate: 5, defect: 1}\n";
        let one = model(
            dir.path(),
            "one.yaml",
            &format!("_forge_version: \"5.6.0\"\ngames:\n{game}"),
        );
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&one)));
        result.unwrap();
        assert!(
            !captured.out.contains("No tables or scalars"),
            "{}",
            captured.out
        );
        let solved = format!(
            "   Found 0 tables, 0 scalars, 1 game\n   Solved 1 game: forge game {} shows each\n",
            one.display()
        );
        assert!(captured.out.contains(&solved), "{}", captured.out);
        let two = model(
            dir.path(),
            "two.yaml",
            &format!(
                "_forge_version: \"5.6.0\"\ngames:\n{game}{}",
                game.replace("dilemma", "again")
            ),
        );
        let (result, captured) = capture(|c| validate(c, &[two]));
        result.unwrap();
        assert!(
            captured.out.contains("Found 0 tables, 0 scalars, 2 games"),
            "{}",
            captured.out
        );
        let broken = model(
            dir.path(),
            "broken.yaml",
            &format!("_forge_version: \"5.6.0\"\ngames:\n{game}")
                .replace("cooperate: 5", "cooperate: =nosuch"),
        );
        let (result, _) = capture(|c| validate(c, &[broken]));
        assert!(
            result.is_err_and(|e| e.to_string().contains("Unknown variable: nosuch")),
            "a game that does not solve fails"
        );
        let (result, captured) =
            capture(|c| validate(c, &[PathBuf::from("examples/bayesian.yaml")]));
        result.unwrap();
        assert!(
            captured
                .out
                .contains("Found 0 tables, 0 scalars, a Bayesian network\n"),
            "{}",
            captured.out
        );
    }

    /// What a blind case expects of `forge validate`: pass, fail, or either
    #[derive(Clone, Copy)]
    enum Outcome {
        Passes,
        Fails,
        Either,
    }

    /// A blind case: its file, the outcome, whether the empty-file warning
    /// shows (`None`: not asserted), and a text the output must hold
    struct BlindCase {
        name: &'static str,
        yaml: String,
        outcome: Outcome,
        warns: Option<bool>,
        shows: Option<&'static str>,
    }

    const fn blind(
        name: &'static str,
        yaml: String,
        outcome: Outcome,
        warns: Option<bool>,
        shows: Option<&'static str>,
    ) -> BlindCase {
        BlindCase {
            name,
            yaml,
            outcome,
            warns,
            shows,
        }
    }

    const W: &str = "No tables or scalars found in YAML file";
    // Placeholder filled: the format the repository's games use
    const V: &str = "_forge_version: \"5.6.0\"\n";
    const DILEMMA: &str = "games:\n  dilemma:\n    description: \"Prisoner's dilemma\"\n    \
        players: [row, col]\n    strategies: [cooperate, defect]\n    payoffs:\n      \
        cooperate:\n        cooperate: [3, 3]\n        defect: [0, 5]\n      defect:\n        \
        cooperate: [5, 0]\n        defect: [1, 1]\n";
    const TOURNAMENT: &str = "games:\n  pd_round:\n    symmetric: true\n    players: [a, b]\n    \
        strategies: [cooperate, defect]\n    payoffs:\n      cooperate: {cooperate: 3, defect: 0}\n      \
        defect: {cooperate: 5, defect: 1}\n  contest:\n    tournament:\n      players:\n        \
        alice: tit_for_tat\n        bob: always_defect\n        carol: grim_trigger\n      \
        round: pd_round\n      rounds: 10\n";
    const CONTINUED: &str = "games:\n  pd_round:\n    symmetric: true\n    players: [a, b]\n    \
        strategies: [cooperate, defect]\n    payoffs:\n      cooperate: {cooperate: 3, defect: 0}\n      \
        defect: {cooperate: 5, defect: 1}\n  contest:\n    tournament:\n      players:\n        \
        r: {plays: random, cooperate: 0.25}\n        \
        g: {plays: generous_tit_for_tat, forgive: 0.5}\n        t: tit_for_tat\n      \
        round: pd_round\n      continuation: 0.9\n      noise: 0.01\n";
    const POPULATION: &str = "games:\n  pop:\n    symmetric: true\n    players: [a, b]\n    \
        strategies: [hawk, dove]\n    payoffs:\n      hawk: {hawk: -1, dove: 4}\n      \
        dove: {hawk: 0, dove: 2}\n    \
        dynamics:\n      generations: 50\n      start: {hawk: 0.5, dove: 0.5}\n      \
        baseline: 2\n";

    fn v(body: &str) -> String {
        format!("{V}{body}")
    }

    /// The cases that pass or only warn, as a fresh agent (Sonnet 5.5) wrote
    /// them on 2026-12-08 from the roadmap item, `forge validate --help` and
    /// `forge schema --summary games` alone, numbered as it numbered them.
    /// The maintainer ruled on 2026-12-08 on those that failed: a symmetric
    /// game of two players gives a strategy a mapping of the other player's
    /// strategies, not a list, which does not say which payoff is against
    /// which (the agent's lists are written as mappings here, and its list is
    /// held as a refusal in case 28); a file of zero bytes is refused for its
    /// missing `_forge_version` (case 1 dropped); and a scenario holds
    /// overrides, not `expect:` (case 25 dropped)
    fn blind_cases_that_hold() -> Vec<BlindCase> {
        vec![
            // 2. "a file with nothing still warns"
            blind(
                "2 only _forge_version",
                V.to_string(),
                Outcome::Either,
                Some(true),
                None,
            ),
            // 3. Games count as content; the payoffs are numbers, so nothing is stale
            blind(
                "3 one game alone",
                v(DILEMMA),
                Outcome::Passes,
                Some(false),
                None,
            ),
            // 4 and 6. The item's acceptance: one game and a tournament
            blind(
                "4 tournament and its round",
                v(TOURNAMENT),
                Outcome::Passes,
                Some(false),
                None,
            ),
            blind(
                "5 continuation and noise",
                v(CONTINUED),
                Outcome::Passes,
                Some(false),
                None,
            ),
            blind(
                "6 one game and a tournament",
                v(TOURNAMENT),
                Outcome::Passes,
                Some(false),
                None,
            ),
            // 7. Placeholder filled: a scalar as the repository writes one
            blind(
                "7 a game and a scalar",
                v(&format!(
                    "discount:\n  value: 0.9\n  formula: null\n{DILEMMA}"
                )),
                Outcome::Passes,
                Some(false),
                None,
            ),
            // 8. Placeholder filled: a payoff over <game>.others.<strategy>
            blind(
                "8 a game of three players",
                v(
                    "games:\n  commons:\n    symmetric: true\n    players: [p1, p2, p3]\n    \
                   strategies: [restrain, exploit]\n    payoffs:\n      \
                   restrain: =3 * commons.others.restrain + 1 * commons.others.exploit\n      \
                   exploit: =5 * commons.others.restrain + 2 * commons.others.exploit\n",
                ),
                Outcome::Either,
                Some(false),
                None,
            ),
            // 9. -1 > -2: every payoff is above minus the baseline
            blind(
                "9 a population",
                v(POPULATION),
                Outcome::Passes,
                Some(false),
                None,
            ),
            // 18. "continuation: Instead of rounds": only the warning is asserted
            blind(
                "18 rounds and continuation",
                v(&TOURNAMENT.replace("rounds: 10\n", "rounds: 10\n      continuation: 0.9\n")),
                Outcome::Either,
                Some(false),
                None,
            ),
            // 22. No game to count; nothing asserted but that it answers
            blind(
                "22 games: {}",
                v("games: {}\n"),
                Outcome::Either,
                None,
                None,
            ),
            // 27. Placeholder filled: the result names forge calculate prints.
            // Defect dominates (5 > 3, 1 > 0): one pure equilibrium, (defect,
            // defect), paying each player 1
            blind(
                "27 the equilibrium by hand",
                v(&format!(
                    "{DILEMMA}expect:\n  dilemma.pure_equilibria: 1\n  \
                     dilemma.equilibrium_1.row.payoff: 1\n  dilemma.equilibrium_1.col.payoff: 1\n"
                )),
                Outcome::Passes,
                Some(false),
                None,
            ),
        ]
    }

    /// The cases that must fail, from the same agent and the same sources
    fn blind_cases_that_fail() -> Vec<BlindCase> {
        let fails =
            |name, yaml: String, warns, shows| blind(name, v(&yaml), Outcome::Fails, warns, shows);
        vec![
            // 10. "adding up to 1"
            fails(
                "10 shares that add to 1.4",
                POPULATION.replace("hawk: 0.5, dove: 0.5", "hawk: 0.7, dove: 0.7"),
                Some(false),
                None,
            ),
            // 11. "a whole number from 1 to 100,000"
            fails(
                "11 no generations",
                POPULATION.replace("generations: 50", "generations: 0"),
                None,
                None,
            ),
            fails(
                "11 too many generations",
                POPULATION.replace("generations: 50", "generations: 100001"),
                None,
                None,
            ),
            // 12. A payoff that names nothing fails and names it
            fails(
                "12 a payoff naming nothing",
                DILEMMA.replace(
                    "cooperate: [3, 3]",
                    "cooperate: [\"=missing_scalar * 2\", 1]",
                ),
                Some(false),
                Some("missing_scalar"),
            ),
            // 13. "payoffs nested one level per player"
            fails(
                "13 a row missing",
                DILEMMA.replace(
                    "      defect:\n        cooperate: [5, 0]\n        defect: [1, 1]\n",
                    "",
                ),
                Some(false),
                None,
            ),
            // 14. "a cell is a list of one payoff per player"
            fails(
                "14 three payoffs for two players",
                DILEMMA.replace("cooperate: [3, 3]", "cooperate: [3, 3, 3]"),
                None,
                None,
            ),
            // 15. "Two or more players"
            fails(
                "15 one player",
                DILEMMA.replace("players: [row, col]", "players: [row]"),
                None,
                None,
            ),
            // 16. "starting with a letter"
            fails(
                "16 a name starting with a digit",
                DILEMMA.replace("  dilemma:", "  1dilemma:"),
                None,
                None,
            ),
            // 17. Not among the built-in strategies
            fails(
                "17 an unknown strategy",
                TOURNAMENT.replace("alice: tit_for_tat", "alice: tit_for_three_tats"),
                None,
                Some("tit_for_three_tats"),
            ),
            // 19. "from 0 to 0.9999"
            fails(
                "19 continuation of 1",
                CONTINUED.replace("continuation: 0.9", "continuation: 1.0"),
                None,
                None,
            ),
            // 20. round: names a game that is not there
            fails(
                "20 an unknown round",
                TOURNAMENT.replace("round: pd_round", "round: no_such_game"),
                None,
                Some("no_such_game"),
            ),
            // 21. "a symmetric game of two strategies"
            fails(
                "21 a round of three strategies",
                TOURNAMENT
                    .replace("[cooperate, defect]", "[c, d, e]")
                    .replace(
                        "cooperate: {cooperate: 3, defect: 0}\n      \
                         defect: {cooperate: 5, defect: 1}\n",
                        "c: {c: 3, d: 0, e: 1}\n      d: {c: 5, d: 1, e: 1}\n      \
                         e: {c: 1, d: 1, e: 1}\n",
                    ),
                None,
                None,
            ),
            // 28. The agent's own round, a list for each strategy: refused,
            // with the mapping that says which payoff is against which
            fails(
                "28 a symmetric row as a list",
                TOURNAMENT.replace(
                    "cooperate: {cooperate: 3, defect: 0}\n      \
                     defect: {cooperate: 5, defect: 1}\n",
                    "cooperate: [3, 0]\n      defect: [5, 1]\n",
                ),
                Some(false),
                Some("as cooperate: {cooperate: ..., defect: ...}"),
            ),
        ]
    }

    /// What is wrong with `case`'s run, if anything
    fn blind_failure(case: &BlindCase, passed: bool, out: &str) -> Option<String> {
        let outcome = match case.outcome {
            Outcome::Passes => passed,
            Outcome::Fails => !passed,
            Outcome::Either => true,
        };
        let warning = case.warns.is_none_or(|w| out.contains(W) == w);
        let shown = case.shows.is_none_or(|s| out.contains(s));
        (!(outcome && warning && shown)).then(|| format!("{}: passed {passed}\n{out}", case.name))
    }

    #[test]
    fn blind_cases_of_files_with_games() {
        let dir = tempfile::tempdir().unwrap();
        let mut failures = Vec::new();
        let cases = blind_cases_that_hold()
            .into_iter()
            .chain(blind_cases_that_fail());
        for (i, case) in cases.enumerate() {
            let file = model(dir.path(), &format!("case{i}.yaml"), &case.yaml);
            let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&file)));
            let error = result
                .as_ref()
                .err()
                .map(ToString::to_string)
                .unwrap_or_default();
            let out = format!("{}{}{error}", captured.out, captured.err);
            failures.extend(blind_failure(&case, result.is_ok(), &out));
        }
        assert_eq!(failures, Vec::<String>::new());
    }

    #[test]
    fn blind_case_24_a_batch_warns_of_the_empty_file_alone() {
        let dir = tempfile::tempdir().unwrap();
        let empty = model(dir.path(), "empty.yaml", V);
        let games = model(dir.path(), "games_only.yaml", &v(TOURNAMENT));
        let (result, captured) = capture(|c| validate(c, &[empty, games]));
        result.unwrap();
        assert_eq!(captured.out.matches(W).count(), 1, "{}", captured.out);
        let after_games = captured
            .out
            .split("games_only.yaml")
            .nth(1)
            .unwrap_or_default();
        assert!(!after_games.contains(W), "{}", captured.out);
    }

    #[test]
    fn a_blind_case_fails_when_its_outcome_warning_or_text_differs() {
        let case = blind(
            "made up",
            String::new(),
            Outcome::Fails,
            Some(false),
            Some("x"),
        );
        assert!(blind_failure(&case, true, "x").is_some());
        assert!(blind_failure(&case, false, W).is_some());
        assert!(blind_failure(&case, false, "y").is_some());
        assert!(blind_failure(&case, false, "x").is_none());
        let either = blind("either", String::new(), Outcome::Either, None, None);
        assert!(blind_failure(&either, true, "").is_none());
        let passes = blind("passes", String::new(), Outcome::Passes, None, None);
        assert!(blind_failure(&passes, false, "").is_some());
    }

    #[test]
    fn the_tolerance_is_absolute_below_1_and_relative_above() {
        assert!(meets(0.5, 0.500_000_9));
        assert!(!meets(0.5, 0.500_001_1));
        assert!(!meets(0.0, 0.000_125));
        assert!(meets(3.2e10, 3.2e10 + 30_000.0));
        assert!(!meets(3.2e10, 3.2e10 + 40_000.0));
        assert!(meets(-19.0 / 15.0, -1.266_666_7));
    }

    /// A file of only a decision tree has its tree checked, and a broken one
    /// fails (roadmap E-VALIDATE-TREE-ONLY).
    #[test]
    fn a_tree_alone_is_checked_as_a_tree() {
        let settlement = PathBuf::from("examples/questions/settlement.yaml");
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&settlement)));
        result.unwrap();
        assert!(
            !captured.out.contains("No tables or scalars"),
            "{}",
            captured.out
        );
        assert!(
            captured.out.contains(
                "Found the decision tree \"Settle or go to court\": its root and 4 more nodes"
            ),
            "{}",
            captured.out
        );
        assert!(
            captured.out.contains("✅ The tree is well formed"),
            "{}",
            captured.out
        );
        assert!(
            captured.out.contains("forge decision-tree "),
            "{}",
            captured.out
        );

        let dir = tempfile::tempdir().unwrap();
        let broken = model(
            dir.path(),
            "broken.yaml",
            "_forge_version: \"5.1.0\"\ndecision_tree:\n  name: t\n  root:\n    type: chance\n    \
             name: r\n    branches:\n      a: {probability: 0.5, value: 1}\n      b: {probability: 0.4, value: 2}\n",
        );
        let (result, captured) = capture(|c| validate(c, std::slice::from_ref(&broken)));
        assert!(result.is_err());
        assert!(
            captured.out.contains("❌ The decision tree: "),
            "{}",
            captured.out
        );
        assert!(!captured.out.contains("well formed"), "{}", captured.out);
        // The MCP server, the REST API and Studio give the same verdict
        assert!(validate_core(&settlement).unwrap().passed);
        assert!(validate_core(&broken).is_err());
        // Beside a game that solves, the broken tree still fails: games make
        // the model not empty, and the tree was checked only in an empty one
        let beside = model(
            dir.path(),
            "beside.yaml",
            &format!(
                "_forge_version: \"5.6.0\"\ngames:\n  g:\n    players: [me, you]\n    \
                 strategies: [x, y]\n    symmetric: true\n    payoffs:\n      \
                 x: {{x: 3, y: 0}}\n      y: {{x: 5, y: 1}}\n{}",
                "decision_tree:\n  name: t\n  root:\n    type: chance\n    name: r\n    \
                 branches:\n      a: {probability: 0.5, value: 1}\n      \
                 b: {probability: 0.4, value: 2}\n"
            ),
        );
        let (result, _) = capture(|c| validate(c, std::slice::from_ref(&beside)));
        assert!(result.is_err(), "0.5 + 0.4 is not 1");
        assert!(validate_core(&beside).is_err());
    }

    /// A file of scenarios alone has nothing to check unless one of them
    /// states what it should give.
    #[test]
    fn scenarios_alone_are_checked_only_when_one_states_its_results() {
        let dir = tempfile::tempdir().unwrap();
        let bare = model(
            dir.path(),
            "bare.yaml",
            "_forge_version: \"5.6.0\"\nscenarios:\n  s:\n    scalars: {}\n",
        );
        let (result, captured) = capture(|c| validate(c, &[bare]));
        result.unwrap();
        assert!(
            captured.out.contains("No tables or scalars"),
            "{}",
            captured.out
        );
        let stated = model(
            dir.path(),
            "stated.yaml",
            "_forge_version: \"5.6.0\"\nscenarios:\n  s:\n    scalars: {}\n    expect: {x: 1}\n",
        );
        let (result, captured) = capture(|c| validate(c, &[stated]));
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("1 of 1 expected results differ"));
        assert!(
            captured.out.contains("Found 0 tables, 0 scalars"),
            "{}",
            captured.out
        );
    }
}
