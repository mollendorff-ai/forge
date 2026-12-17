use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

mod decision;
mod overrides;
mod scalar_kind;
pub use decision::{Decision, DecisionOption};
pub use scalar_kind::ScalarKind;

//==============================================================================
// Forge v1.0.0 Array Model Types
//==============================================================================

/// Column value types (homogeneous arrays)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ColumnValue {
    /// Array of numbers (f64)
    Number(Vec<f64>),
    /// Array of text strings
    Text(Vec<String>),
    /// Array of ISO date strings (YYYY-MM or YYYY-MM-DD)
    Date(Vec<String>),
    /// Array of booleans
    Boolean(Vec<bool>),
    /// A column of numbers with an empty cell (`None`), written `null` in
    /// model format 5.3.0 (ADR-059). Only data: a formula never gives an
    /// empty cell, and a column without one is `Number`.
    Blanks(Vec<Option<f64>>),
    /// A column of text with an empty cell (`None`), written `null` in model
    /// format 5.7.0, as `Blanks` is for numbers (ADR-059's addendum of
    /// 2026-12-13). Only data; a column of text without one is `Text`.
    TextBlanks(Vec<Option<String>>),
    /// A column whose rows hold values of more than one kind (text in some
    /// rows, numbers in others), each row kept as it was given, as a cell is
    /// in Excel: a formula column (`=IF(n > 3, "big", n)`,
    /// E-MIXED-FORMULA-COLUMN), or a column of data in model format 5.7.0
    /// (`['n/a', 100, 200]`, ADR-095). A column of one kind is `Number`,
    /// `Text` or `Boolean`, and only data holds an empty cell.
    Mixed(Vec<CellValue>),
}

/// One row's value in a column whose rows hold more than one kind of value
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CellValue {
    Number(f64),
    Text(String),
    Boolean(bool),
    /// An empty cell, `null` in a column of data (ADR-095); a formula never
    /// gives one (ADR-059)
    Empty,
}

impl ColumnValue {
    /// The column of `cells`: `Number`, `Text` or `Boolean` when every cell
    /// is of that kind (and `Number` when there is none), `Mixed` otherwise
    #[must_use]
    pub fn from_cells(cells: Vec<CellValue>) -> Self {
        let numbers = cells.iter().map(|cell| match cell {
            CellValue::Number(n) => Some(*n),
            _ => None,
        });
        if let Some(numbers) = numbers.collect() {
            return Self::Number(numbers);
        }
        let texts = cells.iter().map(|cell| match cell {
            CellValue::Text(t) => Some(t.clone()),
            _ => None,
        });
        if let Some(texts) = texts.collect() {
            return Self::Text(texts);
        }
        let logicals = cells.iter().map(|cell| match cell {
            CellValue::Boolean(b) => Some(*b),
            _ => None,
        });
        logicals
            .collect::<Option<Vec<bool>>>()
            .map_or(Self::Mixed(cells), Self::Boolean)
    }
}

impl ColumnValue {
    /// How to give this column `rows` values, as the message of a table whose
    /// columns differ in length says it: the numbers it has, cut or filled up
    /// with 0 (a place for the value not yet given), written as it goes in
    /// the file; or the other columns given as many as it has.
    #[must_use]
    pub fn same_length_as(&self, name: &str, rows: usize) -> String {
        let own = self.len();
        let others = format!("give the other columns {own} values");
        let Self::Number(values) = self else {
            return format!("Give `{name}` {rows} values, or {others}");
        };
        let key = if name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            name.to_string()
        } else {
            format!("\"{name}\"")
        };
        let shown: Vec<String> = (0..rows)
            .map(|row| values.get(row).copied().unwrap_or(0.0).to_string())
            .collect();
        let zero = if own < rows {
            " (replace the 0 with the value it should have)"
        } else {
            ""
        };
        format!(
            "Write it as `{key}: [{}]`{zero}, or {others}",
            shown.join(", ")
        )
    }

    /// Get the length of the array
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::Number(v) => v.len(),
            Self::Text(v) | Self::Date(v) => v.len(),
            Self::Boolean(v) => v.len(),
            Self::Blanks(v) => v.len(),
            Self::TextBlanks(v) => v.len(),
            Self::Mixed(v) => v.len(),
        }
    }

    /// Check if array is empty
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Get the type name as a string
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Number(_) | Self::Blanks(_) => "Number",
            Self::Text(_) | Self::TextBlanks(_) => "Text",
            Self::Date(_) => "Date",
            Self::Boolean(_) => "Boolean",
            Self::Mixed(_) => "Mixed",
        }
    }

    /// The numbers of a column of numbers, an empty cell as 0 (what a formula
    /// reads it as); `None` for a column of another type
    #[must_use]
    pub fn numbers(&self) -> Option<std::borrow::Cow<'_, [f64]>> {
        match self {
            Self::Number(v) => Some(std::borrow::Cow::Borrowed(v)),
            Self::Blanks(v) => Some(std::borrow::Cow::Owned(
                v.iter().map(|n| n.unwrap_or(0.0)).collect(),
            )),
            _ => None,
        }
    }

    /// The texts of a column of text; `None` for a column of another type
    #[must_use]
    pub fn texts(&self) -> Option<&[String]> {
        match self {
            Self::Text(v) => Some(v),
            _ => None,
        }
    }
}

