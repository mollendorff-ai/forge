//! Structured result types for CLI commands
//!
//! These types capture computation results that were previously only printed.
//! Used by both CLI (format & print) and MCP server (serialize to JSON).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Whether a value is its type's default (a count of 0), to leave it out of
/// JSON
fn is_zero<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Result of the validate command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    /// The file passes: every formula has its result stored, each stored
    /// result is what its formula gives, and every expectation is met. The
    /// command line, the MCP server, the REST API and Forge Studio all read
    /// this one verdict.
    #[serde(default)]
    pub passed: bool,
    /// Every stored `value:` matches its formula
    pub scalars_valid: bool,
    pub table_count: usize,
    pub scalar_count: usize,
    /// The stored values that do not match their formula
    pub mismatches: Vec<ValidationMismatch>,
    /// The formulas with no stored result yet, by name, in file order (as
    /// `forge report` names them): the file is not what `forge calculate`
    /// writes
    #[serde(default)]
    pub uncalculated: Vec<String>,
    /// How many expectations (`expect:`, ADR-074) were checked, in the file
    /// as written and in the scenarios
    #[serde(default)]
    pub expectations_checked: usize,
    /// How many expectations of the file as written were checked
    #[serde(default)]
    pub base_checked: usize,
    /// How many scenarios with an `expect:` were calculated and checked
    #[serde(default)]
    pub scenarios_checked: usize,
    /// Every expectation checked is met (true when there are none)
    #[serde(default)]
    pub expectations_met: bool,
    /// Each expectation the model does not meet
    #[serde(default)]
    pub expectation_differences: Vec<ExpectationCheck>,
    /// The plan figure of each uncertain (`MC.*`) input the model was
    /// validated with, by name; empty when no input is uncertain. When it is
    /// not, the verdict is the model's at plan (ADR-076), and a formula with
    /// no stored result is not a failure: `forge calculate` refuses an
    /// uncertain model, so none of its results can be stored. Left out of the
    /// JSON when empty
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub at_plan: std::collections::BTreeMap<String, f64>,
    /// What the model says that is valid but probably not what was meant (an
    /// `MC.Lognormal` given a logarithm's mean and sd). Not a failure. Left
    /// out of the JSON when empty
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// One expectation checked against what Forge gives (ADR-074)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpectationCheck {
    /// The scenario, or `None` for the file as written
    pub scenario: Option<String>,
    /// The result, as `expect:` names it
    pub name: String,
    /// Its full name, when the model gives a number by it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Whether Forge gives what it says, within 10⁻⁶ × max(1, |expected|)
    #[serde(default)]
    pub met: bool,
    /// What `expect:` says it should be
    pub expected: f64,
    /// The formula the expectation was written as, when it was one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// What Forge gives, or `None` when it gives no number by that name
    pub got: Option<f64>,
    /// How far apart they are, when Forge gives one
    pub diff: Option<f64>,
    /// Why there is no number to compare, when there is none
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A single value mismatch found during validation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationMismatch {
    pub name: String,
    pub current_value: f64,
    pub expected_value: f64,
    pub diff: f64,
}

/// Result of the calculate command
///
/// In JSON a date scalar's value is its text (`"2026-10-31"`), as a cell of a
/// date column is (ADR-060); here it is its day number in `scalars`, named in
/// `dates`. Tables and scalars are in the model's order here, which is how
/// `forge calculate` prints them, and in name order in JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "CalculationWire", into = "CalculationWire")]
pub struct CalculationResult {
    pub tables: IndexMap<String, TableSummary>,
    pub scalars: IndexMap<String, Option<f64>>,
    /// The scalars whose value is a date
    pub dates: std::collections::BTreeSet<String>,
    /// The scalars whose value is TRUE or FALSE, or text that spells a
    /// number, held in `scalars` as 1 or 0 or as that number (ADR-060's
    /// addendum of 2026-12-13)
    pub kinds: BTreeMap<String, crate::types::ScalarKind>,
    /// Each scalar with a `format:`, as that format shows it (ADR-061)
    pub formatted: BTreeMap<String, String>,
    pub unit_warnings: Vec<String>,
    /// Each name under IFERROR, IFNA, TYPE or an IS function that names
    /// nothing in the model (E-UNKNOWN-NAME-UNDER-IFERROR)
    pub warnings: Vec<String>,
    pub file_updated: bool,
    /// How many stored values the run changed in the file (0 when nothing
    /// was written)
    pub values_updated: usize,
    pub dry_run: bool,
    /// The file as read, before a scenario or the plan changed it (not in
    /// JSON)
    pub read: ModelRead,
    /// The uncertain (`MC.*`) inputs, each with the plan figure it was
    /// calculated at, in name order: empty unless the model was calculated at
    /// plan (ADR-076)
    pub at_plan: BTreeMap<String, f64>,
    /// The expectations of the run calculated, the file as written or the
    /// scenario applied, each checked (ADR-074)
    pub expectations: Vec<ExpectationCheck>,
}

