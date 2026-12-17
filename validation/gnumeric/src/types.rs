//! Common types for forge-e2e-gnumeric.
//!
//! Defines the data structures for test specifications, test cases, and results.

use serde::Deserialize;
use std::collections::HashMap;

/// Test specification file structure.
#[derive(Debug, Deserialize)]
pub struct TestSpec {
    /// The forge schema version (e.g., "1.0.0").
    #[serde(rename = "_forge_version")]
    pub forge_version: String,

    /// Included files (`_includes`), each read as `@namespace.name`.
    #[serde(rename = "_includes", default)]
    pub includes: Vec<IncludeSpec>,

    /// Named sections containing test definitions.
    #[serde(flatten)]
    pub sections: HashMap<String, Section>,
}

/// One entry of `_includes`: a file, relative to the spec, and its namespace.
#[derive(Debug, Clone, Deserialize)]
pub struct IncludeSpec {
    /// Path of the included file, relative to the spec file.
    pub file: String,
    /// Namespace the spec's formulas read it by (`@namespace.name`).
    #[serde(rename = "as")]
    pub namespace: String,
}

/// A section in the test spec (e.g., "assumptions", "projections").
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Section {
    /// A table with columns of data, in the order of the file: `COLUMN` is a
    /// column's place in the table. It comes first: a `Scalar`'s fields are
    /// all optional, so a table of a period column alone (`{start, count,
    /// unit}`) would read as a scalar group, while a scalar's map never
    /// reads as a column.
    Table(indexmap::IndexMap<String, TableColumn>),
    /// A group of scalar values with optional formulas.
    ScalarGroup(HashMap<String, Scalar>),
}

/// A scalar value with optional formula and expected value.
#[derive(Debug, Deserialize)]
pub struct Scalar {
    /// The literal value (if no formula).
    pub value: Option<f64>,
    /// The Excel formula to evaluate.
    pub formula: Option<String>,
    /// Expected value for E2E validation.
    pub expected: Option<f64>,
    /// Skip reason (if set, test is skipped).
    pub skip: Option<String>,
    /// Reason Gnumeric cannot judge this case (if set, only Forge's own
    /// `calculate` result is checked).
    pub gnumeric_skip: Option<String>,
    /// Reason Gnumeric cannot read this case's workbook; if set, `LibreOffice`
    /// recalculates it instead.
    pub libreoffice: Option<String>,
}

/// A table column (array of values or formula).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TableColumn {
    /// Column of numeric values; `None` is an empty cell (model format 5.3.0).
    Numbers(Vec<Option<f64>>),
    /// Column of logical values (`[true, false]`); `None` is an empty cell
    /// (model format 5.7.0).
    Booleans(Vec<Option<bool>>),
    /// Column of string values; `None` is an empty cell (model format 5.7.0).
    Strings(Vec<Option<String>>),
    /// Column defined by a formula.
    Formula(String),
    /// A period column of model format 5.2.0: the dates `count` periods of
    /// one `unit` start on (`{start: 2026-12, count: 5, unit: month}`).
    Period {
        start: yaml_serde::Value,
        count: u64,
        unit: String,
    },
}

/// Individual test case extracted from a spec.
#[derive(Debug, Clone)]
pub struct TestCase {
    /// Fully qualified name (e.g., `assumptions.test_abs`).
    pub name: String,
    /// The Excel formula to evaluate.
    pub formula: String,
    /// The expected result value.
    pub expected: f64,
    /// The spec file it came from, whose tables and includes it is run with.
    pub source_file: std::path::PathBuf,
    /// Forge version from source file.
    pub forge_version: String,
    /// Why Gnumeric is not consulted for this case, if it is not.
    pub gnumeric_skip: Option<String>,
    /// Why `LibreOffice` recalculates this case instead of Gnumeric, if it does.
    pub libreoffice: Option<String>,
}

/// A test case that should be skipped.
#[derive(Debug, Clone)]
pub struct SkipCase {
    /// Fully qualified name.
    pub name: String,
    /// Reason for skipping.
    pub reason: String,
}

/// Result of running a test.
#[derive(Debug)]
pub enum TestResult {
    /// Test passed - actual matches expected.
    Pass {
        name: String,
        formula: String,
        expected: f64,
        actual: f64,
    },
    /// Test failed - mismatch or error.
    Fail {
        name: String,
        formula: String,
        expected: f64,
        actual: Option<f64>,
        error: String,
    },
    /// Test was skipped.
    Skip { name: String, reason: String },
}

impl TestResult {
    /// Returns `true` if this result is a pass.
    #[must_use]
    pub const fn is_pass(&self) -> bool {
        matches!(self, Self::Pass { .. })
    }

