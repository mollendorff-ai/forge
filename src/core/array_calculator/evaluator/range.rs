//! The values of a range or an array, as Excel's aggregates read them.
//!
//! `SUM`, `COUNT`, `AVERAGE`, `MAX`, `STDEV`, `PERCENTILE`, `IRR`, `CORREL`,
//! the sum range of `SUMIF` and the other functions that read numbers from a
//! range count only its numbers: "If an argument is an array or reference,
//! only numbers in that array or reference are counted. Empty cells, logical
//! values, or text in the array or reference are ignored" (Excel's
//! documentation of `COUNT`; the same words on `SUM`, `AVERAGE`, `STDEV` and
//! the others). A date written as text is the number it stands for (ADR-054,
//! ADR-060). Typed into the list, a logical value or numeric text counts:
//! that half is `typed.rs` (roadmap E-RANGE-BOOLEANS-AND-TEXT).

use super::{date_serial, Value};

/// The number an element of a range or an array stands for: a number, or a
/// date as its day number. `None` for a logical value, any other text, an
/// empty cell, and anything else.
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
    //! `LibreOffice` has no logical type and counts TRUE as 1.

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
        close("COUNT(t.n, t.b, t.t)", 3.0);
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
    fn a_text_column_has_no_numbers_not_even_numeric_text() {
        close("SUM(t.t)", 0.0);
        close("COUNT(t.t)", 0.0);
        refused("AVERAGE(t.t)");
        close("MAX(t.t)", 0.0);
        refused("MEDIAN(t.t)");
        refused("STDEV(t.t)");
        refused("VAR(t.t)");
        refused("PERCENTILE(t.t, 0.5)");
        // 1 and 2; TRUE and "1" are left out
        close("SUM(t.m)", 3.0);
        close("COUNT(t.m)", 2.0);
        close("AVERAGE(t.m)", 1.5);
    }

    #[test]
    fn an_array_constant_keeps_only_its_numbers() {
        // 1 + 2
        close("SUM({1,TRUE,2})", 3.0);
        close("COUNT({1,TRUE,2})", 2.0);
        close("SUM({1,\"5\",2})", 3.0);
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
    fn irr_leaves_a_logical_flow_out() {
        // -100 then 110: 10%, the TRUE left out as Excel's IRR page says
        close("IRR({-100,TRUE,110})", 0.1);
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
        // TRUE is no 1, and "3" is no number to compare with 2
        close("COUNTIF(t.b, 1)", 0.0);
        close("COUNTIF(t.b, \">0\")", 0.0);
        close("COUNTIF(t.t, \">2\")", 0.0);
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

    /// Blind cases (ADR-090): written by a fresh agent from the item and
    /// Excel's documentation alone, each figure worked by hand in its
    /// comment. Three it marked unsure (COUNTIF of the text "3" or "0"
    /// against the criterion 3, "3" or 0) are a question for the maintainer.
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
            let number = match &got {
                Ok(Value::Text(date)) => super::super::super::date_serial(date),
                Ok(Value::Number(n)) => Some(*n),
                _ => None,
            };
            assert!(
                number.is_some_and(|n| (n - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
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

    #[test]
    fn only_numbers_and_dates_are_numbers_in_a_range() {
        assert_eq!(range_number(&Value::Number(2.5)), Some(2.5));
        assert_eq!(
            range_number(&Value::Text("2026-01-01".into())),
            Some(46023.0)
        );
        for value in [
            Value::Boolean(true),
            Value::Boolean(false),
            Value::Text("3".into()),
            Value::Text("x".into()),
            Value::Null,
            Value::Array(vec![Value::Number(1.0)].into()),
        ] {
            assert_eq!(range_number(&value), None, "{value:?}");
        }
    }
}