/// What a model file holds as read: what `forge calculate --verbose` says it
/// found before it calculates.
#[derive(Debug, Clone, Default)]
pub struct ModelRead {
    pub tables: usize,
    pub scalars: usize,
    /// Its scenarios' names
    pub scenarios: Vec<String>,
}

impl CalculationResult {
    /// A scalar's value as the model shows it: the date's text for a date,
    /// TRUE or FALSE for a logical value, the text for text, else the number.
    #[must_use]
    pub fn shown(&self, name: &str) -> Option<String> {
        use crate::types::ScalarKind;
        let value = self.scalars.get(name).copied().flatten()?;
        Some(match self.kinds.get(name) {
            Some(ScalarKind::Logical) => if value == 0.0 { "FALSE" } else { "TRUE" }.to_string(),
            Some(ScalarKind::Text(text)) => text.clone(),
            _ if self.dates.contains(name) => {
                crate::core::array_calculator::evaluator::serial_date_text(value)
            },
            _ => value.to_string(),
        })
    }
}

/// [`CalculationResult`] as JSON: each scalar a number, a date's text, `true`
/// or `false`, a text or null.
#[derive(Serialize, Deserialize)]
struct CalculationWire {
    tables: BTreeMap<String, TableSummary>,
    scalars: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    formatted: BTreeMap<String, String>,
    unit_warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<String>,
    file_updated: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    values_updated: usize,
    dry_run: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    at_plan: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    expectations: Vec<ExpectationCheck>,
}

impl From<CalculationResult> for CalculationWire {
    fn from(r: CalculationResult) -> Self {
        let scalars = r
            .scalars
            .iter()
            .map(|(name, value)| {
                let json = match (value, r.kinds.get(name)) {
                    (Some(n), Some(crate::types::ScalarKind::Logical)) => {
                        serde_json::Value::Bool(*n != 0.0)
                    },
                    (Some(_), Some(crate::types::ScalarKind::Text(text))) => {
                        serde_json::Value::String(text.clone())
                    },
                    (Some(n), _) if r.dates.contains(name) => serde_json::Value::String(
                        crate::core::array_calculator::evaluator::serial_date_text(*n),
                    ),
                    (Some(n), _) => serde_json::json!(n),
                    (None, _) => serde_json::Value::Null,
                };
                (name.clone(), json)
            })
            .collect();
        Self {
            tables: r.tables.into_iter().collect(),
            scalars,
            formatted: r.formatted,
            unit_warnings: r.unit_warnings,
            warnings: r.warnings,
            file_updated: r.file_updated,
            values_updated: r.values_updated,
            dry_run: r.dry_run,
            at_plan: r.at_plan,
            expectations: r.expectations,
        }
    }
}