/// A column in a table (v4.0 enhanced with metadata)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    pub name: String,
    pub values: ColumnValue,
    /// Rich metadata (v4.0) - unit, notes, source, `validation_status`
    #[serde(default)]
    pub metadata: Metadata,
}

impl Column {
    #[must_use]
    pub fn new(name: String, values: ColumnValue) -> Self {
        Self {
            name,
            values,
            metadata: Metadata::default(),
        }
    }

    #[must_use]
    pub const fn with_metadata(name: String, values: ColumnValue, metadata: Metadata) -> Self {
        Self {
            name,
            values,
            metadata,
        }
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.values.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// A table with column arrays
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Table {
    pub name: String,
    pub columns: IndexMap<String, Column>,
    /// Row-wise formulas (e.g., "profit: =revenue - expenses")
    pub row_formulas: IndexMap<String, String>,
    /// The metadata of a formula column written in its long form
    /// (`{formula: "=...", unit: ..., format: ...}`), by column (ADR-061)
    #[serde(default)]
    pub formula_metadata: IndexMap<String, Metadata>,
    /// Data columns and row formulas live in two maps, so neither map alone
    /// knows whether `year` came before `revenue`. This records the order in
    /// which names were first added (the order of the model file, or of the
    /// sheet on import). See [`Table::column_names`].
    #[serde(skip)]
    column_order: Vec<String>,
}

impl Table {
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            name,
            columns: IndexMap::new(),
            row_formulas: IndexMap::new(),
            formula_metadata: IndexMap::new(),
            column_order: Vec::new(),
        }
    }

    /// The metadata of column `name`: a data column's, or a formula column's
    /// from its long form (ADR-061).
    #[must_use]
    pub fn metadata(&self, name: &str) -> Option<&Metadata> {
        self.formula_metadata
            .get(name)
            .or_else(|| self.columns.get(name).map(|c| &c.metadata))
    }

    /// The `format:` of column `name`, if it has one (ADR-061).
    #[must_use]
    pub fn format_of(&self, name: &str) -> Option<&str> {
        self.metadata(name).and_then(|m| m.format.as_deref())
    }

    pub fn add_column(&mut self, column: Column) {
        self.note_column(&column.name);
        self.columns.insert(column.name.clone(), column);
    }

    pub fn add_row_formula(&mut self, name: String, formula: String) {
        self.note_column(&name);
        self.row_formulas.insert(name, formula);
    }

    /// The names in the order they were first added, which
    /// [`Table::column_names`] starts from
    pub(crate) fn column_order(&self) -> &[String] {
        &self.column_order
    }

    fn note_column(&mut self, name: &str) {
        if !self.column_order.iter().any(|n| n == name) {
            self.column_order.push(name.to_string());
        }
    }

    /// Every column name (data columns and row formulas, each once) in model
    /// order. Names added straight to `columns` or `row_formulas`, without
    /// `add_column` or `add_row_formula`, come after the recorded ones, in
    /// the order of those maps.
    #[must_use]
    pub fn column_names(&self) -> Vec<&String> {
        let mut seen = std::collections::HashSet::new();
        let recorded = self
            .column_order
            .iter()
            .filter(|n| self.columns.contains_key(*n) || self.row_formulas.contains_key(*n));
        recorded
            .chain(self.columns.keys())
            .chain(self.row_formulas.keys())
            .filter(|name| seen.insert(name.as_str()))
            .collect()
    }

    /// Get the number of rows (length of first column, all should be same)
    pub fn row_count(&self) -> usize {
        self.columns.values().next().map_or(0, Column::len)
    }

    /// Validate all columns have the same length
    ///
    /// # Errors
    ///
    /// Returns an error if any column has a different length than the first column.
    pub fn validate_lengths(&self) -> Result<(), String> {
        let row_count = self.row_count();
        for (name, column) in &self.columns {
            if column.len() != row_count {
                return Err(format!(
                    "Column '{}' has {} rows, expected {} rows. {}",
                    name,
                    column.len(),
                    row_count,
                    column.values.same_length_as(name, row_count)
                ));
            }
        }
        Ok(())
    }
}

//==============================================================================
// Scalar Variables (for aggregations and summary values)
//==============================================================================

/// Rich metadata for financial models (v4.0)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Metadata {
    /// Unit of measurement (CAD, USD, %, count, days, ratio)
    pub unit: Option<String>,
    /// Human-readable explanation
    pub notes: Option<String>,
    /// Source reference (<file:field> or URL)
    pub source: Option<String>,
    /// Validation status (VALIDATED, PROJECTED, ESTIMATED)
    pub validation_status: Option<String>,
    /// Last updated timestamp
    pub last_updated: Option<String>,
    /// Which way is good, for variance analysis: "higher" or "lower"
    pub better: Option<String>,
    /// How the number is shown: an Excel number-format code that Forge
    /// reads (`"#,##0.00"`, `"0.0%"`; ADR-061). It never changes the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

impl Metadata {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.unit.is_none()
            && self.notes.is_none()
            && self.source.is_none()
            && self.validation_status.is_none()
            && self.last_updated.is_none()
            && self.better.is_none()
            && self.format.is_none()
    }
}

