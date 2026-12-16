//! Boolean operations: AND, OR, NOT, XOR
//!
//! Functions: AND, OR, NOT, XOR

use crate::core::array_calculator::evaluator::typed::is_typed;
use crate::core::array_calculator::evaluator::{
    evaluate, require_args, EvalContext, EvalError, Expr, Value,
};

/// The logical values an argument gives: a number is TRUE unless it is 0, a
/// logical value is itself and a date is TRUE. As Excel's AND, OR and XOR pages say, text and
/// empty cells in a range or an array are left out, so the list may be empty.
/// A value typed into the call is read as it is, but typed text only when it
/// is TRUE or FALSE (or a date): any other is left out too, as the
/// maintainer's Excel gives (`validation/sweep/excel_asked.py`, logical rows
/// 32 to 37; E-LOGICAL-TYPED-TEXT).
fn logical_values(arg: &Expr, ctx: &EvalContext) -> Result<Vec<bool>, EvalError> {
    // Evaluated first: which argument a call hands on is known once it ran
    let evaluated = evaluate(arg, ctx)?;
    let typed = is_typed(arg, ctx);
    Ok(match evaluated {
        Value::Array(items) => items.iter().filter_map(reading).collect(),
        Value::Text(text) if typed => super::conditionals::text_condition(&text)
            .into_iter()
            .collect(),
        value if typed => vec![value.is_truthy()],
        value => reading(&value).into_iter().collect(),
    })
}

/// A number or a logical value as TRUE or FALSE, and a date as its day
/// number, which is TRUE (ADR-054: a date cell is a number in Excel); other
/// text and empty cells give none
fn reading(value: &Value) -> Option<bool> {
    match value {
        Value::Number(_) | Value::Boolean(_) => Some(value.is_truthy()),
        // A date's day number is 61 or more, never 0
        Value::Text(text) => {
            crate::core::array_calculator::evaluator::excel_date_serial(text).map(|_| true)
        },
        _ => None,
    }
}

/// The error of a call whose arguments gave no logical value
fn no_logical_value(name: &str) -> EvalError {
    EvalError::new(format!(
        "#VALUE!: {name} found no logical value: its arguments are text other than TRUE or FALSE, or empty cells"
    ))
}

/// Evaluate AND function - returns TRUE if all arguments are truthy
pub fn eval_and(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let mut read = false;
    for arg in args {
        let values = logical_values(arg, ctx)?;
        if values.contains(&false) {
            return Ok(Value::Boolean(false));
        }
        read |= !values.is_empty();
    }
    if read {
        Ok(Value::Boolean(true))
    } else {
        Err(no_logical_value("AND"))
    }
}

/// Evaluate OR function - returns TRUE if any argument is truthy
pub fn eval_or(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let mut read = false;
    for arg in args {
        let values = logical_values(arg, ctx)?;
        if values.contains(&true) {
            return Ok(Value::Boolean(true));
        }
        read |= !values.is_empty();
    }
    if read {
        Ok(Value::Boolean(false))
    } else {
        Err(no_logical_value("OR"))
    }
}

/// Evaluate NOT function - returns the logical negation
pub fn eval_not(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 1)?;
    let val = super::super::error_item::holding(&args[0], ctx)?;
    if let Value::Array(items) = &val {
        if items.len() != 1 {
            // Each item's own answer, its error kept (ADR-093)
            return Ok(Value::Array(
                items
                    .iter()
                    .map(|item| {
                        super::super::error_item::kept(
                            super::conditionals::condition(name, item)
                                .map(|holds| Value::Boolean(!holds)),
                        )
                    })
                    .collect::<Vec<_>>()
                    .into(),
            )
            .shaped_like(items));
        }
    }
    // NOT of an error is that error, in Excel too
    let val = super::super::error_item::met(val, super::super::error_item::AGGREGATE)?;
    Ok(Value::Boolean(!super::conditionals::condition(name, &val)?))
}

