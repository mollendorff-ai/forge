//! Array parsing utilities for Forge YAML models
//!
//! Handles parsing of typed column arrays (Number, Text, Date, Boolean).

use crate::error::{ForgeError, ForgeResult};
use crate::types::ColumnValue;
use yaml_serde::Value;

/// Parse a YAML array into a typed `ColumnValue`
///
/// # Errors
///
/// Returns an error if the array is empty, holds a list or a mapping, or has
/// invalid values. Values of more than one kind are a `Mixed` column (ADR-095).
pub fn parse_array_value(col_name: &str, seq: &[Value]) -> ForgeResult<ColumnValue> {
    if seq.is_empty() {
        return Err(ForgeError::Parse(format!(
            "Column '{col_name}' cannot be empty"
        )));
    }

    // Values of more than one kind: each cell as its kind (ADR-095)
    if super::mixed_column::is_mixed(seq) {
        return Ok(super::mixed_column::parse(seq));
    }

    // The type comes from the first value that is not empty (null, ADR-059);
    // a column of only empty cells is a column of numbers
    let array_type = seq
        .iter()
        .find(|v| !v.is_null())
        .map_or(Ok("Number"), detect_array_type)?;

    match array_type {
        "Number" => parse_numbers(col_name, seq),
        "Text" => {
            let mut texts = Vec::new();
            for (i, val) in seq.iter().enumerate() {
                match val {
                    Value::String(s) => texts.push(Some(s.clone())),
                    // An empty cell; the schema check allows it only from 5.7.0
                    Value::Null => texts.push(None),
                    _ => {
                        return Err(ForgeError::Parse(format!(
                            "Column '{}' row {}: Expected Text, found {}",
                            col_name,
                            i,
                            type_name(val)
                        )));
                    },
                }
            }
            Ok(texts
                .iter()
                .cloned()
                .collect::<Option<Vec<String>>>()
                .map_or(ColumnValue::TextBlanks(texts), ColumnValue::Text))
        },
        "Date" => {
            let mut dates = Vec::new();
            for (i, val) in seq.iter().enumerate() {
                match val {
                    Value::String(s) => {
                        // Validate date format (YYYY-MM or YYYY-MM-DD)
                        if !is_valid_date_format(s) {
                            return Err(ForgeError::Parse(format!(
                                "Column '{col_name}' row {i}: Invalid date format '{s}' (expected YYYY-MM or YYYY-MM-DD)"
                            )));
                        }
                        dates.push(s.clone());
                    },
                    Value::Null => return Err(empty_outside_numbers(col_name, i, "dates")),
                    _ => {
                        return Err(ForgeError::Parse(format!(
                            "Column '{}' row {}: Expected Date, found {}",
                            col_name,
                            i,
                            type_name(val)
                        )));
                    },
                }
            }
            Ok(ColumnValue::Date(dates))
        },
        // The type is one of the four `detect_array_type` names
        _ => {
            let mut bools = Vec::new();
            for (i, val) in seq.iter().enumerate() {
                match val {
                    Value::Bool(b) => bools.push(Some(*b)),
                    // An empty cell among logical values (5.7.0,
                    // E-IMPORTED-BLANK-BOOLEAN-CELL); the schema check
                    // refuses it in an earlier format
                    Value::Null => bools.push(None),
                    _ => {
                        return Err(ForgeError::Parse(format!(
                            "Column '{}' row {}: Expected Boolean, found {}",
                            col_name,
                            i,
                            type_name(val)
                        )));
                    },
                }
            }
            // With an empty cell, a column of more than one kind, each cell
            // as its kind
            Ok(bools
                .iter()
                .copied()
                .collect::<Option<Vec<bool>>>()
                .map_or_else(|| super::mixed_column::parse(seq), ColumnValue::Boolean))
        },
    }
}

/// A column of numbers; with a null, a column with empty cells (ADR-059)
fn parse_numbers(col_name: &str, seq: &[Value]) -> ForgeResult<ColumnValue> {
    let mut numbers = Vec::new();
    for (i, val) in seq.iter().enumerate() {
        match val {
            // `as_f64` of a YAML number is always there
            Value::Number(n) => numbers.push(Some(n.as_f64().unwrap_or_default())),
            // An empty cell; the schema check allows it only in 5.3.0
            Value::Null => numbers.push(None),
            _ => {
                return Err(ForgeError::Parse(format!(
                    "Column '{}' row {}: Expected Number, found {}",
                    col_name,
                    i,
                    type_name(val)
                )));
            },
        }
    }
    if numbers.iter().any(Option::is_none) {
        Ok(ColumnValue::Blanks(numbers))
    } else {
        Ok(ColumnValue::Number(numbers.into_iter().flatten().collect()))
    }
}