/// A scalar variable with optional formula and metadata (v4.0 enhanced)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variable {
    pub path: String,
    pub value: Option<f64>,
    pub formula: Option<String>,
    /// Rich metadata (v4.0) - unit, notes, source, `validation_status`
    #[serde(default)]
    pub metadata: Metadata,
    /// Whether `value` is a date, held as its day number (ADR-060): written
    /// as a date, or a formula whose value is one
    #[serde(default)]
    pub is_date: bool,
    /// What a formula's value is beside its number: a logical value, or
    /// text that spells a number (ADR-060's addendum of 2026-12-13)
    #[serde(default)]
    pub kind: ScalarKind,
}

impl Variable {
    /// The value as the model shows it: the date's text for a date
    /// (`2026-10-31`), `None` for a number.
    #[must_use]
    pub fn date_text(&self) -> Option<String> {
        self.value
            .filter(|_| self.is_date)
            .map(crate::core::array_calculator::evaluator::serial_date_text)
    }

    /// The value as its `format:` shows it (ADR-061), if it has one.
    #[must_use]
    pub fn formatted(&self) -> Option<String> {
        use crate::core::array_calculator::evaluator::text::number_format::format_value;
        let format = self.metadata.format.as_ref()?;
        format_value(&self.as_value()?, format).ok()
    }

    /// The value as JSON: the date's text for a date, `true` or `false` for a
    /// logical value, the text for text, else the number.
    #[must_use]
    pub fn json_value(&self) -> serde_json::Value {
        use crate::core::array_calculator::evaluator::Value;
        match self.as_value() {
            Some(Value::Number(n)) => serde_json::json!(crate::core::precision::to_15_digits(n)),
            Some(Value::Boolean(b)) => serde_json::Value::Bool(b),
            Some(other) => serde_json::Value::String(other.as_text()),
            None => serde_json::Value::Null,
        }
    }

    /// Create a new variable with default (empty) metadata
    #[must_use]
    pub fn new(path: String, value: Option<f64>, formula: Option<String>) -> Self {
        Self {
            path,
            value,
            formula,
            metadata: Metadata::default(),
            is_date: false,
            kind: ScalarKind::Number,
        }
    }

    /// Create a new variable with metadata (v4.0)
    #[must_use]
    pub const fn with_metadata(
        path: String,
        value: Option<f64>,
        formula: Option<String>,
        metadata: Metadata,
    ) -> Self {
        Self {
            path,
            value,
            formula,
            metadata,
            is_date: false,
            kind: ScalarKind::Number,
        }
    }
}

//==============================================================================
// Cross-File References (v4.0)
//==============================================================================

/// An include directive for cross-file references (v4.0)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Include {
    /// Path to the included file (relative to current file)
    pub file: String,
    /// Namespace alias for referencing (e.g., "sources" for @sources.field)
    pub namespace: String,
}

impl Include {
    #[must_use]
    pub const fn new(file: String, namespace: String) -> Self {
        Self { file, namespace }
    }
}

/// Resolved include with parsed model data
#[derive(Debug, Clone)]
pub struct ResolvedInclude {
    /// The include directive
    pub include: Include,
    /// Resolved absolute path
    pub resolved_path: std::path::PathBuf,
    /// Parsed model from the included file
    pub model: ParsedModel,
}

//==============================================================================
// Scenarios (for multi-scenario modeling)
//==============================================================================

/// A named scenario with variable overrides
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Scenario {
    /// Variable overrides for this scenario (`variable_name` -> value)
    pub overrides: HashMap<String, f64>,
    /// What the scenario is, in words (the `description` of the full form)
    #[serde(default)]
    pub description: Option<String>,
    /// The overrides written as a date, held as its day number (ADR-060)
    #[serde(default)]
    pub dates: std::collections::BTreeSet<String>,
    /// What the scenario should give, in the file's order (`expect:`, ADR-074)
    #[serde(default)]
    pub expect: Vec<Expected>,
}

/// One result a model states it should give (`expect:`, model format 5.6.0,
/// ADR-074): a scalar the calculation gives, and its value, written as a
/// number or as a formula over numbers only (`=2/11`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expected {
    /// The scalar, as the file names it
    pub name: String,
    /// The value it should have
    pub value: f64,
    /// The formula it was written as, when it was one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
}

impl Scenario {
    #[must_use]
    pub fn new() -> Self {
        Self {
            overrides: HashMap::new(),
            description: None,
            dates: std::collections::BTreeSet::new(),
            expect: Vec::new(),
        }
    }

    pub fn add_override(&mut self, name: String, value: f64) {
        self.overrides.insert(name, value);
    }
}

//==============================================================================
// Parsed Model
//==============================================================================