impl From<CalculationWire> for CalculationResult {
    fn from(w: CalculationWire) -> Self {
        let mut dates = std::collections::BTreeSet::new();
        let mut kinds = BTreeMap::new();
        let scalars = w
            .scalars
            .into_iter()
            .map(|(name, json)| {
                let value = match &json {
                    serde_json::Value::String(text) => {
                        let serial =
                            crate::core::array_calculator::evaluator::excel_date_serial(text);
                        if serial.is_some() {
                            dates.insert(name.clone());
                            serial
                        } else {
                            // Text that reads as a number is held as that
                            // number, as the calculation holds it (Held::of)
                            let number =
                                crate::core::array_calculator::evaluator::Value::Text(text.clone())
                                    .as_number()
                                    .filter(|n| n.is_finite());
                            if number.is_some() {
                                kinds.insert(
                                    name.clone(),
                                    crate::types::ScalarKind::Text(text.clone()),
                                );
                            }
                            number
                        }
                    },
                    serde_json::Value::Bool(b) => {
                        kinds.insert(name.clone(), crate::types::ScalarKind::Logical);
                        Some(f64::from(u8::from(*b)))
                    },
                    other => other.as_f64(),
                };
                (name, value)
            })
            .collect();
        Self {
            tables: w.tables.into_iter().collect(),
            scalars,
            dates,
            kinds,
            formatted: w.formatted,
            unit_warnings: w.unit_warnings,
            warnings: w.warnings,
            file_updated: w.file_updated,
            values_updated: w.values_updated,
            dry_run: w.dry_run,
            read: ModelRead::default(),
            at_plan: w.at_plan,
            expectations: w.expectations,
        }
    }
}

/// Summary of a calculated table
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableSummary {
    pub name: String,
    pub column_count: usize,
    pub row_count: usize,
    pub columns: Vec<String>,
    /// Calculated values of every column, in row order: numbers, text, dates
    /// (as text) or booleans. Keyed by column name, in name order.
    #[serde(default)]
    pub values: BTreeMap<String, Vec<serde_json::Value>>,
    /// Each column with a `format:`, as that format shows its values
    /// (ADR-061); an empty cell is ""
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formatted: BTreeMap<String, Vec<String>>,
}

/// Result of the audit command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditResult {
    pub variable: String,
    pub var_type: String,
    pub current_value: Option<f64>,
    pub calculated_value: Option<f64>,
    pub formula: Option<String>,
    /// For a table column: its calculated values, in row order (`None` is an empty cell)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculated_values: Option<Vec<Option<f64>>>,
    pub dependencies: Vec<AuditDep>,
    /// The value in the file matches the calculated one, and the model calculates
    pub is_valid: bool,
    /// Why the model does not calculate, if it does not (values are then the file's)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculation_error: Option<String>,
    /// What to check: NPV or IRR reading a column with empty cells (ADR-059)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// The calculated value as a date, when it is one (ADR-060)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculated_date: Option<String>,
    /// How many inputs the file has: scalars typed in, with no formula
    #[serde(default)]
    pub input_count: usize,
    /// The inputs that say no `source:`, in name order
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs_without_source: Vec<String>,
    /// How many inputs are labelled `validation_status: ESTIMATED`
    #[serde(default)]
    pub estimated_inputs: usize,
    /// The file pins none of its results with a top-level `expect:` (ADR-074)
    #[serde(default)]
    pub no_expect: bool,
    /// The file's model format is earlier than 5.6.0, which adds `expect:`:
    /// a top-level `expect:` there is a group named expect (ADR-074)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expect_needs_upgrade: bool,
}

/// One name a formula reads, with what it reads in turn
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditDep {
    pub name: String,
    /// `Scalar`, `Included scalar`, `Column[table]` or `Unknown`
    pub dep_type: String,
    pub formula: Option<String>,
    /// A scalar's calculated value
    pub value: Option<f64>,
    pub children: Vec<Self>,
    /// A column's calculated values, in row order (`None` is an empty cell, ADR-059)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<Option<f64>>>,
    /// The included file it comes from
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Shown earlier in the tree, so its dependencies are not repeated
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeated: bool,
    /// A scalar's value as a date, when it is one (ADR-060)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

/// Result of the export command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub input_path: String,
    pub output_path: String,
    pub table_count: usize,
    pub scalar_count: usize,
    /// Formulas written as values because Excel cannot express them, and
    /// parts of the model that are not exported at all (scenarios); the
    /// reason in `not_checked`, if any, comes first
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Why the workbook could not be checked: the model does not calculate,
    /// so its formulas were written without results
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_checked: Option<String>,
}

