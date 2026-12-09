//! What `forge validate` prints of what it found: the stored values that
//! are missing or out of date, then the expectations not met.

use super::super::format_number;
use super::super::results::ValidationResult;
use crate::cli::console::outln;
use crate::cli::Console;
use crate::error::{ForgeError, ForgeResult};
use colored::Colorize;

/// What `forge validate` found: the stored values, then the expectations.
pub(super) fn report_validation(c: &mut Console<'_>, result: &ValidationResult) -> ForgeResult<()> {
    outln!(c);
    for warning in &result.warnings {
        outln!(c, "{}", format!("⚠️  {warning}").yellow());
    }
    let problems: Vec<String> = [report_stored(c, result), report_expectations(c, result)]
        .into_iter()
        .flatten()
        .collect();
    if result.passed {
        Ok(())
    } else {
        Err(ForgeError::Validation(problems.join("; and ")))
    }
}

/// Every formula has its result stored and every stored result matches its
/// formula, or each one that does not, with what it should be. The problem,
/// when there is one.
fn report_stored(c: &mut Console<'_>, result: &ValidationResult) -> Option<String> {
    let mut problems = Vec::new();
    if result.mismatches.is_empty() {
        outln!(c, "{}", "✅ All tables are valid!".bold().green());
        if result.uncalculated.is_empty() {
            outln!(
                c,
                "{}",
                "✅ All scalar values match their formulas!".bold().green()
            );
            return None;
        }
    } else {
        report_stale(c, result);
        problems.push("Stored values are out of date (the formulas are valid)".to_string());
    }
    if !result.uncalculated.is_empty() {
        problems.push(report_uncalculated(c, &result.uncalculated));
    }
    outln!(
        c,
        "{}",
        "💡 Run 'forge calculate' to update values".bold().yellow()
    );
    Some(format!("{}: run forge calculate", problems.join(", and ")))
}

/// The formulas with no stored result, one a line. The problem, in words.
fn report_uncalculated(c: &mut Console<'_>, names: &[String]) -> String {
    let problem = format!(
        "{} formula(s) have no stored result ({})",
        names.len(),
        names.join(", ")
    );
    outln!(
        c,
        "{}",
        format!("❌ {} formula(s) have no stored result!", names.len())
            .bold()
            .red()
    );
    outln!(
        c,
        "{}",
        "   The formulas calculate; the file does not hold their results yet.\n".yellow()
    );
    for name in names {
        outln!(c, "   {}", name.bright_blue().bold());
    }
    outln!(c);
    problem
}

/// Each stored result that is not what its formula gives, with both numbers.
fn report_stale(c: &mut Console<'_>, result: &ValidationResult) {
    outln!(
        c,
        "{}",
        format!("❌ Found {} value mismatches!", result.mismatches.len())
            .bold()
            .red()
    );
    outln!(
        c,
        "{}",
        "   The formulas are valid; the stored values are out of date.\n".yellow()
    );
    for m in &result.mismatches {
        outln!(c, "   {}", m.name.bright_blue().bold());
        outln!(
            c,
            "      Current:  {}",
            format_number(m.current_value).red()
        );
        outln!(
            c,
            "      Expected: {}",
            format_number(m.expected_value).green()
        );
        outln!(c, "      Diff:     {}", format!("{:.6}", m.diff).yellow());
        outln!(c);
    }
}

/// The expectations checked: all met, or each one that is not, under the
/// scenario it belongs to. The problem, when there is one.
fn report_expectations(c: &mut Console<'_>, result: &ValidationResult) -> Option<String> {
    if result.expectations_checked == 0 {
        return None;
    }
    let mut runs = Vec::new();
    if result.base_checked > 0 {
        runs.push("the file as written".to_string());
    }
    if result.scenarios_checked > 0 {
        let s = if result.scenarios_checked == 1 {
            ""
        } else {
            "s"
        };
        runs.push(format!("{} scenario{s}", result.scenarios_checked));
    }
    let runs = runs.join(" and ");
    let differences = &result.expectation_differences;
    if differences.is_empty() {
        outln!(
            c,
            "{}",
            format!(
                "✅ {} expected results match ({runs})",
                result.expectations_checked
            )
            .bold()
            .green()
        );
        return None;
    }
    let problem = format!(
        "{} of {} expected results differ",
        differences.len(),
        result.expectations_checked
    );
    outln!(c, "{}\n", format!("❌ {problem} ({runs})").bold().red());
    let mut heading = None;
    for d in differences {
        if heading != Some(&d.scenario) {
            heading = Some(&d.scenario);
            let title = d.scenario.as_ref().map_or_else(
                || "the file as written".to_string(),
                |s| format!("scenario {s}"),
            );
            outln!(c, "   {title}");
        }
        let formula = d
            .formula
            .as_ref()
            .map(|f| format!(" ({f})"))
            .unwrap_or_default();
        let got = d.got.map_or_else(
            || d.reason.clone().unwrap_or_default(),
            |g| format_number(g).red().to_string(),
        );
        outln!(c, "      {}", d.name.bright_blue().bold());
        outln!(
            c,
            "         Expected: {}{formula}",
            format_number(d.expected).green()
        );
        outln!(c, "         Forge:    {got}");
    }
    outln!(c);
    outln!(
        c,
        "{}",
        "💡 The model no longer gives what its expect: says. Change the model, or the \
         expectation if the model is right"
            .bold()
            .yellow()
    );
    Some(problem)
}
