//! A row formula's results as one column (E-MIXED-FORMULA-COLUMN).
//!
//! Each row keeps the kind of value its formula gave, as a cell does in
//! Excel: `=IF(n > 3, "big", n)` gives text in some rows and numbers in the
//! others, and the numbers stay numbers, so `COUNT`, `MATCH` and `ISNUMBER`
//! find them. A column of one kind is `Number`, `Text` or `Boolean`, as
//! before; a column of more than one is `Mixed`. A formula never gives an
//! empty cell: the empty cell it reads gives 0 (ADR-059).

use super::errors::not_a_number;
use super::evaluator::Value;
use crate::types::{CellValue, ColumnValue};

/// One row's result as a cell: a number, text or a logical value, the empty
/// cell a formula reads as 0, and a one-element array as its element. `None`
/// for a result that is not one value.
fn cell_of(value: &Value) -> Option<CellValue> {
    match value {
        Value::Text(text) => Some(CellValue::Text(text.clone())),
        Value::Boolean(b) => Some(CellValue::Boolean(*b)),
        Value::Array(items) if items.len() == 1 => cell_of(&items[0]),
        other => other.as_cell_number().map(CellValue::Number),
    }
}

/// The column of a row formula's results, one a row; the message of the first
/// row whose result is not one value
pub(super) fn column_from(values: &[Value]) -> Result<ColumnValue, String> {
    values
        .iter()
        .enumerate()
        .map(|(row, value)| cell_of(value).ok_or_else(|| not_a_number(row + 1, value)))
        .collect::<Result<Vec<CellValue>, String>>()
        .map(ColumnValue::from_cells)
}

#[cfg(test)]
mod tests {
    //! Expected figures are Excel's by its rules (a reference to an empty
    //! cell gives 0, ADR-059; a cell keeps the kind of value its formula gave;
    //! only the numbers of a range are counted), and Gnumeric 1.12 gives each
    //! of them on the same workbook, recalculated with `ssconvert --recalc`
    //! (2026-12-09): n is 4, an empty cell, 1, 2, and m is
    //! `=IF(n > 3, "big", n)`, so big, 0, 1, 2. `LibreOffice` 26.2 agrees but
    //! where it counts TRUE as 1.

    use super::column_from;
    use crate::core::array_calculator::evaluator::Value;
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{CellValue, ColumnValue, ParsedModel};
    use std::sync::Arc;

    #[test]
    fn a_column_of_one_kind_stays_that_kind_and_of_more_is_mixed() {
        let n = Value::Number;
        let t = |s: &str| Value::Text(s.to_string());
        assert_eq!(
            column_from(&[t("a"), t("b")]),
            Ok(ColumnValue::Text(vec!["a".to_string(), "b".to_string()]))
        );
        assert_eq!(
            column_from(&[Value::Boolean(true), Value::Boolean(false)]),
            Ok(ColumnValue::Boolean(vec![true, false]))
        );
        // An empty cell read gives 0; a one-value array is its value
        assert_eq!(
            column_from(&[n(1.0), Value::Null, Value::Array(Arc::new(vec![n(3.0)]))]),
            Ok(ColumnValue::Number(vec![1.0, 0.0, 3.0]))
        );
        assert_eq!(
            column_from(&[t("a"), n(1.0), Value::Boolean(true)]),
            Ok(ColumnValue::Mixed(vec![
                CellValue::Text("a".to_string()),
                CellValue::Number(1.0),
                CellValue::Boolean(true),
            ]))
        );
        assert_eq!(column_from(&[]), Ok(ColumnValue::Number(Vec::new())));
        assert_eq!(
            column_from(&[n(1.0), Value::Array(Arc::new(vec![n(1.0), n(2.0)]))]),
            Err(
                "row 2: the result has 2 values, and a row formula gives one value a row. \
                 Aggregate it with a function such as SUM or INDEX"
                    .to_string()
            )
        );
        let lambda = Value::Lambda {
            params: Vec::new(),
            body: Box::new(crate::core::array_calculator::parser::Expr::Number(1.0)),
        };
        assert_eq!(
            column_from(&[lambda]),
            Err("row 1: result is not a number".to_string())
        );
    }

    /// The model of n 4, an empty cell, 1, 2, the formula column `column`
    /// and the scalars `scalars` (`name: formula`), calculated
    fn calculated(column: &str, scalars: &[(&str, &str)]) -> Option<ParsedModel> {
        let lines = scalars
            .iter()
            .map(|(name, formula)| format!("  {name}: {{formula: '{formula}'}}\n"))
            .collect::<Vec<String>>()
            .concat();
        let text =
            format!("_forge_version: \"5.3.0\"\nd:\n  n: [4, null, 1, 2]\n  {column}\ns:\n{lines}");
        crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
            .ok()
            .and_then(|model| ArrayCalculator::new(model).calculate_all().ok())
    }

    fn scalar(model: Option<&ParsedModel>, name: &str) -> Option<f64> {
        model
            .and_then(|model| model.scalars.get(name))
            .and_then(|scalar| scalar.value)
    }

