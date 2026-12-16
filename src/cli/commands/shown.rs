//! How a result's values are shown: a number for display, a column's values
//! as plain JSON and on the terminal, and as its `format:` shows them
//! (ADR-061).

use crate::core::precision::to_15_digits;
use crate::types::{CellValue, ColumnValue};

/// Format a number for display, removing unnecessary decimal places
#[must_use]
pub fn format_number(n: f64) -> String {
    // Round to 6 decimal places for display (sufficient for most financial calculations)
    let rounded = (n * 1e6).round() / 1e6;
    // Format with up to 6 decimal places, removing trailing zeros
    format!("{rounded:.6}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

/// A column's values as plain JSON (numbers, strings, booleans), for the MCP
/// and JSON results. A number that is not finite becomes null.
pub(super) fn column_json_values(values: &ColumnValue) -> Vec<serde_json::Value> {
    match values {
        ColumnValue::Number(v) => v
            .iter()
            .map(|n| serde_json::json!(to_15_digits(*n)))
            .collect(),
        ColumnValue::Text(v) | ColumnValue::Date(v) => {
            v.iter().map(|t| serde_json::json!(t)).collect()
        },
        // An empty cell is null (ADR-059)
        ColumnValue::TextBlanks(v) => v.iter().map(|t| serde_json::json!(t)).collect(),
        ColumnValue::Boolean(v) => v.iter().map(|b| serde_json::json!(b)).collect(),
        ColumnValue::Mixed(cells) => cells
            .iter()
            .map(|cell| match cell {
                CellValue::Number(n) => serde_json::json!(to_15_digits(*n)),
                CellValue::Text(t) => serde_json::json!(t),
                CellValue::Boolean(b) => serde_json::json!(b),
                // An empty cell is null (ADR-059)
                CellValue::Empty => serde_json::Value::Null,
            })
            .collect(),
        // An empty cell is null (ADR-059)
        ColumnValue::Blanks(v) => v
            .iter()
            .map(|n| {
                n.map_or(serde_json::Value::Null, |n| {
                    serde_json::json!(to_15_digits(n))
                })
            })
            .collect(),
    }
}

/// A column's values as its `format:` shows them (ADR-061); an empty cell
/// is "".
#[must_use]
pub fn formatted_column(values: &ColumnValue, format: &str) -> Vec<String> {
    use crate::core::array_calculator::evaluator::{text::number_format::format_value, Value};
    let show = |value: Value| format_value(&value, format).unwrap_or_default();
    match values {
        ColumnValue::Number(v) => v.iter().map(|n| show(Value::Number(*n))).collect(),
        ColumnValue::Blanks(v) => v
            .iter()
            .map(|n| n.map_or_else(String::new, |n| show(Value::Number(n))))
            .collect(),
        ColumnValue::Text(v) | ColumnValue::Date(v) => {
            v.iter().map(|t| show(Value::Text(t.clone()))).collect()
        },
        ColumnValue::TextBlanks(v) => v
            .iter()
            .map(|t| t.clone().map_or_else(String::new, |t| show(Value::Text(t))))
            .collect(),
        ColumnValue::Boolean(v) => v.iter().map(|b| show(Value::Boolean(*b))).collect(),
        ColumnValue::Mixed(cells) => cells
            .iter()
            .map(|cell| match cell {
                CellValue::Empty => String::new(),
                cell => show(Value::from(cell)),
            })
            .collect(),
    }
}

/// A number as a `format:` shows it (ADR-061), or `None` when the format
/// cannot show it. Only how it is printed changes, never the value.
#[must_use]
pub fn number_shown_by(value: f64, format: &str) -> Option<String> {
    use crate::core::array_calculator::evaluator::{text::number_format::format_value, Value};
    format_value(&Value::Number(value), format).ok()
}

/// The `format:` of each scalar of a model that has one (ADR-061).
#[must_use]
pub fn scalar_formats(
    model: &crate::types::ParsedModel,
) -> std::collections::BTreeMap<String, String> {
    model
        .scalars
        .iter()
        .filter_map(|(name, v)| Some((name.clone(), v.metadata.format.clone()?)))
        .collect()
}

/// A column's values for the terminal, as [`calculate_core`] gives them
/// (already to 15 significant digits): `[1, 2, 3]`, texts and dates quoted,
/// booleans as `TRUE`, an empty cell as `null`. Long columns are not cut,
/// because the values are what a reader (or an agent) needs.
pub(super) fn format_column_values(values: &[serde_json::Value]) -> String {
    let items: Vec<String> = values
        .iter()
        .map(|value| match value {
            serde_json::Value::String(t) => format!("{t:?}"),
            serde_json::Value::Bool(b) => b.to_string().to_uppercase(),
            other => other
                .as_f64()
                .map_or_else(|| "null".to_string(), |n| n.to_string()),
        })
        .collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_column_values_prints_every_value() {
        let long = ColumnValue::Number((1..=60).map(f64::from).collect());
        let printed = format_column_values(&column_json_values(&long));
        assert!(printed.starts_with("[1, 2, "), "{printed}");
        assert!(printed.ends_with(", 59, 60]"), "{printed}");
        assert_eq!(
            format_column_values(&column_json_values(&ColumnValue::Text(vec![
                "a".into(),
                "b".into()
            ]))),
            "[\"a\", \"b\"]"
        );
        assert_eq!(
            format_column_values(&column_json_values(&ColumnValue::Boolean(vec![
                true, false
            ]))),
            "[TRUE, FALSE]"
        );
    }

    #[test]
    fn columns_are_listed_as_each_kind_writes_its_values() {
        let text = |v: &[&str]| v.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(
            format_column_values(&column_json_values(&ColumnValue::Text(text(&["a", "b"])))),
            "[\"a\", \"b\"]"
        );
        assert_eq!(
            format_column_values(&column_json_values(&ColumnValue::Date(text(&[
                "2026-01-31"
            ])))),
            "[\"2026-01-31\"]"
        );
        assert_eq!(
            format_column_values(&column_json_values(&ColumnValue::Boolean(vec![
                true, false
            ]))),
            "[TRUE, FALSE]"
        );
    }

    #[test]
    fn an_empty_cell_shows_as_blank_null_or_nothing() {
        let column = ColumnValue::Blanks(vec![Some(1.5), None]);
        assert_eq!(
            format_column_values(&column_json_values(&column)),
            "[1.5, null]"
        );
        assert_eq!(formatted_column(&column, "0.00"), ["1.50", ""]);
        assert_eq!(
            column_json_values(&column),
            [serde_json::json!(1.5), serde_json::Value::Null]
        );
        // and among text (E-IMPORTED-BLANK-TEXT-CELL)
        let column = ColumnValue::TextBlanks(vec![Some("a".to_string()), None]);
        assert_eq!(
            format_column_values(&column_json_values(&column)),
            "[\"a\", null]"
        );
        assert_eq!(formatted_column(&column, "@"), ["a", ""]);
        assert_eq!(
            column_json_values(&column),
            [serde_json::json!("a"), serde_json::Value::Null]
        );
    }

    /// A formula column of text, numbers and logical values: each row as
    /// its kind writes it (E-MIXED-FORMULA-COLUMN)
    #[test]
    fn a_column_of_more_than_one_kind_shows_each_row_as_it_is() {
        let column = ColumnValue::Mixed(vec![
            CellValue::Text("big".to_string()),
            CellValue::Number(0.1 + 0.2),
            CellValue::Boolean(true),
        ]);
        assert_eq!(
            column_json_values(&column),
            [
                serde_json::json!("big"),
                serde_json::json!(0.3),
                serde_json::json!(true)
            ]
        );
        assert_eq!(
            format_column_values(&column_json_values(&column)),
            "[\"big\", 0.3, TRUE]"
        );
        assert_eq!(formatted_column(&column, "0.00"), ["big", "0.30", "TRUE"]);
        // An empty cell of data (ADR-095): null, and nothing under a format
        let column = ColumnValue::Mixed(vec![CellValue::Empty, CellValue::Number(1.0)]);
        assert_eq!(
            column_json_values(&column),
            [serde_json::Value::Null, serde_json::json!(1.0)]
        );
        assert_eq!(formatted_column(&column, "0.0"), ["", "1.0"]);
    }

    #[test]
    fn booleans_are_shown_by_a_format_as_they_are() {
        let column = ColumnValue::Boolean(vec![true, false]);
        assert_eq!(formatted_column(&column, "General"), ["TRUE", "FALSE"]);
    }
}