    /// Returns `true` if this result is a failure.
    #[must_use]
    pub const fn is_fail(&self) -> bool {
        matches!(self, Self::Fail { .. })
    }

    /// Returns the test name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Pass { name, .. } | Self::Fail { name, .. } | Self::Skip { name, .. } => name,
        }
    }
}

/// Extracts test cases from a test spec.
///
/// Scans all sections for scalar values that have both a formula and
/// an expected value defined. Tests with `skip` field are excluded.
#[must_use]
pub fn extract_test_cases(spec: &TestSpec, source_file: &std::path::Path) -> Vec<TestCase> {
    let mut cases = Vec::new();

    for (section_name, section) in &spec.sections {
        if section_name.starts_with('_') || section_name == "scenarios" {
            continue;
        }

        if let Section::ScalarGroup(scalars) = section {
            for (name, scalar) in scalars {
                // Skip tests marked with skip field
                if scalar.skip.is_some() {
                    continue;
                }
                if let (Some(formula), Some(expected)) = (&scalar.formula, scalar.expected) {
                    cases.push(TestCase {
                        name: format!("{section_name}.{name}"),
                        formula: formula.clone(),
                        expected,
                        source_file: source_file.to_path_buf(),
                        forge_version: spec.forge_version.clone(),
                        gnumeric_skip: scalar.gnumeric_skip.clone(),
                        libreoffice: scalar.libreoffice.clone(),
                    });
                }
            }
        }
    }

    cases
}

/// Extracts table data sections from a test spec as YAML string.
///
/// Returns a string containing all table sections in YAML format,
/// suitable for inclusion in a generated test file.
#[must_use]
pub fn extract_table_data_yaml(spec: &TestSpec) -> String {
    use std::fmt::Write;
    let mut yaml = String::new();

    for (section_name, section) in &spec.sections {
        // Skip metadata sections and assumptions (which contain tests)
        if section_name.starts_with('_') || section_name == "assumptions" {
            continue;
        }

        // Check if this is a table section (has array values, not scalars with formulas)
        if let Section::Table(columns) = section {
            let _ = writeln!(yaml, "{section_name}:");
            for (col_name, col_data) in columns {
                match col_data {
                    TableColumn::Numbers(nums) => {
                        let nums_str: Vec<String> = nums
                            .iter()
                            .map(|n| n.map_or_else(|| "null".to_string(), |n| n.to_string()))
                            .collect();
                        let _ = writeln!(yaml, "  {col_name}: [{}]", nums_str.join(", "));
                    },
                    TableColumn::Booleans(truths) => {
                        let truths: Vec<String> = truths
                            .iter()
                            .map(|t| t.map_or_else(|| "null".to_string(), |t| t.to_string()))
                            .collect();
                        let _ = writeln!(yaml, "  {col_name}: [{}]", truths.join(", "));
                    },
                    TableColumn::Strings(strs) => {
                        let strs_escaped: Vec<String> = strs
                            .iter()
                            .map(|s| {
                                s.as_ref()
                                    .map_or_else(|| "null".to_string(), |s| format!("\"{s}\""))
                            })
                            .collect();
                        let _ = writeln!(yaml, "  {col_name}: [{}]", strs_escaped.join(", "));
                    },
                    TableColumn::Formula(f) => {
                        // A formula may hold text in quotes: `=LEFT(d, 4) & "x"`
                        let escaped = f.replace('\\', "\\\\").replace('"', "\\\"");
                        let _ = writeln!(yaml, "  {col_name}: \"{escaped}\"");
                    },
                    TableColumn::Period { start, count, unit } => {
                        let start = match start {
                            yaml_serde::Value::String(s) => format!("\"{s}\""),
                            other => yaml_serde::to_string(other)
                                .unwrap_or_default()
                                .trim()
                                .to_string(),
                        };
                        let _ = writeln!(
                            yaml,
                            "  {col_name}: {{start: {start}, count: {count}, unit: {unit}}}"
                        );
                    },
                }
            }
        }
    }

    yaml
}