    #[test]
    fn a_text_first_row_keeps_the_other_rows_numbers_as_numbers() {
        let model = calculated(
            r#"m: '=IF(n > 3, "big", n)'"#,
            &[
                ("isnum", "=ISNUMBER(INDEX(d.m, 3))"),
                ("isnum_empty", "=ISNUMBER(INDEX(d.m, 2))"),
                ("zero", "=INDEX(d.m, 2) = 0"),
                ("istext", "=ISTEXT(INDEX(d.m, 1))"),
                ("match1", "=IFERROR(MATCH(1, d.m, 0), -1)"),
                ("match2", "=IFERROR(MATCH(2, d.m, 0), -1)"),
                ("count", "=COUNT(d.m)"),
                ("counta", "=COUNTA(d.m)"),
                ("total", "=SUM(d.m)"),
                ("product_sum", "=SUMPRODUCT(d.m)"),
                ("average", "=AVERAGE(d.m)"),
                ("least", "=MIN(d.m)"),
                ("blank", "=COUNTBLANK(d.m)"),
            ],
        );
        let s = |name: &str| scalar(model.as_ref(), &format!("s.{name}"));
        // INDEX(d.m, 3) is the 1 of n, a number: TRUE
        assert_eq!(s("isnum"), Some(1.0));
        // the empty cell of n gives 0, a number (ADR-059)
        assert_eq!(s("isnum_empty"), Some(1.0));
        assert_eq!(s("zero"), Some(1.0));
        assert_eq!(s("istext"), Some(1.0));
        // big, 0, 1, 2: 1 is third, 2 fourth (-1 for #N/A, so a refusal
        // does not stop the other figures)
        assert_eq!(s("match1"), Some(3.0));
        assert_eq!(s("match2"), Some(4.0));
        // the numbers 0, 1, 2: three, their sum 3, their mean 1, least 0
        assert_eq!(s("count"), Some(3.0));
        assert_eq!(s("counta"), Some(4.0));
        assert_eq!(s("total"), Some(3.0));
        assert_eq!(s("product_sum"), Some(3.0));
        assert_eq!(s("average"), Some(1.0));
        assert_eq!(s("least"), Some(0.0));
        // no cell is empty: the empty cell of n gave 0
        assert_eq!(s("blank"), Some(0.0));
    }

    #[test]
    fn an_empty_text_result_is_the_only_blank() {
        let model = calculated(
            r#"k: '=IF(n > 3, "", n)'"#,
            &[
                ("blank_k", "=COUNTBLANK(d.k)"),
                ("empty_k", r#"=COUNTIF(d.k, "")"#),
                ("count_k", "=COUNT(d.k)"),
                ("total_k", "=SUM(d.k)"),
            ],
        );
        let s = |name: &str| scalar(model.as_ref(), &format!("s.{name}"));
        // "", 0, 1, 2: COUNTBLANK and COUNTIF(, "") count the "" alone
        // (Gnumeric and LibreOffice: 1; the roadmap item said 2, reading the
        // empty cell of n as an empty result, which a formula never gives)
        assert_eq!(s("blank_k"), Some(1.0));
        assert_eq!(s("empty_k"), Some(1.0));
        assert_eq!(s("count_k"), Some(3.0));
        assert_eq!(s("total_k"), Some(3.0));
    }

    #[test]
    fn a_number_first_row_then_text_is_a_column_of_both() {
        let model = calculated(
            r#"j: '=IF(n < 3, "small", n)'"#,
            &[
                ("total_j", "=SUM(d.j)"),
                ("count_j", "=COUNT(d.j)"),
                ("counta_j", "=COUNTA(d.j)"),
                ("most_j", "=MAX(d.j)"),
            ],
        );
        let s = |name: &str| scalar(model.as_ref(), &format!("s.{name}"));
        // 4, small, small, small: the empty cell is 0, below 3
        assert_eq!(s("total_j"), Some(4.0));
        assert_eq!(s("count_j"), Some(1.0));
        assert_eq!(s("counta_j"), Some(4.0));
        assert_eq!(s("most_j"), Some(4.0));
    }

    #[test]
    fn a_logical_first_row_keeps_the_other_rows_numbers() {
        let model = calculated(
            "b: '=IF(n > 3, TRUE, n)'",
            &[
                ("total_b", "=SUM(d.b)"),
                ("count_b", "=COUNT(d.b)"),
                ("true_b", "=COUNTIF(d.b, TRUE)"),
                ("islogical", "=ISLOGICAL(INDEX(d.b, 1))"),
            ],
        );
        let s = |name: &str| scalar(model.as_ref(), &format!("s.{name}"));
        // TRUE, 0, 1, 2: a range's logical value is not counted (Excel's SUM
        // and COUNT pages), so 0 + 1 + 2 and three numbers; one TRUE
        assert_eq!(s("total_b"), Some(3.0));
        assert_eq!(s("count_b"), Some(3.0));
        assert_eq!(s("true_b"), Some(1.0));
        assert_eq!(s("islogical"), Some(1.0));
    }
}
