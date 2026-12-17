//! The values of a range or an array, as Excel's aggregates read them.
//!
//! `SUM`, `COUNT`, `AVERAGE`, `MAX`, `STDEV`, `PERCENTILE`, `IRR`, `NPV`,
//! `CORREL`, the sum range of `SUMIF` and the other functions that read
//! numbers from a range leave its logical values out: "If an argument is an
//! array or reference, only numbers in that array or reference are counted.
//! Empty cells, logical values, or text in the array or reference are
//! ignored" (Excel's documentation of `COUNT`; the same words on `SUM`,
//! `AVERAGE`, `STDEV` and the others; roadmap E-RANGE-BOOLEANS-AND-TEXT).
//! Typed into the list, a logical value counts: that half is `typed.rs`.
//!
//! Text that reads as a number (`"3"`) is text, left out as any text is
//! (E-RANGE-NUMERIC-TEXT). A row formula keeps its numbers as numbers beside
//! its text (E-MIXED-FORMULA-COLUMN), and so does a data column of numbers
//! and text, imported or written (F-MIXED-DATA-COLUMN, ADR-095). A date
//! written as text is the number it stands for (ADR-054, ADR-060), in a
//! mixed column too (ADR-095, decision 4).

use super::{date_serial, Value};

/// The number an element of a range or an array stands for: a number, or a
/// date as its day number. `None` for a logical value, other text (numeric
/// text included) and an empty cell.
pub fn range_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => Some(*n),
        Value::Text(text) => date_serial(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Expected figures are Excel's, by its documentation (only the numbers of
    //! a range or an array are counted; logical values and text are ignored),
    //! worked by hand in each comment. Gnumeric 1.12 gives the same on each
    //! case of `validation/gnumeric/tests/functions/range_values.yaml`;
    //! `LibreOffice` has no logical type and counts TRUE as 1. Cases of
    //! numeric text in a range are E-RANGE-NUMERIC-TEXT's.

    use super::super::tests::{eval, table};
    use super::super::EvalContext;
    use super::*;

    /// The model of the item: n 4, 1, 7; b TRUE, FALSE, TRUE; t x, "3", y;
    /// gt the logical column n > 3 (TRUE, FALSE, TRUE); m a mixed column
    /// 1, TRUE, "1", 2; and a date column
    fn model() -> EvalContext {
        let truth = |b: bool| Value::Boolean(b);
        let text = |t: &str| Value::Text(t.to_string());
        table(&[
            (
                "n",
                vec![Value::Number(4.0), Value::Number(1.0), Value::Number(7.0)],
            ),
            ("b", vec![truth(true), truth(false), truth(true)]),
            ("gt", vec![truth(true), truth(false), truth(true)]),
            ("t", vec![text("x"), text("3"), text("y")]),
            (
                "m",
                vec![
                    Value::Number(1.0),
                    truth(true),
                    text("1"),
                    Value::Number(2.0),
                ],
            ),
            ("day", vec![text("2026-01-01"), text("2026-01-03")]),
            (
                "x",
                vec![
                    Value::Number(1.0),
                    Value::Number(2.0),
                    truth(true),
                    Value::Number(3.0),
                ],
            ),
            (
                "y",
                vec![
                    Value::Number(2.0),
                    Value::Number(4.0),
                    Value::Number(100.0),
                    Value::Number(6.0),
                ],
            ),
        ])
    }

    fn close(formula: &str, expected: f64) {
        let got = eval(formula, &model());
        assert!(
            matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
            "{formula}: {got:?}, expected {expected}"
        );
    }

    /// Excel's error: no number left to work on
    fn refused(formula: &str) {
        let got = eval(formula, &model());
        assert!(got.is_err(), "{formula}: {got:?}, expected an error");
    }

    #[test]
    fn a_logical_column_has_no_numbers() {
        close("SUM(t.b)", 0.0);
        close("COUNT(t.b)", 0.0);
        // AVERAGE of no number: #DIV/0!
        refused("AVERAGE(t.b)");
        // MAX and MIN of no number: 0
        close("MAX(t.b)", 0.0);
        close("MIN(t.b)", 0.0);
        // MEDIAN of no number: #NUM!
        refused("MEDIAN(t.b)");
        // PRODUCT of no number: 0
        close("PRODUCT(t.b)", 0.0);
        refused("STDEV(t.b)");
        refused("VAR(t.b)");
        refused("VAR.P(t.b)");
        refused("STDEV.P(t.b)");
        refused("PERCENTILE(t.b, 0.5)");
        refused("QUARTILE(t.b, 2)");
        refused("GEOMEAN(t.b)");
        refused("MODE(t.b)");
        refused("LARGE(t.b, 1)");
        refused("SMALL(t.b, 1)");
    }

    #[test]
    fn a_logical_formula_column_has_no_numbers() {
        close("SUM(t.gt)", 0.0);
        close("COUNT(t.gt)", 0.0);
        refused("AVERAGE(t.gt)");
        close("MAX(t.gt)", 0.0);
        // the operation itself gives an array: SUM(n > 3) is 0, as Excel's
        // SUM(A1:A3 > 3), which is why a count is written SUM(--(n > 3))
        close("SUM(t.n > 3)", 0.0);
        close("SUM(--(t.n > 3))", 2.0);
        close("SUMPRODUCT(--(t.n > 3))", 2.0);
    }

    #[test]
    fn a_column_next_to_a_logical_column_keeps_its_numbers() {
        // 4 + 1 + 7
        close("SUM(t.n, t.b)", 12.0);
        close("COUNT(t.n, t.b)", 3.0);
        // 12 / 3
        close("AVERAGE(t.n, t.b)", 4.0);
        close("MEDIAN(t.n, t.b)", 4.0);
        // 4, 1, 7: mean 4, squares 0 + 9 + 9 = 18; / 2 is 9, / 3 is 6
        close("VAR(t.n, t.b)", 9.0);
        close("STDEV(t.n, t.b)", 3.0);
        close("VAR.P(t.n, t.b)", 6.0);
        close("STDEV.P(t.n, t.b)", 6.0_f64.sqrt());
    }

    #[test]
    fn an_array_constant_keeps_only_its_numbers() {
        // 1 + 2
        close("SUM({1,TRUE,2})", 3.0);
        close("COUNT({1,TRUE,2})", 2.0);
        // median of 1 and 3
        close("MEDIAN({1,TRUE,3})", 2.0);
        // square root of 2 * 8
        close("GEOMEAN({2,TRUE,8})", 4.0);
        // 1, 3: the middle is 2
        close("PERCENTILE({1,TRUE,3}, 0.5)", 2.0);
        // 1, 3, 5: the second quartile is the median
        close("QUARTILE({1,TRUE,3,5}, 2)", 3.0);
        // 1, 2, 2: TRUE is not a 1
        close("MODE({1,TRUE,TRUE,2,2})", 2.0);
        // 5 and 3: the smallest is 3, and there is no third
        close("SMALL({5,TRUE,3}, 1)", 3.0);
        refused("LARGE({5,TRUE,3}, 3)");
        // 1 and 2, ascending: 2 is second
        close("RANK(2, {TRUE,1,2}, 1)", 2.0);
        close("MAX({-1,TRUE})", -1.0);
        close("MIN({2,FALSE})", 2.0);
        close("PRODUCT({2,FALSE,3})", 6.0);
    }

    #[test]
    fn irr_and_npv_leave_a_logical_flow_out() {
        // -100 then 110: 10%, the TRUE left out as Excel's IRR page says
        close("IRR({-100,TRUE,110})", 0.1);
        // 100 / 1.1 + 100 / 1.21: Excel's NPV page ignores a logical value of
        // an array; counted, it moved the second 100 a period later (166.87)
        close("NPV(0.1, {100,TRUE,100})", 100.0 / 1.1 + 100.0 / 1.21);
        close("IRR({-100,\"x\",110}, 0.2)", 0.1);
    }

    #[test]
    fn correl_and_slope_leave_out_a_pair_with_a_logical_value() {
        // (1, 2), (2, 4), (3, 6): the pair (TRUE, 100) is left out
        close("CORREL(t.x, t.y)", 1.0);
        close("SLOPE(t.y, t.x)", 2.0);
        close("INTERCEPT(t.y, t.x)", 0.0);
    }

    #[test]
    fn the_conditional_aggregates_read_only_numbers() {
        // TRUE is no 1
        close("COUNTIF(t.b, 1)", 0.0);
        close("COUNTIF(t.b, \">0\")", 0.0);
        // a logical criterion counts logical values only
        close("COUNTIF(t.b, TRUE)", 2.0);
        close("COUNTIF(t.m, TRUE)", 1.0);
        close("COUNTIF(t.b, \"<>1\")", 3.0);
        // the sum range's logical values are left out
        close("SUMIF(t.n, \">0\", t.b)", 0.0);
        close("SUMIFS(t.b, t.n, \">0\")", 0.0);
        refused("AVERAGEIF(t.n, \">0\", t.b)");
        refused("AVERAGEIFS(t.b, t.n, \">0\")");
        close("MAXIFS(t.b, t.n, \">0\")", 0.0);
        close("MINIFS(t.b, t.n, \">0\")", 0.0);
        // a logical column as the criteria range still picks its rows: 4 + 7
        close("SUMIF(t.b, TRUE, t.n)", 11.0);
    }

    /// Found by the review of E-RANGE-BOOLEANS-AND-TEXT: a row formula whose
    /// first row gives text keeps the numbers of its other rows, as Excel
    /// holds them (E-MIXED-FORMULA-COLUMN). Excel: 4 + 7, two numbers, 11 / 2
    #[test]
    fn a_formula_columns_numbers_after_a_text_row_still_count() {
        use crate::core::array_calculator::ArrayCalculator;
        let text = "_forge_version: \"5.0.0\"\nd:\n  n: [1, 4, 7]\n  shown: '=IF(n > 3, n, \"\")'\nr:\n  total: {formula: \"=SUM(d.shown)\"}\n  count: {formula: \"=COUNT(d.shown)\"}\n  mean: {formula: \"=AVERAGE(d.shown)\"}\n";
        let model =
            crate::parser::parse_model_text("m.yaml", text, &std::collections::HashMap::new())
                .unwrap_or_default();
        let result = ArrayCalculator::new(model).calculate_all();
        assert!(result.is_ok(), "{result:?}");
        let result = result.unwrap_or_default();
        let value = |name: &str| result.scalars.get(name).and_then(|s| s.value);
        assert_eq!(value("r.total"), Some(11.0));
        assert_eq!(value("r.count"), Some(2.0));
        assert_eq!(value("r.mean"), Some(5.5));
    }

    #[test]
    fn what_agreed_already_does_not_move() {
        close("SUMPRODUCT(t.b)", 0.0);
        close("SUMPRODUCT(t.n, t.b)", 0.0);
        close("COUNTA(t.b)", 3.0);
        close("COUNTA(t.t)", 3.0);
        // A date written as text is its day number (ADR-054):
        // 2026-01-01 is day 46023, 2026-01-03 day 46025
        close("SUM(t.day)", 92048.0);
        close("COUNT(t.day)", 2.0);
        close("AVERAGE(t.day)", 46024.0);
    }

    /// Text that reads as a number is text in a range or an array, left out
    /// as any text is (E-RANGE-NUMERIC-TEXT). Excel's COUNT, SUM and AVERAGE
    /// pages: "text in the array or reference [is] ignored", numeric text
    /// included; each figure is worked by hand from that rule
    #[test]
    fn numeric_text_in_a_range_is_no_number() {
        // t is x, "3", y: no number at all
        close("SUM(t.t)", 0.0);
        close("COUNT(t.t)", 0.0);
        // AVERAGE of no number: #DIV/0!
        refused("AVERAGE(t.t)");
        close("MAX(t.t)", 0.0);
        // "3" is text, no number to compare with 2
        close("COUNTIF(t.t, \">2\")", 0.0);
        // 1 + 2: "3" in an array is text (LibreOffice 26.2 gives 3)
        close("SUM({1,\"3\",2})", 3.0);
        // UNIQUE gives 2, "2", 3: the text is left out, 2 + 3 (the blind case
        // of E-UNIQUE-NUMBER-AND-TEXT, by Excel's SUM page)
        close("SUM(UNIQUE({2;\"2\";2;3}))", 5.0);
        // m is 1, TRUE, "1", 2: the numbers 1 and 2
        close("SUM(t.m)", 3.0);
        close("COUNT(t.m)", 2.0);
    }

    /// Blind cases (ADR-090): written by a fresh agent from the item and
    /// Excel's documentation alone, each figure worked by hand in its
    /// comment, as it wrote them for E-RANGE-BOOLEANS-AND-TEXT (commit
    /// 96788147); those that read numeric text (allt, s, one, l, z,
    /// {1,TRUE,"3",2}, {1,"3"}) are restored by E-RANGE-NUMERIC-TEXT.
    mod blind {
        use super::super::super::tests::{eval, table};
        use super::super::super::EvalContext;
        use super::Value;

        fn model() -> EvalContext {
            let n = Value::Number;
            let t = Value::Boolean(true);
            let f = Value::Boolean(false);
            let text = |s: &str| Value::Text(s.to_string());
            table(&[
                ("allb", vec![t.clone(), f.clone(), t.clone()]),
                ("allt", vec![text("a"), text("3"), text("b")]),
                (
                    "s",
                    vec![n(4.0), n(1.0), n(7.0), t.clone(), text("9"), Value::Null],
                ),
                ("one", vec![t.clone(), f.clone(), n(5.0), text("2")]),
                ("neg", vec![n(-2.0), t.clone(), n(-5.0), t.clone()]),
                ("z", vec![n(0.0), f.clone(), text("0"), n(0.0)]),
                ("n", (1..=6).map(|i| n(f64::from(i))).collect()),
                (
                    "m",
                    vec![
                        n(3.0),
                        t.clone(),
                        t.clone(),
                        t.clone(),
                        n(3.0),
                        n(8.0),
                        n(8.0),
                        n(8.0),
                    ],
                ),
                ("l", vec![n(10.0), t.clone(), n(20.0), text("30"), n(5.0)]),
                ("f", vec![n(-100.0), t.clone(), n(110.0)]),
                ("x", vec![n(1.0), n(2.0), n(3.0), t.clone(), n(5.0)]),
                ("y", vec![n(3.0), n(5.0), n(7.0), n(100.0), n(11.0)]),
                ("b2", vec![t.clone(), n(1.0), f, n(0.0), t.clone()]),
                ("v", vec![n(10.0), n(20.0), n(30.0), n(40.0), n(50.0)]),
                ("sel", vec![n(1.0), n(3.0), n(5.0)]),
                ("sumr", vec![n(10.0), t.clone(), n(4.0)]),
                ("d", vec![text("2026-01-01"), t, text("2026-01-10")]),
            ])
        }

        /// The number, or the day number of a date: MAX and MIN of dates give
        /// a date (ADR-060)
        fn close(formula: &str, expected: f64) {
            let got = eval(formula, &model());
            assert!(
                number_of(got.as_ref().ok()).is_some_and(|n| (n - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }

        fn number_of(value: Option<&Value>) -> Option<f64> {
            match value {
                Some(Value::Text(date)) => super::super::super::date_serial(date),
                Some(Value::Number(n)) => Some(*n),
                _ => None,
            }
        }

        #[test]
        fn an_error_or_a_boolean_is_no_number() {
            assert_eq!(number_of(None), None);
            assert_eq!(number_of(Some(&Value::Boolean(true))), None);
        }

        fn refused(formula: &str) {
            let got = eval(formula, &model());
            assert!(got.is_err(), "{formula}: {got:?}, expected an error");
        }

        #[test]
        fn all_logical_and_all_text_columns() {
            close("SUM(t.allb)", 0.0);
            close("COUNT(t.allb)", 0.0);
            refused("AVERAGE(t.allb)");
            close("MAX(t.allb)", 0.0);
            close("MIN(t.allb)", 0.0);
            close("PRODUCT(t.allb)", 0.0);
            refused("MEDIAN(t.allb)");
            refused("MODE(t.allb)");
            refused("LARGE(t.allb, 1)");
            close("SUM(t.allt)", 0.0);
            refused("AVERAGE(t.allt)");
            close("COUNT(t.allt)", 0.0);
        }

        #[test]
        fn a_mixed_column_keeps_4_1_and_7() {
            close("SUM(t.s)", 12.0);
            close("AVERAGE(t.s)", 4.0);
            close("COUNT(t.s)", 3.0);
            close("MAX(t.s)", 7.0);
            close("MIN(t.s)", 1.0);
            close("MEDIAN(t.s)", 4.0);
            // mean 4, squares 0 + 9 + 9 = 18
            close("VAR.S(t.s)", 9.0);
            close("VAR.P(t.s)", 6.0);
            close("STDEV.S(t.s)", 3.0);
            close("STDEV.P(t.s)", 6.0_f64.sqrt());
            close("PRODUCT(t.s)", 28.0);
            close("GEOMEAN(t.s)", 28.0_f64.cbrt());
            // sorted 1, 4, 7: position 0.5, 1 + 0.5 * 3
            close("QUARTILE(t.s, 1)", 2.5);
            close("PERCENTILE(t.s, 0.5)", 4.0);
        }

        #[test]
        fn one_number_negatives_and_zeros() {
            for name in ["AVERAGE", "MEDIAN", "MAX", "MIN", "PRODUCT"] {
                close(&format!("{name}(t.one)"), 5.0);
            }
            close("VAR.P(t.one)", 0.0);
            close("STDEV.P(t.one)", 0.0);
            refused("STDEV.S(t.one)");
            refused("VAR.S(t.one)");
            close("SUM(t.neg)", -7.0);
            close("MAX(t.neg)", -2.0);
            close("MIN(t.neg)", -5.0);
            close("AVERAGE(t.neg)", -3.5);
            close("COUNT(t.z)", 2.0);
            close("AVERAGE(t.z)", 0.0);
            close("PRODUCT(t.z)", 0.0);
            close("MIN(t.z)", 0.0);
            close("SUM(t.z)", 0.0);
        }

        #[test]
        fn arrays_and_operations() {
            close("SUM(t.n > 3)", 0.0);
            close("COUNT(t.n > 3)", 0.0);
            close("MAX(t.n > 3)", 0.0);
            refused("AVERAGE(t.n > 3)");
            close("SUM(--(t.n > 3))", 3.0);
            close("SUMPRODUCT(--(t.n > 3))", 3.0);
            close("SUM({1,TRUE,2})", 3.0);
            close("MAX({-1,TRUE})", -1.0);
            close("COUNT({1,TRUE,\"3\",2})", 2.0);
            close("AVERAGE({1,TRUE,3})", 2.0);
            close("PRODUCT({2,TRUE,3})", 6.0);
            close("SUM({1,\"3\"})", 1.0);
            close("MIN({5,TRUE,FALSE})", 5.0);
            close("SUM(t.s, t.allb)", 12.0);
            // 4, 1, 7, 5: 17 / 4
            close("AVERAGE(t.s, t.one)", 4.25);
        }

        #[test]
        fn position_and_pair_functions() {
            // 3, 3, 8, 8, 8
            close("MODE(t.m)", 8.0);
            // 10, 20, 5
            close("LARGE(t.l, 1)", 20.0);
            close("LARGE(t.l, 2)", 10.0);
            close("LARGE(t.l, 3)", 5.0);
            refused("LARGE(t.l, 4)");
            close("SMALL(t.l, 1)", 5.0);
            close("SMALL(t.l, 3)", 20.0);
            close("RANK(10, t.l)", 2.0);
            close("RANK(20, t.l)", 1.0);
            // -100 + 110 / (1 + r) = 0
            close("IRR(t.f)", 0.1);
            // (1, 3), (2, 5), (3, 7), (5, 11) lie on y = 2x + 1
            close("CORREL(t.x, t.y)", 1.0);
            close("SLOPE(t.y, t.x)", 2.0);
            close("INTERCEPT(t.y, t.x)", 1.0);
        }

        #[test]
        fn conditional_functions() {
            close("COUNTIF(t.b2, 1)", 1.0);
            close("COUNTIF(t.b2, TRUE)", 2.0);
            close("COUNTIF(t.b2, FALSE)", 1.0);
            close("COUNTIF(t.b2, 0)", 1.0);
            close("COUNTIF(t.b2, \">0\")", 1.0);
            close("COUNTIF(t.b2, \"<>1\")", 4.0);
            close("COUNTIF(t.allb, 1)", 0.0);
            close("COUNTIF(t.allb, TRUE)", 2.0);
            close("SUMIF(t.b2, \">0\", t.v)", 20.0);
            // rows 1 and 5: 10 + 50
            close("SUMIF(t.b2, TRUE, t.v)", 60.0);
            close("SUMIF(t.sel, \">2\", t.sumr)", 4.0);
            close("AVERAGEIF(t.sel, \">2\", t.sumr)", 4.0);
            close("SUMIFS(t.sumr, t.sel, \">=1\")", 14.0);
            close("AVERAGEIFS(t.sumr, t.sel, \">=1\")", 7.0);
            close("MAXIFS(t.sumr, t.sel, \">0\")", 10.0);
            close("MINIFS(t.sumr, t.sel, \">0\")", 4.0);
        }

        #[test]
        fn dates_written_as_text() {
            // 2026-01-01 is day 46023, 2026-01-10 nine days on
            close("MAX(t.d)", 46032.0);
            close("MIN(t.d)", 46023.0);
            close("COUNT(t.d)", 2.0);
        }
    }

    /// E-RANGE-NUMERIC-TEXT's blind cases (ADR-090), by a fresh agent on
    /// Sonnet 5.5 from the item and Excel's pages alone (2026-12-10), as it
    /// wrote them, each in a model of its own so that one refusal hides no
    /// other. Text in a range or an array is ignored, numeric text included
    /// (Excel's COUNT, SUM and AVERAGE pages); text typed as an argument, or
    /// met by an operator, is read as its number when it is one. B25 is taken
    /// out by the maintainer's ruling (2026-12-17) and recorded in the item.
    mod blind_numeric_text {
        use crate::core::array_calculator::ArrayCalculator;

        /// The figure of `formula` as the scalar `s.x` of `model`, or `None`
        /// when the model does not calculate
        fn figure(model: &str, formula: &str) -> Option<f64> {
            let text =
                format!("_forge_version: \"5.7.0\"\n{model}s:\n  x: {{formula: '{formula}'}}\n");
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
            let model = "d:\n  n: [1]\n";
            assert_eq!(
                wrong(model, &[("one", "=SUM(d.n)", 1.0), ("bad", "=1 +", 0.0)]),
                ["bad: =1 + gave None, expected 0".to_string()]
            );
        }

        /// d: n 4, 1, 7; t x, "3", y
        #[test]
        fn a_text_column_with_one_numeric_text() {
            let model = "d:\n  n: [4, 1, 7]\n  t: [\"x\", \"3\", \"y\"]\n";
            let cases = [
                ("B1", "=SUM(d.t)", 0.0),
                ("B2", "=COUNT(d.t)", 0.0),
                ("B3", "=COUNTA(d.t)", 3.0),
                // no number: #DIV/0!
                ("B4", "=IFERROR(AVERAGE(d.t), -1)", -1.0),
                ("B5", "=MAX(d.t)", 0.0),
                ("B6", "=MIN(d.t)", 0.0),
                // text is 0 in SUMPRODUCT
                ("B7", "=SUMPRODUCT(d.n, d.t)", 0.0),
                // 4 + 1 + 7
                ("B8", "=SUM(d.n, d.t)", 12.0),
                ("B9", "=IFERROR(PRODUCT(d.t), -1)", 0.0),
                ("B10", "=IFERROR(MEDIAN(d.t), -1)", -1.0),
                // "3" + 1: an operator reads numeric text
                ("B11", "=INDEX(d.t, 2) + 1", 4.0),
                // typed as an argument, "3" is 3
                ("B12", "=SUM(\"3\", 1)", 4.0),
                ("B13", "=IFERROR(SUM(\"x\", 1), -1)", -1.0),
                ("B14", "=COUNT(\"3\", 1)", 2.0),
                // in an array constant, "3" is text
                ("B15", "=SUM({1,\"3\",2})", 3.0),
                ("B16", "=COUNT({1,\"3\",2})", 2.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// e: columns of three equal texts each
        #[test]
        fn columns_of_one_kind_of_text() {
            let model = "e:\n  empty: [\"\", \"\", \"\"]\n  zero: [\"0\", \"0\", \"0\"]\n  neg: [\"-2\", \"-2\", \"-2\"]\n  sp: [\" 5 \", \" 5 \", \" 5 \"]\n  pct: [\"50%\", \"50%\", \"50%\"]\n  dt: [\"2026-01-15\", \"2026-01-15\", \"2026-01-15\"]\n  lz: [\"010\", \"010\", \"010\"]\n  one: [\"3\", \"3\", \"3\"]\n";
            let cases = [
                ("B17", "=SUM(e.empty)", 0.0),
                // "" + 1 is #VALUE!
                ("B18", "=IFERROR(INDEX(e.empty, 1) + 1, -1)", -1.0),
                ("B19", "=SUM(e.zero)", 0.0),
                ("B19", "=COUNT(e.zero)", 0.0),
                ("B20", "=SUM(e.neg)", 0.0),
                ("B20", "=INDEX(e.neg, 1) * 3", -6.0),
                // unsure: Excel's operator reads " 5 " as 5
                ("B21", "=INDEX(e.sp, 1) + 1", 6.0),
                ("B22", "=SUM(e.sp)", 0.0),
                ("B23", "=INDEX(e.pct, 1) + 1", 1.5),
                ("B24", "=SUM(e.pct)", 0.0),
                // unsure: 2026-01-15 is day 46037
                ("B26", "=INDEX(e.dt, 1) + 0", 46037.0),
                ("B27", "=INDEX(e.lz, 1) + 1", 11.0),
                ("B28", "=SUM(e.lz)", 0.0),
                ("B29", "=SUM(e.one)", 0.0),
                ("B29", "=COUNT(e.one)", 0.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// d: n 4, 1, 7; m big, 1, big; tx "4", "1", "7"
        #[test]
        fn formula_columns_of_text() {
            let model =
                "d:\n  n: [4, 1, 7]\n  m: '=IF(n > 3, \"big\", n)'\n  tx: '=TEXT(n, \"0\")'\n";
            let cases = [
                ("B44", "=SUM(d.m)", 1.0),
                ("B45", "=COUNT(d.m)", 1.0),
                ("B46", "=COUNTA(d.m)", 3.0),
                ("B47", "=AVERAGE(d.m)", 1.0),
                ("B48", "=MAX(d.m)", 1.0),
                ("B48", "=MIN(d.m)", 1.0),
                ("B49", "=SUM(d.tx)", 0.0),
                ("B49", "=COUNT(d.tx)", 0.0),
                // 4 + 1 + 7
                ("B50", "=SUM(d.tx, d.n)", 12.0),
                ("B51", "=IFERROR(AVERAGE(d.tx), -1)", -1.0),
                // unsure: text is 0 in SUMPRODUCT
                ("B52", "=SUMPRODUCT(d.n, d.tx)", 0.0),
                // -- turns "4", "1", "7" into numbers
                ("B53", "=SUMPRODUCT(--d.tx)", 12.0),
                // 4 * 0 + 1 * 1 + 7 * 0
                ("B54", "=SUMPRODUCT(d.n * 1, d.m)", 1.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// c: t "3", "5", "1", x; n 3, 5, 1, 9; v 10, 20, 30, 40
        #[test]
        fn criteria_over_numeric_text() {
            let model =
                "c:\n  t: [\"3\", \"5\", \"1\", \"x\"]\n  n: [3, 5, 1, 9]\n  v: [10, 20, 30, 40]\n";
            let cases = [
                ("B55", "=COUNTIF(c.n, \">2\")", 3.0),
                ("B56", "=COUNTIF(c.t, \">2\")", 0.0),
                // unsure: the criterion 3 meets the text "3"
                ("B57", "=COUNTIF(c.t, 3)", 1.0),
                ("B58", "=SUMIF(c.t, \">2\", c.v)", 0.0),
                // 10 + 20 + 40
                ("B59", "=SUMIF(c.n, \">2\", c.v)", 70.0),
                // unsure
                ("B60", "=SUMIF(c.t, 3, c.v)", 10.0),
                ("B61", "=IFERROR(AVERAGEIF(c.t, \">2\", c.v), -1)", -1.0),
                ("B62", "=AVERAGEIF(c.n, \">2\", c.v)", 70.0 / 3.0),
                ("B63", "=SUMIF(c.t, \">2\")", 0.0),
                ("B64", "=COUNTIF(c.t, \"x\")", 1.0),
                // rows 1 and 2: "3" and "5" are not x, and 3 and 5 are above 2
                ("B65", "=COUNTIFS(c.t, \"<>x\", c.n, \">2\")", 2.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }
    }

    #[test]
    fn a_logical_value_is_no_number_in_a_range() {
        assert_eq!(range_number(&Value::Number(2.5)), Some(2.5));
        assert_eq!(
            range_number(&Value::Text("2026-01-01".into())),
            Some(46023.0)
        );
        for value in [
            Value::Boolean(true),
            Value::Boolean(false),
            // text that reads as a number is still text (E-RANGE-NUMERIC-TEXT)
            Value::Text("3".into()),
            Value::Text(" 5 ".into()),
            Value::Text("x".into()),
            Value::Null,
        ] {
            assert_eq!(range_number(&value), None, "{value:?}");
        }
    }
}