/// Parsed Forge model (v4.0 with cross-file references)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedModel {
    /// Tables with column arrays
    pub tables: IndexMap<String, Table>,

    /// Scalar variables (for summary values and aggregations)
    pub scalars: IndexMap<String, Variable>,

    /// Aggregation formulas (formulas that reduce columns to scalars)
    pub aggregations: HashMap<String, String>,

    /// Named scenarios with variable overrides
    pub scenarios: HashMap<String, Scenario>,

    /// Cross-file includes (v4.0) - parsed but not yet resolved
    #[serde(default)]
    pub includes: Vec<Include>,

    /// Resolved includes with loaded models (populated after resolution)
    #[serde(skip)]
    pub resolved_includes: HashMap<String, ResolvedInclude>,

    /// Document names from multi-document YAML files (v4.4.2)
    /// Empty for single-document files
    #[serde(default)]
    pub documents: Vec<String>,

    /// Games, by name, in the file's order (model format 5.5.0, ADR-068)
    #[serde(default)]
    pub games: IndexMap<String, crate::games::Game>,

    /// The Bayesian network, with its probabilities as written (a number or
    /// a formula) and its named queries, calculated as a cell of the model
    /// (ADR-074)
    #[serde(default)]
    pub network: Option<crate::bayesian::WrittenNetwork>,

    /// The analysis sections the file has, in the file's order, each once:
    /// `monte_carlo`, `tornado`, `decision_tree`, `real_options`, `bootstrap`
    /// and `bayesian_network`. Their commands read them; Forge Studio shows a
    /// file's kind of model by them (ADR-077)
    #[serde(default)]
    pub analyses: Vec<String>,
    /// What the file as written should give (the top-level `expect:`,
    /// model format 5.6.0, ADR-074); each scenario has its own
    #[serde(default)]
    pub expect: Vec<Expected>,
    /// The choice between named options (`decision:`, model format 5.7.0,
    /// ADR-083), made by `forge simulate` on its draws
    #[serde(default)]
    pub decision: Option<Decision>,

    /// The file the model was read from, for messages that name it
    #[serde(skip)]
    pub source: Option<std::path::PathBuf>,
}

impl ParsedModel {
    /// Check that every table has columns of one length.
    ///
    /// A formula that reads a table finds this out when it runs; this finds it
    /// for a table nothing reads, so `validate` can refuse it and `export` can warn.
    ///
    /// # Errors
    ///
    /// Returns an error naming the first table (in name order) with a column
    /// of a different length than its first column.
    pub fn check_table_lengths(&self) -> Result<(), String> {
        let mut names: Vec<&String> = self.tables.keys().collect();
        names.sort();
        for name in names {
            self.tables[name]
                .validate_lengths()
                .map_err(|e| format!("Table '{name}': {e}"))?;
        }
        Ok(())
    }

    #[must_use]
    pub fn new() -> Self {
        Self {
            tables: IndexMap::new(),
            scalars: IndexMap::new(),
            aggregations: HashMap::new(),
            scenarios: HashMap::new(),
            source: None,
            includes: Vec::new(),
            resolved_includes: HashMap::new(),
            documents: Vec::new(),
            games: IndexMap::new(),
            network: None,
            analyses: Vec::new(),
            expect: Vec::new(),
            decision: None,
        }
    }

    /// Add an include directive (v4.0)
    pub fn add_include(&mut self, include: Include) {
        self.includes.push(include);
    }

    /// Check if model has unresolved includes
    #[must_use]
    pub fn has_unresolved_includes(&self) -> bool {
        !self.includes.is_empty() && self.resolved_includes.is_empty()
    }

    pub fn add_scenario(&mut self, name: String, scenario: Scenario) {
        self.scenarios.insert(name, scenario);
    }

    /// The scenarios' names, sorted, so that what lists them (calculate
    /// --verbose) says the same on every run: `scenarios` is a `HashMap`.
    #[must_use]
    pub fn scenario_names(&self) -> Vec<&String> {
        let mut names: Vec<&String> = self.scenarios.keys().collect();
        names.sort();
        names
    }

    pub fn add_table(&mut self, table: Table) {
        self.tables.insert(table.name.clone(), table);
    }

    pub fn add_scalar(&mut self, name: String, variable: Variable) {
        self.scalars.insert(name, variable);
    }

    pub fn add_aggregation(&mut self, name: String, formula: String) {
        self.aggregations.insert(name, formula);
    }

    /// Resolve a scenario override key to its full dotted scalar path.
    ///
    /// If the key matches an existing scalar exactly, returns it as-is.
    /// For simple (non-dotted) names with no exact match, searches for
    /// scalars ending with `.name` and returns the full path if exactly one
    /// matches.
    ///
    /// # Errors
    ///
    /// Returns an error if multiple grouped scalars share the same suffix, or
    /// if no scalar matches. An override that matched nothing used to create
    /// a new scalar that no formula read, so a misspelled name gave the base
    /// numbers under the scenario's name.
    pub fn resolve_scalar_name(&self, name: &str) -> Result<String, String> {
        if self.scalars.contains_key(name) {
            return Ok(name.to_string());
        }

        // Only try suffix matching for simple (non-dotted) names
        if !name.contains('.') {
            let suffix = format!(".{name}");
            let matches: Vec<&str> = self
                .scalars
                .keys()
                .filter(|k| k.ends_with(&suffix))
                .map(String::as_str)
                .collect();

            match matches.len() {
                1 => return Ok(matches[0].to_string()),
                n if n > 1 => {
                    let mut sorted = matches;
                    sorted.sort_unstable();
                    return Err(format!(
                        "Ambiguous scenario override '{name}': matches {}. Use the full dotted path.",
                        sorted.join(", ")
                    ));
                },
                _ => {},
            }
        }

        let hint = self
            .closest_scalar(name)
            .map(|c| format!(" Did you mean '{c}'?"))
            .unwrap_or_default();
        Err(format!(
            "Scenario override '{name}' does not name a scalar in the model.{hint}"
        ))
    }

    /// Whether `name` is under a game (`stag_hunt.equilibria`, ADR-068) or
    /// the network (`bayesian_network.one.defector`, ADR-074): a result
    /// worked out when the model is calculated, which is not a scalar before.
    #[must_use]
    pub fn names_calculated_result(&self, name: &str) -> bool {
        name.split_once('.').is_some_and(|(section, _)| {
            self.games.contains_key(section)
                || (section == crate::bayesian::written::SECTION && self.network.is_some())
        })
    }