/// Result of an in-memory (buffer) export — returned when no `excel_path` is given
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportBufferResult {
    pub table_count: usize,
    pub scalar_count: usize,
    /// Base64-encoded .xlsx file content
    pub excel_base64: String,
    /// Size of the raw Excel file in bytes
    pub byte_count: usize,
    /// What the export could not do, for example that the model does not calculate
    pub warnings: Vec<String>,
}

/// Result of the import command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub input_path: String,
    pub output_path: String,
    pub table_count: usize,
    pub scalar_count: usize,
    pub mode: String,
    /// Formulas imported as values because Forge cannot express them
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Included files written beside the model, from the sheets of an included file
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub included_files: Vec<String>,
    /// Each table imported, in the workbook's order
    #[serde(default)]
    pub tables: Vec<ImportedTable>,
    /// How many formulas were kept as formulas
    #[serde(default)]
    pub formulas_kept: usize,
    /// With `--split-files`: every file written, the included ones too
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files_written: Vec<String>,
}

/// A table `forge import` read from a workbook
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedTable {
    pub name: String,
    pub columns: usize,
    pub rows: usize,
}

/// Result of sensitivity analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitivityResult {
    pub vary: String,
    pub output: String,
    pub data: SensitivityData,
}

/// Sensitivity data — one-variable or two-variable
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SensitivityData {
    OneVar {
        entries: Vec<SensitivityEntry>,
    },
    TwoVar {
        vary2: String,
        row_values: Vec<f64>,
        col_values: Vec<f64>,
        matrix: Vec<Vec<Option<f64>>>,
    },
}

/// A single point in 1D sensitivity analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitivityEntry {
    pub input: f64,
    pub output: Option<f64>,
    pub error: Option<String>,
}

/// Result of goal-seek (also used for break-even)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalSeekResult {
    pub vary: String,
    pub target: String,
    pub target_value: f64,
    pub solution: f64,
    pub achieved: f64,
    pub error: f64,
    pub iterations: i32,
    pub converged: bool,
    /// When the search did not converge: the input and output on each side
    /// of where it stopped, lower input first. The output jumps there from
    /// one side of the target to the other without reaching it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<[GoalSeekSide; 2]>,
}

/// One input tried by goal-seek, and the output it gave
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GoalSeekSide {
    pub input: f64,
    pub output: f64,
}

/// Result of variance analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VarianceAnalysis {
    pub results: Vec<VarianceEntry>,
    pub favorable_count: usize,
    pub unfavorable_count: usize,
    /// Variances whose direction is unknown (no `better:` and no telling name)
    pub no_direction_count: usize,
    /// Variances exactly on budget (not counted as favorable)
    pub on_target_count: usize,
    pub alert_count: usize,
    pub threshold: f64,
    /// Scalars missing or empty in one of the two models; not compared
    pub not_compared: Vec<String>,
}

/// A single variance entry (serializable version of `VarianceResult`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VarianceEntry {
    pub name: String,
    pub budget: f64,
    pub actual: f64,
    pub variance: f64,
    /// Variance as a percentage of the size of the budget
    pub variance_pct: f64,
    /// `false` when that percentage means nothing (n/m): the budget is zero,
    /// or the budget and the actual have opposite signs
    #[serde(default = "meaningful")]
    pub pct_meaningful: bool,
    /// `null` when Forge cannot tell whether higher or lower is better
    pub is_favorable: Option<bool>,
    /// "higher", "lower" or "unknown"
    pub better: String,
    pub exceeds_threshold: bool,
}

const fn meaningful() -> bool {
    true
}

