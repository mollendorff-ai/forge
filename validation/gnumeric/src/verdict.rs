//! A case's verdict, from Forge's answer, the engine's and Forge's after
//! export and import.

use crate::types::{TestCase, TestResult};

/// A formula `forge export` wrote as its value: (name, Forge's reason).
pub type WrittenAsValue = (String, String);

/// What the engine gave for a formula `forge export` wrote as a value.
const NOT_CALCULATED: &str =
    "forge export wrote this formula as a value, so the spreadsheet engine did not calculate it";

/// The engine's value, unless Forge wrote the formula as a value: then
/// the engine only read back Forge's number, and judged nothing, so the case
/// fails unless it has a `gnumeric_skip` saying why.
///
/// # Errors
///
/// Returns an error if `value` is one, or `name` was written as a value.
pub fn not_calculated(
    written_as_values: &[WrittenAsValue],
    name: &str,
    value: Result<f64, String>,
) -> Result<f64, String> {
    match written_as_values.iter().find(|(n, _)| n == name) {
        Some((_, reason)) => Err(format!("{NOT_CALCULATED}: written as {reason}")),
        None => value,
    }
}

/// Builds a failing result.
#[must_use]
pub fn fail(tc: &TestCase, actual: Option<f64>, error: String) -> TestResult {
    TestResult::Fail {
        name: tc.name.clone(),
        formula: tc.formula.clone(),
        expected: tc.expected,
        actual,
        error,
    }
}

/// Whether a computed value equals the expected one.
fn matches(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 1e-9_f64.max(expected.abs() * 1e-9)
}

/// Combines Forge's own result, the engine's and Forge's after export and
/// import into one verdict.
#[must_use]
pub fn judge(
    tc: &TestCase,
    forge: &Result<f64, String>,
    gnumeric: &Result<f64, String>,
    roundtrip: &Result<f64, String>,
) -> TestResult {
    let mut problems = Vec::new();
    let mut shown = None;

    match forge {
        Ok(v) if matches(*v, tc.expected) => {},
        Ok(v) => {
            shown = Some(*v);
            problems.push(format!(
                "forge calculate gave {v}, expected {}",
                tc.expected
            ));
        },
        Err(e) => problems.push(e.clone()),
    }
    match gnumeric {
        _ if tc.gnumeric_skip.is_some() => {},
        Ok(v) if matches(*v, tc.expected) => {},
        Ok(v) => {
            shown = shown.or(Some(*v));
            let engine = if tc.libreoffice.is_some() {
                "LibreOffice"
            } else {
                "Gnumeric"
            };
            problems.push(format!(
                "{engine} recalculation of the export gave {v}, expected {}",
                tc.expected
            ));
        },
        Err(e) => problems.push(e.clone()),
    }
    match roundtrip {
        Ok(v) if matches(*v, tc.expected) => {},
        Ok(v) => {
            shown = shown.or(Some(*v));
            problems.push(format!(
                "after forge export and forge import, forge calculate gave {v}, expected {}",
                tc.expected
            ));
        },
        Err(e) => problems.push(format!("export and import: {e}")),
    }

    match forge {
        Ok(actual) if problems.is_empty() => TestResult::Pass {
            name: tc.name.clone(),
            formula: tc.formula.clone(),
            expected: tc.expected,
            actual: *actual,
        },
        _ => fail(tc, shown, problems.join("; ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn case(gnumeric_skip: Option<&str>, libreoffice: Option<&str>) -> TestCase {
        TestCase {
            name: "a.b".to_string(),
            formula: "=1".to_string(),
            expected: 1.0,
            source_file: PathBuf::from("spec.yaml"),
            forge_version: "1.0.0".to_string(),
            gnumeric_skip: gnumeric_skip.map(str::to_string),
            libreoffice: libreoffice.map(str::to_string),
        }
    }

    fn error(result: &TestResult) -> (Option<f64>, &str) {
        match result {
            TestResult::Fail { actual, error, .. } => (*actual, error),
            _ => (None, "not a failure"),
        }
    }

    #[test]
    fn a_case_passes_when_all_three_agree_with_the_expected_value() {
        let one: Result<f64, String> = Ok(1.0 + 1e-12);
        let result = judge(&case(None, None), &one, &one, &one);
        assert!(result.is_pass());
        assert!(!result.is_fail());
        assert_eq!(error(&result), (None, "not a failure"));
    }

    #[test]
    fn each_disagreement_is_named_and_the_first_value_shown() {
        let result = judge(&case(None, None), &Ok(2.0), &Ok(3.0), &Ok(4.0));
        assert!(result.is_fail());
        assert_eq!(
            error(&result),
            (
                Some(2.0),
                "forge calculate gave 2, expected 1; Gnumeric recalculation of the export gave 3, expected 1; after forge export and forge import, forge calculate gave 4, expected 1"
            )
        );
        let in_libreoffice = judge(&case(None, Some("LET")), &Ok(1.0), &Ok(3.0), &Ok(1.0));
        assert_eq!(
            error(&in_libreoffice),
            (
                Some(3.0),
                "LibreOffice recalculation of the export gave 3, expected 1"
            )
        );
        let after_import = judge(&case(None, None), &Ok(1.0), &Ok(1.0), &Ok(4.0));
        assert_eq!(
            error(&after_import),
            (
                Some(4.0),
                "after forge export and forge import, forge calculate gave 4, expected 1"
            )
        );
    }

    #[test]
    fn errors_are_named_and_an_engine_skipped_is_not_asked() {
        let broken = |what: &str| Err(what.to_string());
        let result = judge(&case(None, None), &broken("a"), &broken("b"), &broken("c"));
        assert_eq!(error(&result), (None, "a; b; export and import: c"));
        let skipped = judge(
            &case(Some("no Excel answer"), None),
            &Ok(1.0),
            &Ok(5.0),
            &Ok(1.0),
        );
        assert!(skipped.is_pass());
    }

    #[test]
    fn a_formula_written_as_a_value_was_not_calculated() {
        let written = vec![(
            "assumptions.test_0".to_string(),
            "a value (why)".to_string(),
        )];
        assert_eq!(
            not_calculated(&written, "assumptions.test_0", Ok(1.0)),
            Err(format!("{NOT_CALCULATED}: written as a value (why)"))
        );
        assert_eq!(
            not_calculated(&written, "assumptions.test_1", Ok(1.0)),
            Ok(1.0)
        );
    }
}