    /// The scalar whose name is closest to `name`, if one is close enough to
    /// be a likely typo. Among the closest last parts, a name in the group
    /// written (the part before the last dot) comes first, then the closest
    /// full name.
    fn closest_scalar(&self, name: &str) -> Option<&str> {
        let split = |s: &str| {
            s.rsplit_once('.').map_or_else(
                || (String::new(), s.to_string()),
                |(g, l)| (g.to_string(), l.to_string()),
            )
        };
        let (group, wanted) = split(name);
        self.scalars
            .keys()
            .map(|k| {
                let (g, l) = split(k);
                (
                    edit_distance(&l, &wanted),
                    g != group,
                    edit_distance(k, name),
                    k.as_str(),
                )
            })
            .filter(|(d, ..)| *d <= 2.max(wanted.len() / 4))
            .min()
            .map(|(.., k)| k)
    }
}

use crate::error::edit_distance;

impl Default for ParsedModel {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of row `row` (from 0) of the uncertain column `table.column`, as
/// `forge simulate` reports it: `years.shock (row 2)`, the way it names one
/// row of an output column.
#[must_use]
pub fn row_input_name(table: &str, column: &str, row: usize) -> String {
    format!("{table}.{column} (row {})", row + 1)
}

/// The table, column and row (from 0) of a name [`row_input_name`] wrote.
/// The table keeps an include's `@namespace.` in front of it.
#[must_use]
pub fn parse_row_input_name(name: &str) -> Option<(&str, &str, usize)> {
    let (path, row) = name.strip_suffix(')')?.rsplit_once(" (row ")?;
    let row: usize = row.parse().ok()?;
    let (table, column) = path.rsplit_once('.')?;
    Some((table, column, row.checked_sub(1)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A column of numbers is shown cut or filled up with 0; any other, in words
    #[test]
    fn a_column_says_how_to_give_it_as_many_values_as_the_others() {
        let numbers = ColumnValue::Number(vec![1.0, 2.5]);
        assert_eq!(
            numbers.same_length_as("b", 3),
            "Write it as `b: [1, 2.5, 0]` (replace the 0 with the value it should have), or give the other columns 2 values"
        );
        assert_eq!(
            ColumnValue::Number(vec![1.0, 2.0, 3.0]).same_length_as("b", 2),
            "Write it as `b: [1, 2]`, or give the other columns 3 values"
        );
        assert_eq!(
            ColumnValue::Number(vec![1.0]).same_length_as("unit cost", 2),
            "Write it as `\"unit cost\": [1, 0]` (replace the 0 with the value it should have), or give the other columns 1 values"
        );
        assert_eq!(
            ColumnValue::Text(vec!["x".to_string()]).same_length_as("name", 2),
            "Give `name` 2 values, or give the other columns 1 values"
        );
    }

    /// The texts of a column of text, and none of a column of numbers
    #[test]
    fn texts_of_a_column() {
        let names = ColumnValue::Text(vec!["a".to_string(), "b".to_string()]);
        assert_eq!(names.texts(), Some(&["a".to_string(), "b".to_string()][..]));
        assert_eq!(ColumnValue::Number(vec![1.0]).texts(), None);
    }

    #[test]
    fn blanks_read_as_zero_and_a_variable_gives_its_json() {
        let blanks = ColumnValue::Blanks(vec![Some(1.5), None]);
        assert!(ColumnValue::Text(vec![]).numbers().is_none());
        assert_eq!(blanks.numbers().unwrap().into_owned(), [1.5, 0.0]);
        let mut v = Variable::new("a.d".to_string(), Some(46_000.0), None);
        assert_eq!(v.json_value(), serde_json::json!(46_000.0));
        v.is_date = true;
        assert_eq!(v.json_value(), serde_json::json!("2025-12-09"));
        v.is_date = false;
        v.value = None;
        assert_eq!(v.json_value(), serde_json::Value::Null);
    }

    // =========================================================================
    // Metadata Tests (v4.0)
    // =========================================================================

    #[test]
    fn test_metadata_default_is_empty() {
        let metadata = Metadata::default();
        assert!(metadata.is_empty());
        assert!(metadata.unit.is_none());
        assert!(metadata.notes.is_none());
        assert!(metadata.source.is_none());
        assert!(metadata.validation_status.is_none());
        assert!(metadata.last_updated.is_none());
    }

    #[test]
    fn test_metadata_with_unit_not_empty() {
        let metadata = Metadata {
            unit: Some("CAD".to_string()),
            ..Default::default()
        };
        assert!(!metadata.is_empty());
    }

    #[test]
    fn test_metadata_with_notes_not_empty() {
        let metadata = Metadata {
            notes: Some("Test notes".to_string()),
            ..Default::default()
        };
        assert!(!metadata.is_empty());
    }

    #[test]
    fn test_metadata_with_source_not_empty() {
        let metadata = Metadata {
            source: Some("data.yaml".to_string()),
            ..Default::default()
        };
        assert!(!metadata.is_empty());
    }

    #[test]
    fn test_metadata_with_validation_status_not_empty() {
        let metadata = Metadata {
            validation_status: Some("VALIDATED".to_string()),
            ..Default::default()
        };
        assert!(!metadata.is_empty());
    }

    #[test]
    fn test_metadata_with_last_updated_not_empty() {
        let metadata = Metadata {
            last_updated: Some("2025-11-26".to_string()),
            ..Default::default()
        };
        assert!(!metadata.is_empty());
    }

    #[test]
    fn test_metadata_full() {
        let metadata = Metadata {
            unit: Some("CAD".to_string()),
            notes: Some("Revenue projection".to_string()),
            source: Some("market_research.yaml".to_string()),
            validation_status: Some("PROJECTED".to_string()),
            last_updated: Some("2025-11-26".to_string()),
            better: None,
            format: None,
        };
        assert!(!metadata.is_empty());
        assert_eq!(metadata.unit, Some("CAD".to_string()));
        assert_eq!(metadata.notes, Some("Revenue projection".to_string()));
        assert_eq!(metadata.source, Some("market_research.yaml".to_string()));
        assert_eq!(metadata.validation_status, Some("PROJECTED".to_string()));
        assert_eq!(metadata.last_updated, Some("2025-11-26".to_string()));
    }

    // =========================================================================
    // Variable Tests (v4.0)
    // =========================================================================

    #[test]
    fn test_variable_new_with_value() {
        let var = Variable::new("price".to_string(), Some(100.0), None);
        assert_eq!(var.path, "price");
        assert_eq!(var.value, Some(100.0));
        assert!(var.formula.is_none());
        assert!(var.metadata.is_empty());
    }

    /// A value is shown as its `format:` says (ADR-061), a date by its text,
    /// and a formula with no result, or a variable with no format, has none
    #[test]
    fn a_variable_is_formatted_as_its_format_says() {
        let metadata = |format: &str| Metadata {
            format: Some(format.to_string()),
            ..Default::default()
        };
        let number = Variable::with_metadata("a.n".to_string(), Some(12.5), None, metadata("0.00"));
        assert_eq!(number.formatted().as_deref(), Some("12.50"));
        let mut date = Variable::with_metadata(
            "a.d".to_string(),
            Some(46_000.0),
            None,
            metadata("yyyy-mm-dd"),
        );
        date.is_date = true;
        assert_eq!(date.formatted().as_deref(), Some("2025-12-09"));
        let no_result = Variable::with_metadata(
            "a.f".to_string(),
            None,
            Some("=1+1".to_string()),
            metadata("0.00"),
        );
        assert_eq!(no_result.formatted(), None);
        let no_format = Variable::new("a.p".to_string(), Some(1.0), None);
        assert_eq!(no_format.formatted(), None);
    }

    #[test]
    fn test_variable_new_with_formula() {
        let var = Variable::new(
            "profit".to_string(),
            None,
            Some("=revenue - costs".to_string()),
        );
        assert_eq!(var.path, "profit");
        assert!(var.value.is_none());
        assert_eq!(var.formula, Some("=revenue - costs".to_string()));
        assert!(var.metadata.is_empty());
    }

    #[test]
    fn test_variable_with_metadata() {
        let metadata = Metadata {
            unit: Some("CAD".to_string()),
            notes: Some("Total revenue".to_string()),
            ..Default::default()
        };
        let var = Variable::with_metadata("total".to_string(), Some(1000.0), None, metadata);
        assert_eq!(var.path, "total");
        assert_eq!(var.value, Some(1000.0));
        assert!(!var.metadata.is_empty());
        assert_eq!(var.metadata.unit, Some("CAD".to_string()));
    }

    // =========================================================================
    // Column Tests (v4.0)
    // =========================================================================

    #[test]
    fn test_column_new_no_metadata() {
        let col = Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0]),
        );
        assert_eq!(col.name, "revenue");
        assert_eq!(col.len(), 2);
        assert!(col.metadata.is_empty());
    }