/// Result of scenario comparison
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonResult {
    pub scenarios: Vec<String>,
    pub variables: Vec<String>,
    /// Variable, then scenario, in model and request order
    pub values: indexmap::IndexMap<String, indexmap::IndexMap<String, Option<f64>>>,
    /// The `description` of each scenario that has one
    #[serde(default, skip_serializing_if = "indexmap::IndexMap::is_empty")]
    pub descriptions: indexmap::IndexMap<String, String>,
    /// The variables whose values are dates, held as day numbers in `values`
    /// and shown as dates, also in JSON (ADR-060)
    #[serde(skip)]
    pub dates: std::collections::BTreeSet<String>,
    /// The `format:` of each variable that has one (ADR-061), used by the
    /// table and Markdown; JSON and CSV keep the full numbers
    #[serde(skip)]
    pub formats: std::collections::BTreeMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::{CalculationResult, VarianceEntry};

    const WIRE: &str = r#"{
  "tables": {},
  "scalars": {"s.due": "2026-01-31", "s.n": 4.5, "s.empty": null, "s.text": "words",
    "s.hit": true, "s.miss": false, "s.code": "05", "s.loose": "2026-1-31",
    "s.padded": " 5", "s.huge": "1e999"},
  "unit_warnings": [],
  "file_updated": false,
  "dry_run": true
}"#;

    /// A date comes back from JSON as its day number and is named; a string
    /// that is no date, and an empty scalar, have no number.
    #[test]
    fn dates_numbers_and_gaps_come_back_from_json() {
        let result: CalculationResult = serde_json::from_str(WIRE).unwrap();
        assert_eq!(result.scalars["s.due"], Some(46053.0));
        assert_eq!(result.scalars["s.n"], Some(4.5));
        assert_eq!(result.scalars["s.empty"], None);
        assert_eq!(result.scalars["s.text"], None);
        assert_eq!(
            result.dates.iter().collect::<Vec<_>>(),
            [&"s.due".to_string()]
        );
        assert_eq!(result.shown("s.due"), Some("2026-01-31".to_string()));
        assert_eq!(result.shown("s.n"), Some("4.5".to_string()));
        assert_eq!(result.shown("s.empty"), None);
        assert_eq!(result.shown("s.missing"), None);
        // A logical value is 1 or 0 and shows as TRUE or FALSE, and text
        // that spells a number is that number and shows as its text
        assert_eq!(result.scalars["s.hit"], Some(1.0));
        assert_eq!(result.scalars["s.miss"], Some(0.0));
        assert_eq!(result.scalars["s.code"], Some(5.0));
        assert_eq!(result.shown("s.hit").as_deref(), Some("TRUE"));
        assert_eq!(result.shown("s.miss").as_deref(), Some("FALSE"));
        assert_eq!(result.shown("s.code").as_deref(), Some("05"));
        // As the calculation holds them: a loosely written date is text read
        // as its day number, spaces around a number are no part of it, and
        // text past the largest number is none
        assert_eq!(result.scalars["s.loose"], Some(46053.0));
        assert_eq!(result.shown("s.loose").as_deref(), Some("2026-1-31"));
        assert_eq!(result.scalars["s.padded"], Some(5.0));
        assert_eq!(result.scalars["s.huge"], None);
    }

    /// And back to JSON: a date as its text, a number as a number, a gap as null.
    #[test]
    fn dates_numbers_and_gaps_go_out_as_json() {
        let result: CalculationResult = serde_json::from_str(WIRE).unwrap();
        let json: serde_json::Value = serde_json::to_value(&result).unwrap();
        assert_eq!(
            json["scalars"],
            serde_json::json!({
                "s.due": "2026-01-31",
                "s.n": 4.5,
                "s.empty": null,
                "s.text": null,
                "s.hit": true,
                "s.miss": false,
                "s.code": "05",
                "s.loose": "2026-1-31",
                "s.padded": " 5",
                "s.huge": null,
            })
        );
    }

    /// An entry written before `pct_meaningful` existed has a percentage that
    /// means something.
    #[test]
    fn an_old_variance_entry_has_a_meaningful_percentage() {
        let old = r#"{"name": "n", "budget": 1.0, "actual": 2.0, "variance": 1.0,
            "variance_pct": 100.0, "is_favorable": true, "better": "higher",
            "exceeds_threshold": false}"#;
        let entry: VarianceEntry = serde_json::from_str(old).unwrap();
        assert!(entry.pct_meaningful);
    }
}