/// Evaluate XOR function - returns TRUE if an odd number of arguments are TRUE
pub fn eval_xor(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let mut read = false;
    let mut true_count = 0_usize;
    for arg in args {
        let values = logical_values(arg, ctx)?;
        read |= !values.is_empty();
        true_count += values.iter().filter(|value| **value).count();
    }
    if read {
        Ok(Value::Boolean(true_count % 2 == 1))
    } else {
        Err(no_logical_value("XOR"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use super::*;
    use crate::core::array_calculator::evaluator::tests::array_ctx;

    // A text handed on by IF is typed in when it is the branch's own text
    // and a reference to a cell holding text when it is the cell: left out
    // either way, as it is no TRUE or FALSE (Excel's AND page, and the
    // maintainer's Excel for typed text, AND("x") #VALUE!). The branch is
    // read once, in the call.
    #[test]
    fn a_chosen_text_is_typed_or_a_reference_by_its_branch() {
        use super::super::super::tests::table;
        let ctx = table(&[("s", vec![Value::Text("x".to_string())])]);
        assert!(eval("AND(IF(1=1, \"x\", INDEX(t.s, 1)))", &ctx)
            .unwrap_err()
            .message
            .starts_with("#VALUE!"));
        for (formula, expected) in [
            ("AND(TRUE, IF(1=1, \"x\", INDEX(t.s, 1)))", true),
            ("AND(TRUE, IF(1=2, \"x\", INDEX(t.s, 1)))", true),
            ("OR(FALSE, IF(CHOOSE(1, TRUE, FALSE), \"x\", 1))", false),
        ] {
            assert_eq!(
                eval(formula, &ctx),
                Ok(Value::Boolean(expected)),
                "{formula}"
            );
        }
    }

    #[test]
    fn test_logical() {
        let ctx = EvalContext::new();
        assert_eq!(eval("AND(1, 1, 1)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("AND(1, 0, 1)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("OR(0, 0, 1)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("NOT(0)", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_logical_and_edge_cases() {
        let ctx = EvalContext::new();
        // AND(TRUE, TRUE) = TRUE
        assert_eq!(
            eval("AND(TRUE(), TRUE())", &ctx).unwrap(),
            Value::Boolean(true)
        );
        // AND(TRUE, FALSE) = FALSE
        assert_eq!(eval("AND(1, 0)", &ctx).unwrap(), Value::Boolean(false));
        // AND(1, 1) = TRUE (nonzero as true)
        assert_eq!(eval("AND(1, 1)", &ctx).unwrap(), Value::Boolean(true));
        // AND(1, 0) = FALSE (zero as false)
        assert_eq!(eval("AND(1, 0)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_logical_or_edge_cases() {
        let ctx = EvalContext::new();
        // OR(FALSE, FALSE) = FALSE
        assert_eq!(eval("OR(0, 0)", &ctx).unwrap(), Value::Boolean(false));
        // OR(TRUE, FALSE) = TRUE
        assert_eq!(eval("OR(1, 0)", &ctx).unwrap(), Value::Boolean(true));
        // OR(0, 1) = TRUE
        assert_eq!(eval("OR(0, 1)", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_logical_not_edge_cases() {
        let ctx = EvalContext::new();
        // NOT(FALSE) = TRUE
        assert_eq!(eval("NOT(0)", &ctx).unwrap(), Value::Boolean(true));
        // NOT(TRUE) = FALSE
        assert_eq!(eval("NOT(1)", &ctx).unwrap(), Value::Boolean(false));
        // NOT(0) = TRUE
        assert_eq!(eval("NOT(0)", &ctx).unwrap(), Value::Boolean(true));
        // NOT(1) = FALSE
        assert_eq!(eval("NOT(1)", &ctx).unwrap(), Value::Boolean(false));
        // NOT(5) = FALSE (any nonzero is truthy)
        assert_eq!(eval("NOT(5)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_xor() {
        let ctx = EvalContext::new();
        // XOR returns TRUE if odd number of TRUE values
        assert_eq!(eval("XOR(1, 0, 0)", &ctx).unwrap(), Value::Boolean(true)); // 1 true
        assert_eq!(eval("XOR(1, 1, 0)", &ctx).unwrap(), Value::Boolean(false)); // 2 true
        assert_eq!(eval("XOR(1, 1, 1)", &ctx).unwrap(), Value::Boolean(true)); // 3 true
        assert_eq!(eval("XOR(0, 0, 0)", &ctx).unwrap(), Value::Boolean(false)); // 0 true
    }

    #[test]
    fn test_logical_functions_with_arrays() {
        let ctx = array_ctx();
        assert_eq!(eval("AND(p.a > 0)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("AND(p.a > 1)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("OR(p.a > 2)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("OR(p.a > 3)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("XOR(p.a > 1)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(
            eval("SUM(NOT(p.a > 1) * p.b)", &ctx).unwrap(),
            Value::Number(10.0)
        );
    }

    /// An error in any argument is the function's error; `AND` and `OR`
    /// read every argument when none decides them early
    #[test]
    fn an_error_in_any_argument_is_the_error() {
        use super::super::super::tests::each_argument;
        each_argument("AND", &[("1", None), ("TRUE", None)]);
        each_argument("OR", &[("0", None), ("FALSE", None)]);
        each_argument("XOR", &[("1", None), ("0", None)]);
        each_argument("NOT", &[("1", None)]);
    }

    /// One value in an array is that value; more are negated one by one
    #[test]
    fn not_of_an_array() {
        let ctx = EvalContext::new();
        assert_eq!(eval("NOT({TRUE})", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(
            eval("NOT({TRUE, 0})", &ctx).unwrap(),
            Value::Array(crate::core::array_calculator::evaluator::Grid::row(vec![
                Value::Boolean(false),
                Value::Boolean(true)
            ]))
        );
    }

    // Excel's AND, OR and XOR pages: text and empty cells in a range are
    // ignored, and a range with no logical value is #VALUE!. The figures are
    // those pages' (LibreOffice 26.2 and Gnumeric 1.12 agree), on
    // g: {a: [1, null, 3], t: ['', 'x', 'y']}
    fn g() -> EvalContext {
        use crate::core::array_calculator::evaluator::tests::{table, texts};
        let mut ctx = table(&[(
            "a",
            vec![Value::Number(1.0), Value::Null, Value::Number(3.0)],
        )]);
        ctx.tables
            .get_mut("t")
            .unwrap()
            .insert("t".to_string(), texts(&["", "x", "y"]).into());
        ctx
    }

    fn refused(formula: &str) -> bool {
        eval(formula, &g()).is_err_and(|e| e.message.starts_with("#VALUE!"))
    }

    #[test]
    fn a_range_leaves_out_its_empty_cells() {
        let ctx = g();
        assert_eq!(eval("AND(t.a)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("OR(t.a)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("XOR(t.a)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("AND(t.a, 0)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn a_range_leaves_out_its_text() {
        let ctx = g();
        assert_eq!(eval("AND(t.t, TRUE)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("OR(t.t, FALSE)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("XOR(t.t, TRUE)", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn a_range_with_no_logical_value_is_a_value_error() {
        assert!(refused("AND(t.t)"));
        assert!(refused("OR(t.t)"));
        assert!(refused("XOR(t.t)"));
        assert!(refused("AND(t.t, t.t)"));
        // One empty cell is no logical value either
        assert!(refused("AND(t.a[1])"));
        assert!(refused("OR(t.a[1])"));
        assert!(refused("XOR(t.a[1])"));
    }

    #[test]
    fn a_value_typed_into_the_call_is_read_as_it_is() {
        let ctx = EvalContext::new();
        assert_eq!(eval("AND(1, 0)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("OR(0, 0)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("XOR(TRUE, 1)", &ctx).unwrap(), Value::Boolean(false));
        // A typed text that is not TRUE or FALSE is left out, as a text in a
        // range is: the maintainer's Excel, AND(TRUE,"x") TRUE and
        // OR(FALSE,"x") FALSE (excel_asked.py, rows 33 and 34)
        assert_eq!(
            eval("AND(\"a\", TRUE)", &ctx).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            eval("OR(\"a\", FALSE)", &ctx).unwrap(),
            Value::Boolean(false)
        );
    }

    /// Cases written blind (ADR-090) by a fresh agent from Excel's pages for
    /// AND, OR and XOR alone: each is the formula, the figure Excel's rules
    /// give, and the agent's reason. Cases 61 to 64 (text typed into the
    /// call) are left to the maintainer's Excel.
    mod blind {
        use super::super::super::super::tests::eval;
        use super::*;

        fn data() -> EvalContext {
            use crate::core::array_calculator::evaluator::tests::numbers;
            let num = |v: &[f64]| -> Vec<Value> { numbers(v) };
            let text = |v: &[&str]| -> Vec<Value> {
                v.iter().map(|s| Value::Text((*s).to_string())).collect()
            };
            let columns: Vec<(&str, Vec<Value>)> = vec![
                (
                    "a",
                    vec![Value::Number(1.0), Value::Null, Value::Number(3.0)],
                ),
                ("n", num(&[1.0, 2.0, 3.0])),
                ("t", text(&["", "x", "y"])),
                ("z", num(&[0.0, 0.0, 0.0])),
                ("e", vec![Value::Null, Value::Null, Value::Null]),
                (
                    "b",
                    vec![
                        Value::Boolean(true),
                        Value::Boolean(false),
                        Value::Boolean(true),
                    ],
                ),
                ("m", num(&[-1.0, -2.5, -0.0001])),
                (
                    "k",
                    vec![
                        Value::Number(0.0),
                        Value::Text("x".to_string()),
                        Value::Null,
                    ],
                ),
                (
                    "w",
                    vec![
                        Value::Number(1.0),
                        Value::Text("x".to_string()),
                        Value::Null,
                    ],
                ),
            ];
            let mut ctx = EvalContext::new();
            ctx.tables.insert(
                "g".to_string(),
                columns
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v.into()))
                    .collect(),
            );
            ctx
        }

        #[test]
        fn the_cases_written_blind() {
            let ctx = data();
            let cases: [(&str, &str); 60] = [
                // 1: Empty cell ignored (R2); 1 and 3 are non-zero (R1).
                ("AND(g.a)", "TRUE"),
                // 2: Empty ignored; 1 is TRUE.
                ("OR(g.a)", "TRUE"),
                // 3: Empty ignored; two TRUE values (1, 3), even count (R5).
                ("XOR(g.a)", "FALSE"),
                // 4: Only empty cells, all ignored, no logical value (R3).
                ("AND(g.e)", "#VALUE!"),
                // 5: Same (R3).
                ("OR(g.e)", "#VALUE!"),
                // 6: Same (R3).
                ("XOR(g.e)", "#VALUE!"),
                // 7: Only text (the '' too), all ignored (R2, R3).
                ("AND(g.t)", "#VALUE!"),
                // 8: Same.
                ("OR(g.t)", "#VALUE!"),
                // 9: Same.
                ("XOR(g.t)", "#VALUE!"),
                // 10: Range contributes nothing; TRUE is the only value.
                ("OR(g.t, TRUE)", "TRUE"),
                // 11: Text range ignored, does not make AND false; only TRUE remains.
                ("AND(g.t, TRUE)", "TRUE"),
                // 12: Only value is FALSE.
                ("AND(g.t, FALSE)", "FALSE"),
                // 13: One TRUE, odd (R5).
                ("XOR(g.t, TRUE)", "TRUE"),
                // 14: Two arguments, neither holds a logical value (R3).
                ("AND(g.e, g.t)", "#VALUE!"),
                // 15: Non-zero number (R1).
                ("AND(5)", "TRUE"),
                // 16: Zero is FALSE (R1).
                ("AND(0)", "FALSE"),
                // 17: Zero is FALSE; a zero is a value, not #VALUE!.
                ("OR(0)", "FALSE"),
                // 18: Zero TRUE values, even.
                ("XOR(0)", "FALSE"),
                // 19: Negative is non-zero (R1).
                ("AND(-1)", "TRUE"),
                // 20: All negatives, all non-zero, including -0.0001.
                ("AND(g.m)", "TRUE"),
                // 21: Three TRUE values, odd.
                ("XOR(g.m)", "TRUE"),
                // 22: Very large number is non-zero.
                ("AND(1E+300)", "TRUE"),
                // 23: Two TRUE, even.
                ("XOR(1E+308, 1E+308)", "FALSE"),
                // 24: 0.5 is non-zero (no rounding to an integer).
                ("AND(0.5)", "TRUE"),
                // 25: 0.5 is TRUE.
                ("OR(0.5, 0)", "TRUE"),
                // 26: One TRUE.
                ("XOR(0.5)", "TRUE"),
                // 27: The 0 element is FALSE.
                ("AND({1,0,2})", "FALSE"),
                // 28: 1 is TRUE.
                ("OR({1,0,2})", "TRUE"),
                // 29: Two TRUE elements, even.
                ("XOR({1,0,2})", "FALSE"),
                // 30: Three TRUE elements, odd.
                ("XOR({1,1,1})", "TRUE"),
                // 31: Zeros are values (FALSE), not ignored.
                ("AND({0,0})", "FALSE"),
                // 32: Comparison gives {TRUE,TRUE,TRUE}.
                ("AND(g.n > 0)", "TRUE"),
                // 33: {FALSE,TRUE,TRUE}.
                ("AND(g.n > 1)", "FALSE"),
                // 34: {FALSE,FALSE,FALSE}; logical values exist so not #VALUE!.
                ("OR(g.n > 3)", "FALSE"),
                // 35: {FALSE,FALSE,TRUE}.
                ("OR(g.n > 2)", "TRUE"),
                // 36: Two TRUE, even.
                ("XOR(g.n > 1)", "FALSE"),
                // 37: One TRUE, odd.
                ("XOR(g.n > 2)", "TRUE"),
                // 38: Range gives TRUE, TRUE; typed 0 is FALSE.
                ("AND(g.a, 0)", "FALSE"),
                // 39: Range all FALSE; typed 1 TRUE.
                ("OR(g.z, 1)", "TRUE"),
                // 40: 1, 3, TRUE: three TRUE, odd (parity counts across arguments).
                ("XOR(g.a, TRUE)", "TRUE"),
                // 41: 3 TRUE from g.n + 2 from g.a = 5, odd.
                ("XOR(g.n, g.a)", "TRUE"),
                // 42: 3 + 3 = 6, even.
                ("XOR(g.n, g.n)", "FALSE"),
                // 43: Zeros are numbers, so logical values exist; all FALSE (not #VALUE!).
                ("AND(g.z)", "FALSE"),
                // 44: Same.
                ("OR(g.z)", "FALSE"),
                // 45: Zero TRUE, even.
                ("XOR(g.z)", "FALSE"),
                // 46: Text and empty ignored; only value is 0.
                ("OR(g.k)", "FALSE"),
                // 47: Text and empty ignored; only value is 1.
                ("AND(g.w)", "TRUE"),
                // 48: One TRUE (the 1), odd.
                ("XOR(g.w, g.k)", "TRUE"),
                // 49: Contains FALSE.
                ("AND(g.b)", "FALSE"),
                // 50: Contains TRUE.
                ("OR(g.b)", "TRUE"),
                // 51: Two TRUE, even.
                ("XOR(g.b)", "FALSE"),
                // 52: Two TRUE, even.
                ("XOR(TRUE, TRUE)", "FALSE"),
                // 53: One TRUE.
                ("XOR(TRUE, FALSE)", "TRUE"),
                // 54: Zero TRUE.
                ("XOR(FALSE, FALSE)", "FALSE"),
                // 55: Single empty cell ignored; TRUE remains.
                ("OR(g.a[1], TRUE)", "TRUE"),
                // 56: In Excel a reference to one empty cell is ignored, leaving nothing (R3). Holds only if Forge treats g.a[1] as a reference; if it passes a value, see note.
                ("AND(g.a[1])", "#VALUE!"),
                // 57: Reference to a text cell ("x") ignored, nothing left (R3). Same caveat as 56.
                ("AND(g.t[1])", "#VALUE!"),
                // 58: Errors propagate (R4), even though FALSE alone decides.
                ("AND(1/0, FALSE)", "#DIV/0!"),
                // 59: Array of errors propagates (R4).
                ("OR(g.n / 0)", "#DIV/0!"),
                // 60: Error propagates before the "no value" check.
                ("XOR(g.t, 1/0)", "#DIV/0!"),
            ];
            for (formula, expected) in cases {
                let got = eval(formula, &ctx);
                match expected {
                    "TRUE" => assert_eq!(got.unwrap(), Value::Boolean(true), "{formula}"),
                    "FALSE" => assert_eq!(got.unwrap(), Value::Boolean(false), "{formula}"),
                    "#VALUE!" => assert!(
                        got.is_err_and(|e| e.message.starts_with("#VALUE!")),
                        "{formula}"
                    ),
                    _ => assert!(got.is_err(), "{formula}"),
                }
            }
        }
    }

    /// E-LOGICAL-TYPED-TEXT: AND, OR and XOR leave out typed text that is
    /// not TRUE or FALSE, as they leave out a range's text, and give #VALUE!
    /// when no logical value is left. The maintainer's Excel for iPhone,
    /// 2026-12-12 (`validation/sweep/excel_asked.py`, rows 32 to 37):
    /// AND("x") #VALUE!, AND(TRUE,"x") TRUE, OR(FALSE,"x") FALSE,
    /// AND("TRUE") TRUE, AND("1") #VALUE!, XOR("TRUE",TRUE) FALSE
    #[test]
    fn typed_text_is_left_out_unless_it_is_true_or_false() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::fails_with("AND(\"x\")", "#VALUE!");
        h::fails_with("AND(\"1\")", "#VALUE!");
        assert!(h::truth("AND(TRUE, \"x\")"));
        assert!(!h::truth("OR(FALSE, \"x\")"));
        assert!(h::truth("AND(\"TRUE\")"));
        assert!(!h::truth("XOR(\"TRUE\", TRUE)"));
    }

    /// A date in a range is a number in Excel, its day number, so AND, OR and
    /// XOR read it as TRUE (Excel's AND page: a number other than 0 is TRUE;
    /// ADR-054, decision 1: wherever a number is read, a date is its day
    /// number). 2024-01-15 is day 45306 and 2024-02-01 day 45323, by hand:
    /// the days from 1899-12-30, never 0. The figures, by that derivation:
    /// AND(t.d) TRUE where Forge gave #VALUE! (the dates read as text, left
    /// out), OR(t.d) TRUE, XOR(t.d) FALSE (two TRUE), XOR(t.d, TRUE) TRUE,
    /// AND(t.d, FALSE) FALSE. A text beside the dates is left out as before
    /// (AND(t.m) TRUE over 2024-01-15 and n/a), and so is text shaped like a
    /// date before 1900-03-01, which Excel cannot hold as a date and Forge
    /// keeps as text (OR(t.e) #VALUE! over 1899-12-31)
    #[test]
    fn a_date_in_a_range_is_its_day_number() {
        use super::super::super::tests::{table, texts};
        let mut ctx = table(&[("d", texts(&["2024-01-15", "2024-02-01"]))]);
        let t = ctx.tables.get_mut("t").unwrap();
        t.insert("m".to_string(), texts(&["2024-01-15", "n/a"]).into());
        t.insert("e".to_string(), texts(&["1899-12-31"]).into());
        for (formula, expected) in [
            ("AND(t.d)", true),
            ("OR(t.d)", true),
            ("XOR(t.d)", false),
            ("XOR(t.d, TRUE)", true),
            ("AND(t.d, FALSE)", false),
            ("AND(t.m)", true),
            ("XOR(t.m)", true),
        ] {
            assert_eq!(
                eval(formula, &ctx),
                Ok(Value::Boolean(expected)),
                "{formula}"
            );
        }
        assert!(eval("OR(t.e)", &ctx).is_err_and(|e| e.message.starts_with("#VALUE!")));
    }

    /// Text in a reference is left out, even "FALSE" or "TRUE": Excel's AND
    /// and OR pages, "if an array or reference argument contains text or
    /// empty cells, those values are ignored". Only text typed into the call
    /// is read as TRUE or FALSE
    #[test]
    fn text_in_a_reference_is_left_out_even_true_or_false() {
        use super::super::super::tests::table;
        let ctx = table(&[(
            "s",
            vec![
                Value::Text("FALSE".to_string()),
                Value::Text("TRUE".to_string()),
            ],
        )]);
        assert_eq!(
            eval("AND(TRUE, INDEX(t.s, 1))", &ctx),
            Ok(Value::Boolean(true))
        );
        assert_eq!(
            eval("OR(FALSE, INDEX(t.s, 2))", &ctx),
            Ok(Value::Boolean(false))
        );
    }
}