/// An empty cell is allowed only in a column of numbers, of text (ADR-059) or
/// of logical values (5.7.0)
fn empty_outside_numbers(col_name: &str, row: usize, kind: &str) -> ForgeError {
    ForgeError::Parse(format!(
        "Column '{col_name}' row {row}: an empty cell (null) is allowed only in a column of \
         numbers, of text or of logical values, and this is a column of {kind}"
    ))
}

/// Detect the type of a YAML value
///
/// # Errors
///
/// Returns an error if the value is null or an unsupported type (e.g., nested mapping).
pub fn detect_array_type(val: &Value) -> ForgeResult<&'static str> {
    match val {
        Value::Number(_) => Ok("Number"),
        Value::String(s) => {
            // Check if it's a date string
            if is_valid_date_format(s) {
                Ok("Date")
            } else {
                Ok("Text")
            }
        },
        Value::Bool(_) => Ok("Boolean"),
        Value::Null => Err(ForgeError::Parse(
            "Array cannot start with null. First element must be a valid value to determine column type.".to_string()
        )),
        _ => Err(ForgeError::Parse(format!(
            "Unsupported array element type: {}",
            type_name(val)
        ))),
    }
}

/// Check if a string is a valid date format (YYYY-MM or YYYY-MM-DD)
#[must_use]
pub fn is_valid_date_format(s: &str) -> bool {
    // YYYY-MM format
    if s.len() == 7 {
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() == 2 {
            return parts[0].len() == 4
                && parts[0].chars().all(|c| c.is_ascii_digit())
                && parts[1].len() == 2
                && parts[1].chars().all(|c| c.is_ascii_digit());
        }
    }
    // YYYY-MM-DD format
    if s.len() == 10 {
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() == 3 {
            return parts[0].len() == 4
                && parts[0].chars().all(|c| c.is_ascii_digit())
                && parts[1].len() == 2
                && parts[1].chars().all(|c| c.is_ascii_digit())
                && parts[2].len() == 2
                && parts[2].chars().all(|c| c.is_ascii_digit());
        }
    }
    false
}