/// Extracts skip cases from a test spec.
#[must_use]
pub fn extract_skip_cases(spec: &TestSpec) -> Vec<SkipCase> {
    let mut cases = Vec::new();

    for (section_name, section) in &spec.sections {
        if section_name.starts_with('_') || section_name == "scenarios" {
            continue;
        }

        if let Section::ScalarGroup(scalars) = section {
            for (name, scalar) in scalars {
                if let Some(reason) = &scalar.skip {
                    cases.push(SkipCase {
                        name: format!("{section_name}.{name}"),
                        reason: reason.clone(),
                    });
                }
            }
        }
    }

    cases
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn spec(yaml: &str) -> TestSpec {
        yaml_serde::from_str(yaml).unwrap()
    }

    #[test]
    fn a_case_is_a_scalar_with_a_formula_and_an_expected_value() {
        let spec = spec(
            r#"
_forge_version: "1.0.0"
_meta:
  hidden: {formula: "=1", expected: 1}
scenarios:
  base: {formula: "=1", expected: 1}
t:
  v: [1, 2]
assumptions:
  test_abs:
    value: null
    formula: "=ABS(-42)"
    expected: 42
    gnumeric_skip: no Excel answer
    libreoffice: LET
  no_expected: {formula: "=1"}
  no_formula: {value: 3, expected: 3}
  skipped: {formula: "=1", expected: 1, skip: why}
"#,
        );
        assert_eq!(spec.forge_version, "1.0.0");
        let cases = extract_test_cases(&spec, Path::new("spec.yaml"));
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].name, "assumptions.test_abs");
        assert_eq!(cases[0].formula, "=ABS(-42)");
        assert!((cases[0].expected - 42.0).abs() < f64::EPSILON);
        assert_eq!(cases[0].source_file, Path::new("spec.yaml"));
        assert_eq!(cases[0].gnumeric_skip.as_deref(), Some("no Excel answer"));
        assert_eq!(cases[0].libreoffice.as_deref(), Some("LET"));
        let skips = extract_skip_cases(&spec);
        assert_eq!(skips.len(), 1);
        assert_eq!(
            (skips[0].name.as_str(), skips[0].reason.as_str()),
            ("assumptions.skipped", "why")
        );
    }

    #[test]
    fn a_result_says_what_it_is_and_whose_it_is() {
        let pass = TestResult::Pass {
            name: "p".to_string(),
            formula: "=1".to_string(),
            expected: 1.0,
            actual: 1.0,
        };
        let fail = TestResult::Fail {
            name: "f".to_string(),
            formula: "=1".to_string(),
            expected: 1.0,
            actual: None,
            error: "wrong".to_string(),
        };
        let skip = TestResult::Skip {
            name: "s".to_string(),
            reason: "why".to_string(),
        };
        assert!(pass.is_pass() && !pass.is_fail());
        assert!(fail.is_fail() && !fail.is_pass());
        assert!(!skip.is_pass() && !skip.is_fail());
        assert_eq!([pass.name(), fail.name(), skip.name()], ["p", "f", "s"]);
    }

    /// A table's columns come out in the order of the file: `COLUMN` numbers
    /// them, and a name sorted or hashed would give another number. An empty
    /// cell stays null, among numbers, text and logical values.
    #[test]
    fn a_tables_columns_keep_the_order_of_the_file() {
        let spec = spec(
            r#"
_forge_version: "1.0.0"
t:
  zeta: [1, null]
  alpha: "=zeta * \"a\\b\""
  mid: ["b", null, "a"]
  omega: [3, 4]
  flag: [true, null, false]
"#,
        );
        assert_eq!(
            extract_table_data_yaml(&spec),
            "t:\n  zeta: [1, null]\n  alpha: \"=zeta * \\\"a\\\\b\\\"\"\n  mid: [\"b\", null, \"a\"]\n  omega: [3, 4]\n  flag: [true, null, false]\n"
        );
    }

    #[test]
    fn only_tables_are_table_data() {
        let spec = spec(
            r#"
_forge_version: "1.0.0"
_meta:
  v: [1]
assumptions:
  v: [1]
inputs:
  rate: {value: 0.1}
"#,
        );
        assert_eq!(extract_table_data_yaml(&spec), "");
    }

    #[test]
    fn a_period_column_keeps_its_start_count_and_unit() {
        let text = spec("_forge_version: \"5.2.0\"\nt:\n  v: [1]\n  p: {start: \"2026-12\", count: 5, unit: month}\n");
        assert_eq!(
            extract_table_data_yaml(&text),
            "t:\n  v: [1]\n  p: {start: \"2026-12\", count: 5, unit: month}\n"
        );
        let year = spec(
            "_forge_version: \"5.2.0\"\nt:\n  v: [1]\n  p: {start: 2026, count: 3, unit: year}\n",
        );
        assert_eq!(
            extract_table_data_yaml(&year),
            "t:\n  v: [1]\n  p: {start: 2026, count: 3, unit: year}\n"
        );
    }

    #[test]
    fn a_table_of_a_period_column_alone_is_a_table() {
        let text = spec(
            "_forge_version: \"5.2.0\"\nt:\n  p: {start: \"2026-12\", count: 5, unit: month}\n",
        );
        assert_eq!(
            extract_table_data_yaml(&text),
            "t:\n  p: {start: \"2026-12\", count: 5, unit: month}\n"
        );
    }
}