    #[test]
    fn test_column_with_metadata() {
        let metadata = Metadata {
            unit: Some("CAD".to_string()),
            validation_status: Some("VALIDATED".to_string()),
            ..Default::default()
        };
        let col = Column::with_metadata(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
            metadata,
        );
        assert_eq!(col.name, "revenue");
        assert_eq!(col.len(), 3);
        assert!(!col.metadata.is_empty());
        assert_eq!(col.metadata.unit, Some("CAD".to_string()));
        assert_eq!(
            col.metadata.validation_status,
            Some("VALIDATED".to_string())
        );
    }

    #[test]
    fn test_column_value_types_with_metadata() {
        // Number column
        let num_col = Column::with_metadata(
            "amounts".to_string(),
            ColumnValue::Number(vec![1.0, 2.0]),
            Metadata {
                unit: Some("%".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(num_col.values.type_name(), "Number");

        // Text column
        let text_col = Column::with_metadata(
            "labels".to_string(),
            ColumnValue::Text(vec!["A".to_string(), "B".to_string()]),
            Metadata {
                notes: Some("Labels".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(text_col.values.type_name(), "Text");

        // Date column
        let date_col = Column::with_metadata(
            "months".to_string(),
            ColumnValue::Date(vec!["2025-01".to_string()]),
            Metadata {
                unit: Some("month".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(date_col.values.type_name(), "Date");

        // Boolean column
        let bool_col = Column::with_metadata(
            "flags".to_string(),
            ColumnValue::Boolean(vec![true, false]),
            Metadata::default(),
        );
        assert_eq!(bool_col.values.type_name(), "Boolean");
    }

    // =========================================================================
    // Table Tests
    // =========================================================================

    #[test]
    fn test_table_new() {
        let table = Table::new("sales".to_string());
        assert_eq!(table.name, "sales");
        assert!(table.columns.is_empty());
        assert!(table.row_formulas.is_empty());
    }

    #[test]
    fn test_table_add_column() {
        let mut table = Table::new("sales".to_string());
        let col = Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0]),
        );
        table.add_column(col);
        assert_eq!(table.columns.len(), 1);
        assert!(table.columns.contains_key("revenue"));
    }

    #[test]
    fn test_table_column_names_keep_model_order() {
        let mut table = Table::new("t".to_string());
        let number = |name: &str| Column::new(name.to_string(), ColumnValue::Number(vec![1.0]));
        table.add_column(number("year"));
        table.add_row_formula("revenue".to_string(), "=year * 2".to_string());
        table.add_column(number("cost"));
        // The calculator stores a formula's result as a column of the same name;
        // it keeps its place.
        table.add_column(number("revenue"));
        // A column inserted directly, bypassing add_column, comes last.
        table.columns.insert("extra".to_string(), number("extra"));
        let names: Vec<&str> = table
            .column_names()
            .into_iter()
            .map(String::as_str)
            .collect();
        assert_eq!(names, ["year", "revenue", "cost", "extra"]);
    }

    #[test]
    fn test_table_add_row_formula() {
        let mut table = Table::new("sales".to_string());
        table.add_row_formula("profit".to_string(), "=revenue - costs".to_string());
        assert_eq!(table.row_formulas.len(), 1);
        assert_eq!(
            table.row_formulas.get("profit"),
            Some(&"=revenue - costs".to_string())
        );
    }

    #[test]
    fn test_table_row_count_empty() {
        let table = Table::new("empty".to_string());
        assert_eq!(table.row_count(), 0);
    }

    #[test]
    fn test_table_row_count_with_data() {
        let mut table = Table::new("sales".to_string());
        table.add_column(Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
        ));
        assert_eq!(table.row_count(), 3);
    }

    #[test]
    fn test_column_is_empty() {
        let empty_col = Column::new("empty".to_string(), ColumnValue::Number(vec![]));
        assert!(empty_col.is_empty());

        let non_empty_col = Column::new("nums".to_string(), ColumnValue::Number(vec![1.0]));
        assert!(!non_empty_col.is_empty());
    }

    // =========================================================================
    // Include Tests
    // =========================================================================

    #[test]
    fn test_include_new() {
        let include = Include::new("data.yaml".to_string(), "data".to_string());
        assert_eq!(include.file, "data.yaml");
        assert_eq!(include.namespace, "data");
    }

    // =========================================================================
    // Scenario Tests
    // =========================================================================

    #[test]
    fn test_scenario_new() {
        let scenario = Scenario::new();
        assert!(scenario.overrides.is_empty());
    }

    #[test]
    fn test_scenario_default() {
        let scenario = Scenario::default();
        assert!(scenario.overrides.is_empty());
    }

    #[test]
    fn test_scenario_add_override() {
        let mut scenario = Scenario::new();
        scenario.add_override("growth_rate".to_string(), 0.15);
        assert_eq!(scenario.overrides.get("growth_rate"), Some(&0.15));
    }

    // =========================================================================
    // ParsedModel Tests
    // =========================================================================

    #[test]
    fn test_parsed_model_new() {
        let model = ParsedModel::new();
        assert!(model.tables.is_empty());
        assert!(model.scalars.is_empty());
        assert!(model.aggregations.is_empty());
        assert!(model.scenarios.is_empty());
        assert!(model.includes.is_empty());
        assert_eq!(model.resolved_includes.len(), 0);
        assert_eq!(model.documents.len(), 0);
    }

    #[test]
    fn test_parsed_model_default() {
        let model = ParsedModel::default();
        assert!(model.tables.is_empty());
    }

    #[test]
    fn test_parsed_model_add_table() {
        let mut model = ParsedModel::new();
        let table = Table::new("sales".to_string());
        model.add_table(table);
        assert!(model.tables.contains_key("sales"));
    }

    #[test]
    fn test_parsed_model_add_scalar() {
        let mut model = ParsedModel::new();
        let var = Variable::new("profit".to_string(), Some(100.0), None);
        model.add_scalar("profit".to_string(), var);
        assert!(model.scalars.contains_key("profit"));
    }

    #[test]
    fn test_parsed_model_add_aggregation() {
        let mut model = ParsedModel::new();
        model.add_aggregation("total".to_string(), "=SUM(sales.revenue)".to_string());
        assert_eq!(
            model.aggregations.get("total"),
            Some(&"=SUM(sales.revenue)".to_string())
        );
    }

    #[test]
    fn test_parsed_model_add_scenario() {
        let mut model = ParsedModel::new();
        let mut scenario = Scenario::new();
        scenario.add_override("rate".to_string(), 0.10);
        model.add_scenario("optimistic".to_string(), scenario);
        assert!(model.scenarios.contains_key("optimistic"));
    }

    #[test]
    fn test_parsed_model_scenario_names() {
        let mut model = ParsedModel::new();
        for name in ["optimistic", "base", "worst", "growth", "alpha"] {
            model.add_scenario(name.to_string(), Scenario::new());
        }
        assert_eq!(
            model.scenario_names(),
            ["alpha", "base", "growth", "optimistic", "worst"]
        );
    }

    #[test]
    fn test_parsed_model_add_include() {
        let mut model = ParsedModel::new();
        let include = Include::new("external.yaml".to_string(), "ext".to_string());
        model.add_include(include);
        assert_eq!(model.includes.len(), 1);
    }

    #[test]
    fn test_parsed_model_has_unresolved_includes_empty() {
        let model = ParsedModel::new();
        assert!(!model.has_unresolved_includes());
    }

    #[test]
    fn test_parsed_model_has_unresolved_includes_true() {
        let mut model = ParsedModel::new();
        model.add_include(Include::new("external.yaml".to_string(), "ext".to_string()));
        assert!(model.has_unresolved_includes());
    }

    #[test]
    fn test_parsed_model_has_unresolved_includes_resolved() {
        let mut model = ParsedModel::new();
        model.add_include(Include::new("external.yaml".to_string(), "ext".to_string()));

        // Add a resolved include
        let resolved = ResolvedInclude {
            include: Include::new("external.yaml".to_string(), "ext".to_string()),
            resolved_path: std::path::PathBuf::from("/tmp/external.yaml"),
            model: ParsedModel::new(),
        };
        model.resolved_includes.insert("ext".to_string(), resolved);

        assert!(!model.has_unresolved_includes());
    }

    // =========================================================================
    // ColumnValue Tests
    // =========================================================================

    #[test]
    fn test_column_value_equality() {
        let a = ColumnValue::Number(vec![1.0, 2.0]);
        let b = ColumnValue::Number(vec![1.0, 2.0]);
        let c = ColumnValue::Number(vec![1.0, 3.0]);

        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn test_column_value_text_equality() {
        let a = ColumnValue::Text(vec!["a".to_string(), "b".to_string()]);
        let b = ColumnValue::Text(vec!["a".to_string(), "b".to_string()]);
        assert_eq!(a, b);
    }

    #[test]
    fn test_column_value_date_equality() {
        let a = ColumnValue::Date(vec!["2025-01".to_string()]);
        let b = ColumnValue::Date(vec!["2025-01".to_string()]);
        assert_eq!(a, b);
    }

    #[test]
    fn test_column_value_boolean_equality() {
        let a = ColumnValue::Boolean(vec![true, false]);
        let b = ColumnValue::Boolean(vec![true, false]);
        assert_eq!(a, b);
    }

    // =========================================================================
    // resolve_scalar_name Tests
    // =========================================================================

    #[test]
    fn test_resolve_scalar_name_exact_match() {
        let mut model = ParsedModel::new();
        model.add_scalar("rate".into(), Variable::new("rate".into(), Some(0.1), None));
        assert_eq!(model.resolve_scalar_name("rate").unwrap(), "rate");
    }

    #[test]
    fn test_resolve_scalar_name_grouped_suffix() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "assumptions.rate".into(),
            Variable::new("assumptions.rate".into(), Some(0.1), None),
        );
        // Short name resolves to the grouped scalar
        assert_eq!(
            model.resolve_scalar_name("rate").unwrap(),
            "assumptions.rate"
        );
    }

    #[test]
    fn test_resolve_scalar_name_ambiguous() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "assumptions.rate".into(),
            Variable::new("assumptions.rate".into(), Some(0.1), None),
        );
        model.add_scalar(
            "inputs.rate".into(),
            Variable::new("inputs.rate".into(), Some(0.2), None),
        );
        let err = model.resolve_scalar_name("rate").unwrap_err();
        assert!(err.contains("Ambiguous"), "{err}");
        assert!(err.contains("assumptions.rate"), "{err}");
        assert!(err.contains("inputs.rate"), "{err}");
    }

    #[test]
    fn test_resolve_scalar_name_dotted_exact() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "assumptions.rate".into(),
            Variable::new("assumptions.rate".into(), Some(0.1), None),
        );
        // Explicit dotted path resolves exactly
        assert_eq!(
            model.resolve_scalar_name("assumptions.rate").unwrap(),
            "assumptions.rate"
        );
    }