/// Get the type name of a YAML value for error messages
#[must_use]
pub const fn type_name(val: &Value) -> &'static str {
    match val {
        Value::Null => "Null",
        Value::Bool(_) => "Boolean",
        Value::Number(_) => "Number",
        Value::String(_) => "String",
        Value::Sequence(_) => "Array",
        Value::Mapping(_) => "Mapping",
        Value::Tagged(_) => "Tagged",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CellValue;

    fn column(text: &str) -> ForgeResult<ColumnValue> {
        let seq: Vec<Value> = yaml_serde::from_str(text).unwrap();
        parse_array_value("c", &seq)
    }

    fn refused(text: &str) -> String {
        column(text).err().unwrap().to_string()
    }

    #[test]
    fn a_column_with_empty_cells_is_numbers_and_blanks() {
        assert_eq!(
            column("[1, null, 3]").unwrap(),
            ColumnValue::Blanks(vec![Some(1.0), None, Some(3.0)])
        );
        assert_eq!(
            column("[null, null]").unwrap(),
            ColumnValue::Blanks(vec![None, None])
        );
    }

    /// E-IMPORTED-BLANK-TEXT-CELL: a column of text may hold an empty cell,
    /// the first value that is not one giving the column its type
    #[test]
    fn a_column_of_text_with_empty_cells_is_text_and_blanks() {
        let some = |t: &str| Some(t.to_string());
        assert_eq!(
            column("[a, null, b]").unwrap(),
            ColumnValue::TextBlanks(vec![some("a"), None, some("b")])
        );
        assert_eq!(
            column("[null, a]").unwrap(),
            ColumnValue::TextBlanks(vec![None, some("a")])
        );
        assert_eq!(
            column("[a, '']").unwrap(),
            ColumnValue::Text(vec!["a".to_string(), String::new()])
        );
    }

    #[test]
    fn an_empty_cell_is_refused_in_a_column_of_dates() {
        assert_eq!(
            refused("[\"2026-01-31\", null]"),
            "Parse error: Column 'c' row 1: an empty cell (null) is allowed only in a column \
             of numbers, of text or of logical values, and this is a column of dates"
        );
    }

    /// E-IMPORTED-BLANK-BOOLEAN-CELL: an empty cell among logical values is
    /// a column of more than one kind, each cell as its kind, where it was
    /// refused
    #[test]
    fn an_empty_cell_among_logical_values_is_a_mixed_column() {
        // Found by the review: a list after the empty cell is still refused
        assert_eq!(
            refused("[true, null, [1]]"),
            "Parse error: Column 'c' row 2: Expected Boolean, found Array"
        );
        assert_eq!(
            column("[true, null, false]").unwrap(),
            ColumnValue::Mixed(vec![
                CellValue::Boolean(true),
                CellValue::Empty,
                CellValue::Boolean(false),
            ])
        );
    }

    /// A list in a column of one kind is named by its row; values of more
    /// than one kind are a `Mixed` column (ADR-095)
    #[test]
    fn a_value_of_another_type_is_named_by_its_row() {
        assert_eq!(
            refused("[a, [1]]"),
            "Parse error: Column 'c' row 1: Expected Text, found Array"
        );
        assert_eq!(
            refused("[\"2026-01-31\", {a: 1}]"),
            "Parse error: Column 'c' row 1: Expected Date, found Mapping"
        );
        assert_eq!(
            refused("[true, [1]]"),
            "Parse error: Column 'c' row 1: Expected Boolean, found Array"
        );
        assert_eq!(
            refused("[1, [2]]"),
            "Parse error: Column 'c' row 1: Expected Number, found Array"
        );
        assert_eq!(
            refused("[[1]]"),
            "Parse error: Unsupported array element type: Array"
        );
    }

    #[test]
    fn a_date_that_is_not_a_date_is_refused_in_a_column_of_dates() {
        assert_eq!(
            refused("[\"2026-01-31\", \"2026-1-31\"]"),
            "Parse error: Column 'c' row 1: Invalid date format '2026-1-31' (expected YYYY-MM or YYYY-MM-DD)"
        );
    }

    #[test]
    fn the_first_value_that_is_not_a_date_shape_makes_a_column_of_text() {
        assert_eq!(
            detect_array_type(&Value::Null).unwrap_err().to_string(),
            "Parse error: Array cannot start with null. First element must be a valid value to determine column type."
        );
        assert_eq!(detect_array_type(&Value::Bool(true)).unwrap(), "Boolean");
        assert_eq!(detect_array_type(&Value::from("2026-01")).unwrap(), "Date");
        assert_eq!(detect_array_type(&Value::from("2026-1")).unwrap(), "Text");
    }

    #[test]
    fn a_date_shape_is_checked_part_by_part() {
        for text in [
            "2025/01/15",
            "2025/01",
            "abcd-01",
            "202-001",
            "2025-ab",
            "2025-1x",
            "abcd-01-15",
            "202-01-155",
            "2025-1-155",
            "2025-0a-15",
            "2025-01-1a",
            "2025-01-ab",
            "2025-01-1-",
        ] {
            assert!(!is_valid_date_format(text), "{text}");
        }
    }

    #[test]
    fn every_kind_of_value_has_a_name() {
        let tagged: Value = yaml_serde::from_str("!t 1").unwrap();
        assert_eq!(type_name(&tagged), "Tagged");
        assert_eq!(type_name(&Value::Sequence(vec![])), "Array");
        assert_eq!(
            type_name(&Value::Mapping(yaml_serde::Mapping::new())),
            "Mapping"
        );
        assert_eq!(type_name(&Value::from("a")), "String");
    }

    #[test]
    fn test_parse_number_array() {
        let yaml_seq: Vec<Value> = vec![
            Value::Number(1.into()),
            Value::Number(2.into()),
            Value::Number(3.into()),
        ];
        let result = parse_array_value("test_col", &yaml_seq).unwrap();

        assert_eq!(result, ColumnValue::Number(vec![1.0, 2.0, 3.0]));
    }

    #[test]
    fn test_parse_text_array() {
        let yaml_seq: Vec<Value> = vec![
            Value::String("A".to_string()),
            Value::String("B".to_string()),
            Value::String("C".to_string()),
        ];
        let result = parse_array_value("test_col", &yaml_seq).unwrap();

        assert_eq!(
            result,
            ColumnValue::Text(["A", "B", "C"].map(String::from).to_vec())
        );
    }

    #[test]
    fn test_parse_date_array() {
        let yaml_seq: Vec<Value> = vec![
            Value::String("2025-01".to_string()),
            Value::String("2025-02".to_string()),
            Value::String("2025-03".to_string()),
        ];
        let result = parse_array_value("test_col", &yaml_seq).unwrap();

        assert_eq!(
            result,
            ColumnValue::Date(["2025-01", "2025-02", "2025-03"].map(String::from).to_vec())
        );
    }

    #[test]
    fn test_parse_boolean_array() {
        let yaml_seq: Vec<Value> = vec![Value::Bool(true), Value::Bool(false), Value::Bool(true)];
        let result = parse_array_value("test_col", &yaml_seq).unwrap();

        assert_eq!(result, ColumnValue::Boolean(vec![true, false, true]));
    }

    #[test]
    fn test_empty_array_error() {
        let yaml_seq: Vec<Value> = vec![];
        let result = parse_array_value("test_col", &yaml_seq);

        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("cannot be empty"));
    }

    #[test]
    fn test_invalid_date_format_error() {
        let yaml_seq: Vec<Value> = vec![
            Value::String("2025-01".to_string()),
            Value::String("2025-1".to_string()),
        ];
        let result = parse_array_value("test_col", &yaml_seq);

        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("Invalid date format"));
    }

    #[test]
    fn test_valid_date_formats() {
        assert!(is_valid_date_format("2025-01"));
        assert!(is_valid_date_format("2025-12"));
        assert!(is_valid_date_format("2025-01-15"));
        assert!(is_valid_date_format("2025-12-31"));
        assert!(!is_valid_date_format("2025-1"));
        assert!(!is_valid_date_format("2025-1-1"));
        assert!(!is_valid_date_format("25-01-01"));
        assert!(!is_valid_date_format("not-a-date"));
    }

    #[test]
    fn test_parse_date_format_yyyy_mm_dd() {
        let yaml_seq: Vec<Value> = vec![
            Value::String("2025-01-15".to_string()),
            Value::String("2025-02-20".to_string()),
        ];
        let result = parse_array_value("test_col", &yaml_seq).unwrap();

        assert_eq!(
            result,
            ColumnValue::Date(["2025-01-15", "2025-02-20"].map(String::from).to_vec())
        );
    }

    #[test]
    fn test_type_name_function() {
        assert_eq!(type_name(&Value::Null), "Null");
        assert_eq!(type_name(&Value::Bool(true)), "Boolean");
        assert_eq!(type_name(&Value::Number(1.into())), "Number");
        assert_eq!(type_name(&Value::String("test".to_string())), "String");
        assert_eq!(type_name(&Value::Sequence(vec![])), "Array");
        assert_eq!(
            type_name(&Value::Mapping(yaml_serde::Mapping::new())),
            "Mapping"
        );
    }

    #[test]
    fn test_detect_array_type_unsupported() {
        let val = Value::Sequence(vec![]);
        let result = detect_array_type(&val);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Unsupported"));
    }

    #[test]
    fn test_null_first_element_error() {
        let result = detect_array_type(&Value::Null);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("cannot start with null"));
    }

    mod empty_cells {
        //! An empty cell in a column of numbers (ADR-059): written `null` in model
        //! format 5.3.0, kept by `forge calculate`, shown as null in JSON, exported as
        //! an empty cell and imported back as one. Formats before 5.3.0 refuse it.

        use crate::cli::{calculate_core, import_core};
        use std::path::Path;

        const MODEL: &str = r#"_forge_version: "5.3.0"
months:
  actual: [985, 1032, null, null]
  is_actual: "=ISNUMBER(actual)"
  shown: "=actual"
totals:
  average:
    formula: "=AVERAGE(months.actual)"
  months_closed:
    formula: "=COUNT(months.actual)"
"#;

        fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            path
        }

        #[test]
        fn an_empty_cell_is_skipped_by_aggregates_and_read_as_0_by_formulas() {
            let dir = tempfile::tempdir().unwrap();
            let result = calculate_core(&write(dir.path(), "m.yaml", MODEL), true, None).unwrap();
            // (985 + 1032) / 2, of the two months that have one
            assert_eq!(result.scalars["totals.average"], Some(1008.5));
            assert_eq!(result.scalars["totals.months_closed"], Some(2.0));
            let column = |name: &str| -> Vec<serde_json::Value> {
                result.tables["months"].values[name]
                    .iter()
                    .map(|v| serde_json::to_value(v).unwrap())
                    .collect()
            };
            // JSON shows the empty cell as null; a formula that reads it gives 0
            assert_eq!(column("actual")[2], serde_json::Value::Null);
            assert_eq!(column("shown")[2], serde_json::json!(0.0));
            assert_eq!(column("is_actual")[2], serde_json::json!(false));
        }

        #[test]
        fn forge_calculate_keeps_the_empty_cells_it_writes_back() {
            let dir = tempfile::tempdir().unwrap();
            let path = write(dir.path(), "m.yaml", MODEL);
            calculate_core(&path, false, None).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains("actual: [985, 1032, null, null]"), "{text}");
            assert!(text.contains("value: 1008.5"), "{text}");
        }

        #[test]
        fn an_earlier_format_says_which_one_has_the_empty_cell() {
            let dir = tempfile::tempdir().unwrap();
            for version in ["5.1.0", "5.2.0"] {
                let text = MODEL.replace("5.3.0", version);
                let err = calculate_core(&write(dir.path(), "m.yaml", &text), true, None)
                    .unwrap_err()
                    .to_string();
                assert!(err.contains("'months.actual' row 3 is empty"), "{err}");
                assert!(err.contains("5.3.0"), "{err}");
            }
        }

        #[test]
        fn an_empty_cell_among_text_is_in_5_7_0() {
            let dir = tempfile::tempdir().unwrap();
            let text = "_forge_version: \"5.3.0\"\nt:\n  name: [\"a\", null]\n";
            let err = calculate_core(&write(dir.path(), "m.yaml", text), true, None)
                .unwrap_err()
                .to_string();
            // The schema check says so before the parser does
            assert!(
                err.contains("'t.name' row 2 is empty (null), and an empty cell among text is in model format 5.7.0"),
                "{err}"
            );
            let text = text.replace("5.3.0", "5.7.0");
            let result = calculate_core(&write(dir.path(), "m.yaml", &text), true, None).unwrap();
            assert_eq!(
                result.tables["t"].values["name"],
                [serde_json::json!("a"), serde_json::Value::Null]
            );
        }

        #[test]
        fn export_leaves_the_cell_empty_and_import_reads_it_back() {
            use calamine::{open_workbook, Data, Reader, Xlsx};
            let dir = tempfile::tempdir().unwrap();
            let model = write(dir.path(), "m.yaml", MODEL);
            let xlsx = dir.path().join("m.xlsx");
            crate::cli::console::capture(|c| crate::cli::export(c, &model, &xlsx, false))
                .0
                .unwrap();
            let mut book: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let sheet = book.worksheet_range("months").unwrap();
            assert_eq!(sheet.get((1, 0)), Some(&Data::Float(985.0)));
            assert_eq!(
                sheet.get((3, 0)).cloned().unwrap_or(Data::Empty),
                Data::Empty
            );

            let back = dir.path().join("back.yaml");
            import_core(&xlsx, &back, false, false).unwrap();
            let result = calculate_core(&back, true, None).unwrap();
            assert_eq!(result.scalars["totals.average"], Some(1008.5));
            let actual = &result.tables["months"].values["actual"];
            assert_eq!(
                serde_json::to_value(&actual[3]).unwrap(),
                serde_json::Value::Null
            );
        }
    }

    mod blind_empty_text_cells {
        //! Blind cases of E-IMPORTED-BLANK-TEXT-CELL, written by a fresh agent
        //! (Sonnet 5.5, 2026-12-13) from the roadmap item and Excel's pages
        //! alone, as it wrote them: a column of text with an empty cell (null,
        //! 5.7.0), each formula's figure from Excel's documentation, by hand.
        //! Its placeholder c35 is left out, as it said.

        use crate::cli::calculate_core;

        fn calculated(model: &str) -> crate::cli::commands::results::CalculationResult {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, model).unwrap();
            calculate_core(&path, true, None).unwrap()
        }

        fn column(model: &str, name: &str) -> Vec<f64> {
            calculated(model).tables["t"].values[name]
                .iter()
                .map(|v| v.as_f64().unwrap_or(f64::NAN))
                .collect()
        }

        #[test]
        fn each_scalar_case_gives_excels_figure() {
            let cases: [(&str, &str, f64); 48] = [
            // Excel COUNTA: counts non-empty cells, an empty cell is skipped
            ("c01", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTA(t.name)\"", 2.0),
            // Excel COUNTBLANK counts empty cells
            ("c02", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTBLANK(t.name)\"", 1.0),
            // ROWS counts rows of the range, empty or not
            ("c03", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=ROWS(t.name)\"", 3.0),
            // Excel ISBLANK of a reference to an empty cell is TRUE
            ("c04", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISBLANK(INDEX(t.name, 2)), 1, 0)\"", 1.0),
            // ISBLANK of a cell holding text is FALSE
            ("c05", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISBLANK(INDEX(t.name, 1)), 1, 0)\"", 0.0),
            // Excel COUNTIF criterion "<>" counts non-empty cells
            ("c06", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"<>\\\")\"", 2.0),
            // Excel COUNTIF criterion "" counts empty cells
            ("c07", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"\\\")\"", 1.0),
            // Excel COUNTIF criterion "=" counts empty cells only
            ("c08", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"=\\\")\"", 1.0),
            // Excel wildcard * matches any text, an empty cell is not text so not matched
            ("c09", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"*\\\")\"", 2.0),
            // ? matches exactly one character: a and b; empty cell has none
            ("c10", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"?\\\")\"", 2.0),
            // a and ab start with a; the empty cell does not match
            ("c11", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, ab, b]\n  n: [1, 2, 3, 4]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"a*\\\")\"", 2.0),
            // Empty first cell is skipped by COUNTA
            ("c12", "_forge_version: \"5.7.0\"\nt:\n  name: [null, a, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTA(t.name)\"", 2.0),
            // ISBLANK on the empty first cell is TRUE
            ("c13", "_forge_version: \"5.7.0\"\nt:\n  name: [null, a, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISBLANK(INDEX(t.name, 1)), 1, 0)\"", 1.0),
            // ISBLANK on the empty last cell is TRUE
            ("c14", "_forge_version: \"5.7.0\"\nt:\n  name: [a, b, null]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISBLANK(INDEX(t.name, 3)), 1, 0)\"", 1.0),
            // Only one non-empty cell
            ("c15", "_forge_version: \"5.7.0\"\nt:\n  name: [null, null, a, null]\n  n: [1, 2, 3, 4]\ns:\n  x:\n    formula: \"=COUNTA(t.name)\"", 1.0),
            // Three empty cells of four
            ("c16", "_forge_version: \"5.7.0\"\nt:\n  name: [null, null, a, null]\n  n: [1, 2, 3, 4]\ns:\n  x:\n    formula: \"=COUNTBLANK(t.name)\"", 3.0),
            // A cell holding the text "" is not blank for ISBLANK (only a truly empty cell is)
            ("c17", "_forge_version: \"5.7.0\"\nt:\n  name: [\"\", null, x]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISBLANK(INDEX(t.name, 1)), 1, 0)\"", 0.0),
            // Excel COUNTBLANK counts both empty cells and cells with "" (documentation: cells with formulas returning "" are counted)
            ("c18", "_forge_version: \"5.7.0\"\nt:\n  name: [\"\", null, x]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTBLANK(t.name)\"", 2.0),
            // COUNTA counts the "" text cell and x, skips the empty cell (unsure on "" handling, see note)
            ("c19", "_forge_version: \"5.7.0\"\nt:\n  name: [\"\", null, x]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTA(t.name)\"", 2.0),
            // COUNTIF "" matches both the empty cell and the zero-length text
            ("c20", "_forge_version: \"5.7.0\"\nt:\n  name: [\"\", null, x]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"\\\")\"", 2.0),
            // A space is text, not blank; only the empty cell counts
            ("c21", "_forge_version: \"5.7.0\"\nt:\n  name: [\" \", null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTBLANK(t.name)\"", 1.0),
            // " " is not matched by the empty criterion
            ("c22", "_forge_version: \"5.7.0\"\nt:\n  name: [\" \", null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIF(t.name, \\\"\\\")\"", 1.0),
            // LEN of an empty cell is 0
            ("c23", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=LEN(INDEX(t.name, 2))\"", 0.0),
            // Empty cell in & is "" so the result is "xy"
            ("c24", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=LEN(INDEX(t.name, 2) & \\\"xy\\\")\"", 2.0),
            // ISTEXT of an empty cell is FALSE
            ("c25", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISTEXT(INDEX(t.name, 2)), 1, 0)\"", 0.0),
            // ISNUMBER of an empty cell is FALSE
            ("c26", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(ISNUMBER(INDEX(t.name, 2)), 1, 0)\"", 0.0),
            // Excel: an empty cell = "" is TRUE
            ("c27", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(INDEX(t.name, 2) = \\\"\\\", 1, 0)\"", 1.0),
            // Excel: an empty cell = 0 is TRUE
            ("c28", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(INDEX(t.name, 2) = 0, 1, 0)\"", 1.0),
            // Text "a" = 0 is FALSE in Excel (different types)
            ("c29", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IF(INDEX(t.name, 1) = 0, 1, 0)\"", 0.0),
            // MATCH exact; the empty cell still occupies position 2
            ("c30", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=MATCH(\\\"b\\\", t.name, 0)\"", 3.0),
            // Excel MATCH("", range, 0) does not find truly empty cells (#N/A) (unsure, see note)
            ("c31", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=IFERROR(MATCH(\\\"\\\", t.name, 0), -1)\"", -1.0),
            // XLOOKUP exact match of text past the empty cell returns same-position n
            ("c32", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [10, 20, 30]\ns:\n  x:\n    formula: \"=IFERROR(XLOOKUP(\\\"b\\\", t.name, t.n), -1)\"", 30.0),
            // XLOOKUP of "" does not match a truly empty cell (unsure, see note)
            ("c33", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [10, 20, 30]\ns:\n  x:\n    formula: \"=IFERROR(XLOOKUP(\\\"\\\", t.name, t.n), -1)\"", -1.0),
            // CONCAT skips empty cells, result "ab"
            ("c37", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=LEN(CONCAT(t.name))\"", 2.0),
            // ignore_empty TRUE: "a,b"
            ("c38", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=LEN(TEXTJOIN(\\\",\\\", TRUE, t.name))\"", 3.0),
            // ignore_empty FALSE: "a,,b"
            ("c39", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=LEN(TEXTJOIN(\\\",\\\", FALSE, t.name))\"", 4.0),
            // 1+3
            ("c40", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, a]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUMIF(t.name, \\\"a\\\", t.n)\"", 4.0),
            // Blank criterion matches the empty cell, sums n of row 2
            ("c41", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUMIF(t.name, \\\"\\\", t.n)\"", 2.0),
            // Non-empty rows 1 and 3: 1+3
            ("c42", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUMIF(t.name, \\\"<>\\\", t.n)\"", 4.0),
            // (1+3)/2
            ("c43", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=AVERAGEIF(t.name, \\\"<>\\\", t.n)\"", 2.0),
            // Only row 2 matches, n=2
            ("c44", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=AVERAGEIF(t.name, \\\"\\\", t.n)\"", 2.0),
            // Rows 2 and 3 are blank and n>1
            ("c45", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, null]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIFS(t.name, \\\"\\\", t.n, \\\">1\\\")\"", 2.0),
            // Rows 1 and 3
            ("c46", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=COUNTIFS(t.name, \\\"<>\\\", t.n, \\\">=1\\\")\"", 2.0),
            // Text and empty cells in a range are ignored; no numbers so SUM and MAX are 0
            ("c47", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUM(t.name) + MAX(t.name)\"", 0.0),
            // Empty cell = "" TRUE only at row 2, n=2
            ("c48", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUMPRODUCT(--(t.name = \\\"\\\"), t.n)\"", 2.0),
            // Rows 1 and 3
            ("c49", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUMPRODUCT(--(t.name <> \\\"\\\"))\"", 2.0),
            // 2+0+1
            ("c50", "_forge_version: \"5.7.0\"\nt:\n  name: [ab, null, c]\n  n: [1, 2, 3]\ns:\n  x:\n    formula: \"=SUMPRODUCT(LEN(t.name))\"", 3.0),
            // UNIQUE keeps a, the empty cell (returned as 0 in the array), b; COUNTA of 3 elements (unsure, see note)
            ("c51", "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, a, b]\n  n: [1, 2, 3, 4]\ns:\n  x:\n    formula: \"=COUNTA(UNIQUE(t.name))\"", 3.0),
            ];
            let wrong: Vec<String> = cases
                .iter()
                .filter_map(|(id, model, expected)| {
                    mismatch(id, calculated(model).scalars["s.x"], *expected)
                })
                .collect();
            assert_eq!(wrong, Vec::<String>::new());
        }

        /// A case whose figure is not Excel's, said with its id
        fn mismatch(id: &str, got: Option<f64>, expected: f64) -> Option<String> {
            (got != Some(expected)).then(|| format!("{id}: {got:?}, Excel {expected}"))
        }

        #[test]
        fn a_case_that_differs_is_named() {
            assert_eq!(mismatch("c0", Some(1.0), 1.0), None);
            assert_eq!(
                mismatch("c0", Some(2.0), 3.0).as_deref(),
                Some("c0: Some(2.0), Excel 3")
            );
        }

        /// c34 and c36: row formulas that read the empty cell
        #[test]
        fn row_formulas_read_the_empty_cell_as_excel_does() {
            // LEN of empty cell is 0
            let c34 = "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\n  f: \"=name & \\\"x\\\"\"\n  g: \"=LEN(name)\"\n  h: \"=IF(name = \\\"\\\", 1, 0)\"\n  i: \"=IF(ISBLANK(name), 1, 0)\"\n  j: \"=IF(name = 0, 1, 0)\"";
            assert_eq!(column(c34, "g"), [1.0, 0.0, 1.0]);
            // Empty cell & "x" is "x" (len 1); empty = "" TRUE; ISBLANK TRUE;
            // empty = 0 TRUE, text "a" = 0 FALSE
            let c36 = "_forge_version: \"5.7.0\"\nt:\n  name: [a, null, b]\n  n: [1, 2, 3]\n  f: \"=LEN(name & \\\"x\\\")\"\n  h: \"=IF(name = \\\"\\\", 1, 0)\"\n  i: \"=IF(ISBLANK(name), 1, 0)\"\n  j: \"=IF(name = 0, 1, 0)\"";
            assert_eq!(column(c36, "f"), [2.0, 1.0, 2.0]);
            assert_eq!(column(c36, "h"), [0.0, 1.0, 0.0]);
            assert_eq!(column(c36, "i"), [0.0, 1.0, 0.0]);
            assert_eq!(column(c36, "j"), [0.0, 1.0, 0.0]);
        }
    }

    mod blind_empty_logical_cell {
        //! Blind cases of E-IMPORTED-BLANK-BOOLEAN-CELL (docs/SESSIONS.md),
        //! written by a fresh agent (Sonnet 5.5, 2026-12-16) from the roadmap
        //! item and ADR-095 alone, as it wrote them (B1 to B8): each figure
        //! from Excel's pages (ISBLANK, COUNTA, COUNTBLANK, COUNTIF, COUNT,
        //! AND, OR, SUMIF, ISLOGICAL) for a range TRUE, (empty), FALSE.

        const BASE: &str = "t:\n  ok: [true, null, false]\n  v: [10, 20, 30]\n";

        /// The scalar `r` of the model `table` with `r: {formula}`, 5.7.0
        fn r(table: &str, formula: &str) -> Option<f64> {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            let formula = formula.replace('"', "\\\"");
            std::fs::write(
                &path,
                format!("_forge_version: \"5.7.0\"\n{table}r: {{formula: \"{formula}\"}}\n"),
            )
            .unwrap();
            crate::cli::calculate_core(&path, true, None)
                .unwrap()
                .scalars["r"]
        }

        #[test]
        fn each_case_gives_excels_figure() {
            let cases = [
                // B1: ISBLANK is TRUE for an empty cell
                (BASE, "=IF(ISBLANK(INDEX(t.ok, 2)), 1, 0)", 1.0),
                // B2: COUNTA counts TRUE and FALSE; COUNTBLANK the empty one
                (BASE, "=COUNTA(t.ok)", 2.0),
                (BASE, "=COUNTBLANK(t.ok)", 1.0),
                // B3: only row 3 is FALSE; an empty cell matches neither
                (BASE, "=COUNTIF(t.ok, FALSE)", 1.0),
                (BASE, "=COUNTIF(t.ok, TRUE)", 1.0),
                // B4: COUNT leaves logical values and empty cells out; ROWS 3
                (BASE, "=COUNT(t.ok)", 0.0),
                (BASE, "=ROWS(t.ok)", 3.0),
                // B5: only row 3 matches FALSE, v = 30
                (BASE, "=SUMIF(t.ok, FALSE, t.v)", 30.0),
                // B6: null at the start and the end; AND ignores empty cells
                ("t:\n  ok: [null, true, null]\n", "=COUNTA(t.ok)", 1.0),
                ("t:\n  ok: [null, true, null]\n", "=COUNTBLANK(t.ok)", 2.0),
                (
                    "t:\n  ok: [null, true, null]\n",
                    "=COUNTIF(t.ok, FALSE)",
                    0.0,
                ),
                (
                    "t:\n  ok: [null, true, null]\n",
                    "=IF(AND(t.ok), 1, 0)",
                    1.0,
                ),
                // B7: AND(TRUE, FALSE) FALSE, OR TRUE, empty cells ignored
                (BASE, "=IF(AND(t.ok), 1, 0)", 0.0),
                (BASE, "=IF(OR(t.ok), 1, 0)", 1.0),
                // B7b
                (
                    "t:\n  ok: [true, null, true]\n",
                    "=IF(AND(t.ok), 1, 0)",
                    1.0,
                ),
                (
                    "t:\n  ok: [true, null, true]\n",
                    "=COUNTIF(t.ok, FALSE)",
                    0.0,
                ),
                // B8: ISLOGICAL is TRUE only for a logical value
                (
                    "t:\n  ok: [null, null, true]\n",
                    "=IF(ISLOGICAL(INDEX(t.ok, 1)), 1, 0)",
                    0.0,
                ),
                (
                    "t:\n  ok: [null, null, true]\n",
                    "=IF(ISLOGICAL(INDEX(t.ok, 3)), 1, 0)",
                    1.0,
                ),
                ("t:\n  ok: [null, null, true]\n", "=COUNTA(t.ok)", 1.0),
            ];
            let failed: Vec<String> = cases
                .iter()
                .filter_map(|(table, formula, expected)| {
                    let got = r(table, formula);
                    (got != Some(*expected))
                        .then(|| format!("{table}{formula}: {got:?}, Excel {expected}"))
                })
                .collect();
            assert!(failed.is_empty(), "{failed:#?}");
        }
    }
}
