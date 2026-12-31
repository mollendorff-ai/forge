//! A row formula's results as one column (E-MIXED-FORMULA-COLUMN).
//!
//! Each row keeps the kind of value its formula gave, as a cell does in
//! Excel: `=IF(n > 3, "big", n)` gives text in some rows and numbers in the
//! others, and the numbers stay numbers, so `COUNT`, `MATCH` and `ISNUMBER`
//! find them. A column of one kind is `Number`, `Text` or `Boolean`, as
//! before; a column of more than one is `Mixed`. A formula never gives an
//! empty cell: the empty cell it reads gives 0 (ADR-059).

use super::errors::not_one_value;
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

/// The result of row `row` (from 1) as a cell, or the message of a result
/// that is not one value
pub(super) fn cell(row: usize, value: &Value) -> Result<CellValue, String> {
    cell_of(value).ok_or_else(|| not_one_value(row, value))
}

/// The column of a row formula's results, one a row; the message of the first
/// row whose result is not one value
pub(super) fn column_from(values: &[Value]) -> Result<ColumnValue, String> {
    values
        .iter()
        .enumerate()
        .map(|(row, value)| cell(row + 1, value))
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
            column_from(&[
                n(1.0),
                Value::Null,
                Value::Array(Arc::new(vec![n(3.0)]).into())
            ]),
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
        // A one-value array of text or a logical value is that value, as a
        // cell holding ={"a"} or ={TRUE} shows a and TRUE in Excel
        assert_eq!(
            column_from(&[
                Value::Array(Arc::new(vec![t("a")]).into()),
                Value::Array(Arc::new(vec![Value::Boolean(true)]).into()),
            ]),
            Ok(ColumnValue::Mixed(vec![
                CellValue::Text("a".to_string()),
                CellValue::Boolean(true),
            ]))
        );
        assert_eq!(column_from(&[]), Ok(ColumnValue::Number(Vec::new())));
        assert_eq!(
            column_from(&[n(1.0), Value::Array(Arc::new(vec![n(1.0), n(2.0)]).into())]),
            Err(
                "row 2: the result has 2 values, and a row formula gives one value a row. \
                 Aggregate it with a function such as SUM or INDEX"
                    .to_string()
            )
        );
        let lambda = Value::Lambda {
            params: Vec::new(),
            body: Box::new(crate::core::array_calculator::parser::Expr::Number(1.0)),
            names: std::sync::Arc::default(),
        };
        assert_eq!(
            column_from(&[lambda]),
            Err(
                "row 1: the result is a LAMBDA, not a value; call it with its arguments, as \
                 LAMBDA(x, x * 2)(price)"
                    .to_string()
            )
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

    /// Found by the review: each row is checked as it is given, so a row of
    /// several values is named before a later row's error, as before
    #[test]
    fn the_first_row_at_fault_is_the_one_named() {
        let text = "_forge_version: \"5.0.0\"\nt:\n  x: [1, 2, 3]\n  r: '=IF(x = 2, {1, 2}, IF(x = 3, 1 / 0, x))'\n";
        let model =
            crate::parser::parse_model_text("m.yaml", text, &std::collections::HashMap::new())
                .unwrap_or_default();
        let error = ArrayCalculator::new(model)
            .calculate_all()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            error.contains("t.r row 2: the result has 2 values"),
            "{error}"
        );
    }

    /// E-RANGE-NAN-TEXT: "NaN", "inf" and "infinity" are words, not numbers.
    /// Excel's SUM page ignores text in a range, so SUM(t.m) is 1 + 2 = 3 by
    /// hand, where Forge read "NaN" as a number and refused the sum (#NUM!).
    /// Excel's VALUE page gives #VALUE! for text that is not a number.
    #[test]
    fn nan_and_inf_in_a_range_are_text_not_numbers() {
        let text = "_forge_version: \"5.3.0\"\nt:\n  n: [4, 1, 2]\n  m: '=IF(n > 3, \"NaN\", n)'\n  w: [\"NaN\", \"1\", \"inf\"]\ns:\n  m: {formula: '=SUM(t.m)'}\n  w: {formula: '=SUM(t.w)'}\n  nan: {formula: '=IFERROR(VALUE(\"NaN\"), -1)'}\n  infinity: {formula: '=IFERROR(VALUE(\"-Infinity\"), -1)'}\n";
        let model =
            crate::parser::parse_model_text("m.yaml", text, &std::collections::HashMap::new())
                .ok()
                .and_then(|model| ArrayCalculator::new(model).calculate_all().ok());
        let s = |name: &str| scalar(model.as_ref(), &format!("s.{name}"));
        assert_eq!(s("m"), Some(3.0));
        // "1" is text too, left out as Excel's SUM page says (E-RANGE-NUMERIC-TEXT)
        assert_eq!(s("w"), Some(0.0));
        assert_eq!(s("nan"), Some(-1.0));
        assert_eq!(s("infinity"), Some(-1.0));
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

    /// Blind cases (ADR-090): written by a fresh agent on another model from
    /// the roadmap item and Excel's documented rules alone, never this code,
    /// each figure from Excel's rules or a derivation in its comment, as it
    /// wrote them. Each case is calculated in a model of its own, so one
    /// refusal does not hide the others. Six failed on items already filed,
    /// and are written word for word in their acceptance (the maintainer's
    /// decision, 2026-12-09): A23 (`SUMPRODUCT(LEN(d.q))` 10, Forge 18),
    /// E-TEXT-FUNCTIONS-OF-AN-ARRAY's, is back in its place since that item
    /// was built; F1, F2, G1, G2 and G4 (numeric text in a range read as a
    /// number) are back in their places since E-RANGE-NUMERIC-TEXT was built.
    mod blind {
        use crate::core::array_calculator::ArrayCalculator;

        /// The figure of `formula` as the scalar `s.x` of `model`, or `None`
        /// when the model does not calculate
        fn figure(model: &str, formula: &str) -> Option<f64> {
            let text = format!("{model}s:\n  x: {{formula: '{formula}'}}\n");
            crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
                .ok()
                .and_then(|model| ArrayCalculator::new(model).calculate_all().ok())
                .and_then(|model| model.scalars.get("s.x").and_then(|s| s.value))
        }

        /// The cases whose figure is not the one expected (to 1E-9)
        fn wrong(model: &str, cases: &[(&str, &str, f64)]) -> Vec<String> {
            cases
                .iter()
                .filter_map(|(name, formula, expected)| {
                    let got = figure(model, formula);
                    (!got.is_some_and(|n| (n - expected).abs() < 1e-9))
                        .then(|| format!("{name}: {formula} gave {got:?}, expected {expected}"))
                })
                .collect()
        }

        #[test]
        fn a_case_that_does_not_calculate_or_differs_is_reported() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [1]\n";
            assert_eq!(
                wrong(
                    model,
                    &[
                        ("one", "=SUM(d.n)", 1.0),
                        ("two", "=SUM(d.n)", 2.0),
                        ("bad", "=1 +", 0.0)
                    ]
                ),
                [
                    "two: =SUM(d.n) gave Some(1.0), expected 2".to_string(),
                    "bad: =1 + gave None, expected 0".to_string(),
                ]
            );
        }

        /// Model A: big, 0, 1, 2 (the empty n of row 2 gives 0)
        #[test]
        fn a_text_first_column_with_an_empty_input() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [4, null, 1, 2]\n  m: '=IF(n > 3, \"big\", n)'\n  p: '=IFERROR(m * 2, -1)'\n  q: '=m & \"x\"'\n  r: '=IF(ISNUMBER(m), m + 1, 0)'\n";
            let cases = [
                // text ignored: 0 + 1 + 2
                ("A1", "=SUM(d.m)", 3.0),
                // the numbers 0, 1 and 2
                ("A2", "=COUNT(d.m)", 3.0),
                // all four cells are not empty
                ("A3", "=COUNTA(d.m)", 4.0),
                // the 0 from the empty reference is not blank
                ("A4", "=COUNTBLANK(d.m)", 0.0),
                // 3 / 3
                ("A5", "=AVERAGE(d.m)", 1.0),
                // the 0 is a number and text is ignored
                ("A6", "=MIN(d.m)", 0.0),
                ("A7", "=MAX(d.m)", 2.0),
                // the text entry counts as 0
                ("A8", "=SUMPRODUCT(d.m)", 3.0),
                ("A9", "=MATCH(2,d.m,0)", 4.0),
                ("A10", "=MATCH(\"big\",d.m,0)", 1.0),
                // the empty-reference 0 is a real 0
                ("A11", "=MATCH(0,d.m,0)", 2.0),
                ("A12", "=IF(ISTEXT(INDEX(d.m,1)),1,0)", 1.0),
                ("A13", "=IF(ISNUMBER(INDEX(d.m,2)),1,0)", 1.0),
                // a formula cell giving 0 is not blank
                ("A14", "=IF(ISBLANK(INDEX(d.m,2)),1,0)", 0.0),
                // no cell is empty or ""
                ("A15", "=COUNTIF(d.m,\"\")", 0.0),
                ("A16", "=COUNTIF(d.m,1)", 1.0),
                // 1 and 2: text is not met by a number's criterion, 0 is not > 0
                ("A17", "=COUNTIF(d.m,\">0\")", 2.0),
                ("A18", "=COUNTIF(d.m,0)", 1.0),
                ("A19", "=COUNTIF(d.m,\"big\")", 1.0),
                // 1 + 2
                ("A20", "=SUMIF(d.m,\">0\")", 3.0),
                // row 1 matches, and n there is 4
                ("A21", "=SUMIF(d.m,\"big\",d.n)", 4.0),
                // p is -1 (the text gives #VALUE!), 0, 2, 4
                ("A22", "=SUM(d.p)", 5.0),
                // bigx, 0x, 1x, 2x: 4 + 2 + 2 + 2
                ("A23", "=SUMPRODUCT(LEN(d.q))", 10.0),
                // r is 0, 1, 2, 3
                ("A24", "=SUM(d.r)", 6.0),
                // INDEX gives the number 1
                ("A25", "=INDEX(d.m,3)+1", 2.0),
                ("A26", "=MATCH(1,d.m,0)", 3.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model B: 10, two, 30, 40
        #[test]
        fn a_number_first_column_then_text() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [1, 2, 3, 4]\n  m: '=IF(n = 2, \"two\", n * 10)'\n";
            let cases = [
                // 10 + 30 + 40
                ("B1", "=SUM(d.m)", 80.0),
                ("B2", "=COUNT(d.m)", 3.0),
                ("B3", "=COUNTA(d.m)", 4.0),
                // 80 / 3
                ("B4", "=ROUND(AVERAGE(d.m), 4)", 26.6667),
                ("B5", "=MAX(d.m)", 40.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model C: TRUE, 5, 6; r is 2, 6, 7
        #[test]
        fn a_true_first_column_then_numbers() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [1, 5, 6]\n  m: '=IF(n = 1, TRUE, n)'\n  r: '=m + 1'\n";
            let cases = [
                // a logical value in a range is ignored: 5 + 6
                ("C1", "=SUM(d.m)", 11.0),
                ("C2", "=COUNT(d.m)", 2.0),
                ("C3", "=COUNTA(d.m)", 3.0),
                // (5 + 6) / 2
                ("C4", "=AVERAGE(d.m)", 5.5),
                ("C5", "=MIN(d.m)", 5.0),
                // a value that is not a number is 0 (unsure, low)
                ("C6", "=SUMPRODUCT(d.m)", 11.0),
                ("C7", "=COUNTIF(d.m,TRUE)", 1.0),
                // TRUE does not meet the number 1 (unsure, low)
                ("C8", "=COUNTIF(d.m,1)", 0.0),
                ("C9", "=MATCH(TRUE,d.m,0)", 1.0),
                // MATCH does not take TRUE for 1: #N/A
                ("C10", "=IFERROR(MATCH(1,d.m,0),-1)", -1.0),
                ("C11", "=MATCH(5,d.m,0)", 2.0),
                ("C12", "=IF(ISLOGICAL(INDEX(d.m,1)),1,0)", 1.0),
                // TRUE + 1 = 2: 2 + 6 + 7
                ("C13", "=SUM(d.r)", 15.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model D: FALSE, 1, 2
        #[test]
        fn false_is_not_zero() {
            let model =
                "_forge_version: \"5.3.0\"\nd:\n  n: [0, 1, 2]\n  m: '=IF(n = 0, FALSE, n)'\n";
            let cases = [
                ("D1", "=SUM(d.m)", 3.0),
                ("D2", "=COUNT(d.m)", 2.0),
                // FALSE is not the number 0 for COUNTIF (unsure, low)
                ("D3", "=COUNTIF(d.m,0)", 0.0),
                ("D4", "=COUNTIF(d.m,FALSE)", 1.0),
                ("D5", "=IF(ISLOGICAL(INDEX(d.m,1)),1,0)", 1.0),
                ("D6", "=IF(ISNUMBER(INDEX(d.m,1)),1,0)", 0.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model E: "", 0, 3 (row 2 reads the empty n)
        #[test]
        fn an_empty_text_result() {
            let model =
                "_forge_version: \"5.3.0\"\nd:\n  n: [1, null, 3]\n  m: '=IF(n = 1, \"\", n)'\n";
            let cases = [
                ("E1", "=SUM(d.m)", 3.0),
                ("E2", "=COUNT(d.m)", 2.0),
                // a "" result is not empty
                ("E3", "=COUNTA(d.m)", 3.0),
                // COUNTBLANK counts the "" and not the 0
                ("E4", "=COUNTBLANK(d.m)", 1.0),
                // the criterion "" meets the "" cell (unsure, low)
                ("E5", "=COUNTIF(d.m,\"\")", 1.0),
                // a formula cell is never ISBLANK
                ("E6", "=IF(ISBLANK(INDEX(d.m,1)),1,0)", 0.0),
                ("E7", "=IF(ISTEXT(INDEX(d.m,1)),1,0)", 1.0),
                ("E8", "=LEN(INDEX(d.m,1))", 0.0),
                // a reference to an empty cell gives 0
                ("E9", "=IF(ISNUMBER(INDEX(d.m,2)),1,0)", 1.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model F: "1", "2", "3", all text; r is 2, 3, 4
        #[test]
        fn a_column_of_text_that_reads_as_numbers() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [1, 2, 3]\n  m: '=TEXT(n, \"0\")'\n  r: '=m + 1'\n";
            let cases = [
                // text in a range is ignored, numeric text included
                ("F1", "=SUM(d.m)", 0.0),
                ("F2", "=COUNT(d.m)", 0.0),
                ("F3", "=COUNTA(d.m)", 3.0),
                ("F4", "=SUMPRODUCT(d.m)", 0.0),
                // -- turns "1", "2", "3" into 1 + 2 + 3
                ("F5", "=SUMPRODUCT(--(d.m))", 6.0),
                ("F6", "=IF(ISTEXT(INDEX(d.m,1)),1,0)", 1.0),
                // MATCH(1, ...) does not equal "1": #N/A
                ("F7", "=IFERROR(MATCH(1,d.m,0),-1)", -1.0),
                ("F8", "=MATCH(\"2\",d.m,0)", 2.0),
                // "1" + 1 = 2, then 3 and 4
                ("F9", "=SUM(d.r)", 9.0),
                // unsure: COUNTIF reads "1" as the number 1
                ("F10", "=COUNTIF(d.m,1)", 1.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model G: "010", 5, 7
        #[test]
        fn text_that_looks_like_a_number_beside_numbers() {
            let model =
                "_forge_version: \"5.3.0\"\nd:\n  n: [3, 5, 7]\n  m: '=IF(n = 3, \"010\", n)'\n";
            let cases = [
                // "010" is text, ignored: 5 + 7
                ("G1", "=SUM(d.m)", 12.0),
                ("G2", "=COUNT(d.m)", 2.0),
                ("G3", "=COUNTA(d.m)", 3.0),
                ("G4", "=MAX(d.m)", 7.0),
                // the text keeps its kind
                ("G5", "=IF(ISNUMBER(INDEX(d.m,1)),1,0)", 0.0),
                // "010" has 3 characters; the number 10 would give 2
                ("G6", "=LEN(INDEX(d.m,1))", 3.0),
                ("G7", "=MATCH(\"010\",d.m,0)", 1.0),
                // "010" + 5 = 10 + 5
                ("G8", "=INDEX(d.m,1)+INDEX(d.m,2)", 15.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model H: neg, 0, 3
        #[test]
        fn negatives_and_zero() {
            let model =
                "_forge_version: \"5.3.0\"\nd:\n  n: [-2, 0, 3]\n  m: '=IF(n < 0, \"neg\", n)'\n";
            let cases = [
                ("H1", "=SUM(d.m)", 3.0),
                // the text is ignored, so 0, not -2
                ("H2", "=MIN(d.m)", 0.0),
                ("H3", "=COUNTIF(d.m,\">0\")", 1.0),
                // "neg" is not met by a number's comparison
                ("H4", "=COUNTIF(d.m,\"<0\")", 0.0),
                ("H5", "=COUNTIF(d.m,\"<=0\")", 1.0),
                ("H6", "=COUNTIF(d.m,\"neg\")", 1.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model I: one row, big
        #[test]
        fn a_single_row_of_text() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [5]\n  m: '=IF(n > 3, \"big\", n)'\n";
            let cases = [
                ("I1", "=COUNTA(d.m)", 1.0),
                ("I2", "=COUNT(d.m)", 0.0),
                ("I3", "=SUM(d.m)", 0.0),
                // MAX of a range with no number is 0
                ("I4", "=MAX(d.m)", 0.0),
                // AVERAGE gives #DIV/0!
                ("I5", "=IFERROR(AVERAGE(d.m),-1)", -1.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// E-RANGE-NAN-TEXT's blind cases (ADR-090), by a fresh agent on
        /// Sonnet 5.5 from the item and Excel's pages alone (2026-12-10):
        /// NaN, inf and Infinity are words, ignored in a range, #VALUE! in
        /// VALUE and arithmetic; 1E2 is a number's text. Its B31 reads "1E2" in
        /// a range, back in its place since E-RANGE-NUMERIC-TEXT was built
        #[test]
        fn words_that_rust_reads_as_numbers() {
            let model = "_forge_version: \"5.3.0\"\nw:\n  a: [\"NaN\", \"nan\", \"inf\"]\n  b: [\"-inf\", \"Infinity\", \"1E2\"]\n  n: [1, 2, 3]\n";
            let cases = [
                // these words are text, which COUNT ignores
                ("B30", "=COUNT(w.a)", 0.0),
                // text in a range is ignored, "1E2" included
                ("B31", "=SUM(w.a, w.b)", 0.0),
                ("B32", "=COUNTA(w.a) + COUNTA(w.b)", 6.0),
                // VALUE of a word is #VALUE!
                ("B33", "=IFERROR(VALUE(INDEX(w.a, 1)), -1)", -1.0),
                ("B34", "=IFERROR(VALUE(INDEX(w.a, 3)), -1)", -1.0),
                ("B35", "=IFERROR(VALUE(INDEX(w.b, 1)), -1)", -1.0),
                ("B36", "=IFERROR(VALUE(INDEX(w.b, 2)), -1)", -1.0),
                // arithmetic on a word is #VALUE!
                ("B37", "=IFERROR(INDEX(w.a, 3) + 1, -1)", -1.0),
                ("B38", "=IFERROR(INDEX(w.a, 2) * 0, -1)", -1.0),
                // "1E2" is numeric text Excel reads: 100
                ("B39", "=VALUE(INDEX(w.b, 3))", 100.0),
                ("B40", "=INDEX(w.b, 3) + 1", 101.0),
                // a range with no numbers: #DIV/0!
                ("B41", "=IFERROR(AVERAGE(w.a), -1)", -1.0),
                // 1 + 2 + 3, the words ignored
                ("B42", "=SUM(w.n, w.a)", 6.0),
                // SUMPRODUCT: non-numeric entries are 0
                ("B43", "=IFERROR(SUMPRODUCT(w.n, w.a), -1)", 0.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model J: every input empty; m and k are 0, 0
        #[test]
        fn every_input_empty() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  n: [null, null]\n  m: '=n'\n  k: '=IF(n > 3, \"big\", n)'\n";
            let cases = [
                ("J1", "=COUNT(d.m)", 2.0),
                ("J2", "=SUM(d.m)", 0.0),
                // a formula's result is never blank, and 0 is not ""
                ("J3", "=COUNTBLANK(d.m)", 0.0),
                ("J4", "=IF(ISBLANK(INDEX(d.m,1)),1,0)", 0.0),
                ("J5", "=COUNTIF(d.k,0)", 2.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }
    }
}