    #[test]
    fn test_resolve_scalar_name_no_match() {
        // An unknown name is an error: a new scalar nobody reads would make the
        // scenario report the base numbers.
        let mut model = ParsedModel::new();
        model.add_scalar(
            "inputs.price".to_string(),
            Variable::new("inputs.price".to_string(), Some(5.0), None),
        );
        let err = model.resolve_scalar_name("prise").unwrap_err();
        assert!(err.contains("Did you mean 'inputs.price'"), "{err}");
        let err = model.resolve_scalar_name("unrelated_name").unwrap_err();
        assert!(!err.contains("Did you mean"), "{err}");
    }

    #[test]
    fn test_closest_scalar_prefers_the_group_written() {
        let mut model = ParsedModel::new();
        for n in ["season.open", "stall.open"] {
            model.add_scalar(n.to_string(), Variable::new(n.to_string(), Some(1.0), None));
        }
        // A tie on the last part goes to the group written, not to the name first in order.
        assert_eq!(model.closest_scalar("stall.opne"), Some("stall.open"));
        let err = model.resolve_scalar_name("stall.opne").unwrap_err();
        assert!(err.contains("Did you mean 'stall.open'"), "{err}");
        // With no group written, the closest full name among the ties still wins.
        assert_eq!(model.closest_scalar("opne"), Some("stall.open"));
        // A group that matches no name falls back to the closest full name.
        assert_eq!(model.closest_scalar("sea.opne"), Some("season.open"));
    }
}
