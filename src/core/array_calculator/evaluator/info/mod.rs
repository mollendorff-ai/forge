//! Information functions: IS*, NA, TYPE, N

mod formula;

use super::typed::is_typed;
use super::{evaluate, is_na_error, require_args, EvalContext, EvalError, Expr, Value};
use crate::core::precision::same;
pub(super) use formula::holds_formula;
use formula::{chosen, formula_in, Choice};

/// Whether `arg` gives text, whatever its value's shape: text typed in the
/// formula (a text or an array constant), `&` and the functions that give
/// text. Its text stays text, a date's shape or not, as in Excel:
/// `N("2024-01-15")` 0, `ISTEXT(DATE(2024,1,15) & "")` TRUE (E-DATE-TYPE-AND-
/// ISNUMBER's blind cases)
fn typed_text(arg: &Expr) -> bool {
    match arg {
        Expr::Text(_) | Expr::Array { .. } => true,
        Expr::BinaryOp { op, .. } => op == "&",
        Expr::FunctionCall { name, .. } => matches!(
            name.to_uppercase().as_str(),
            "CONCAT"
                | "CONCATENATE"
                | "TEXTJOIN"
                | "LEFT"
                | "RIGHT"
                | "MID"
                | "UPPER"
                | "LOWER"
                | "TRIM"
                | "REPT"
                | "TEXT"
                | "SUBSTITUTE"
                | "REPLACE"
                | "ADDRESS"
        ),
        _ => false,
    }
}

/// Whether `value`, the value of `arg`, is a date: a date's text that was
/// not typed in the formula. A date is a number in Excel, so ISNUMBER of it
/// is TRUE, ISTEXT FALSE and TYPE 1 (the maintainer's Excel, 2026-12-13;
/// E-DATE-TYPE-AND-ISNUMBER)
fn is_a_date(value: &Value, arg: &Expr) -> bool {
    !typed_text(arg)
        && matches!(value, Value::Text(text) if super::excel_date_serial(text).is_some())
}

/// Try to evaluate an info function. Returns None if function not recognized.
/// ISNUMBER, ISTEXT, ISNONTEXT and ISLOGICAL: what kind of value `args[0]`
/// is, a date being a number; `None` for any other function
fn what_it_is(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "ISNUMBER" => {
            require_args(name, args, 1)?;
            Value::Boolean(match evaluate(&args[0], ctx) {
                Ok(Value::Number(_)) => true,
                Ok(value) => is_a_date(&value, &args[0]),
                Err(_) => false,
            })
        },

        "ISTEXT" => {
            require_args(name, args, 1)?;
            Value::Boolean(matches!(
                evaluate(&args[0], ctx),
                Ok(value @ Value::Text(_)) if !is_a_date(&value, &args[0])
            ))
        },

        "ISNONTEXT" => {
            require_args(name, args, 1)?;
            // Not ISTEXT: a number, a date, a logical value, an empty cell or
            // an error is no text (Excel's ISNONTEXT page)
            Value::Boolean(!matches!(
                evaluate(&args[0], ctx),
                Ok(value @ Value::Text(_)) if !is_a_date(&value, &args[0])
            ))
        },

        "ISLOGICAL" => {
            require_args(name, args, 1)?;
            Value::Boolean(matches!(evaluate(&args[0], ctx), Ok(Value::Boolean(_))))
        },

        _ => return Ok(None),
    };
    Ok(Some(result))
}

pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    if let Some(value) = what_it_is(name, args, ctx)? {
        return Ok(Some(value));
    }
    let result = match name {
        "ISBLANK" => {
            require_args(name, args, 1)?;
            // An IS function never fails: an error is FALSE here, as in Excel
            Value::Boolean(matches!(evaluate(&args[0], ctx), Ok(Value::Null)))
        },

        "ISERROR" => {
            require_args(name, args, 1)?;
            // Every error, #N/A among them; an empty cell is not one (ADR-059)
            Value::Boolean(evaluate(&args[0], ctx).is_err())
        },

        "ISERR" => {
            require_args(name, args, 1)?;
            // Every error but #N/A (Excel's IS functions page)
            Value::Boolean(matches!(evaluate(&args[0], ctx), Err(e) if !is_na_error(&e)))
        },

        "ISNA" => {
            require_args(name, args, 1)?;
            // #N/A only: NA() and a lookup that finds nothing
            Value::Boolean(matches!(evaluate(&args[0], ctx), Err(e) if is_na_error(&e)))
        },

        "ISEVEN" => {
            require_args(name, args, 1)?;
            let val = evaluate(&args[0], ctx)?
                .as_cell_number()
                .ok_or_else(|| EvalError::new("ISEVEN requires a number"))?;
            // The remainder of a float is exact, past 2^63 too
            Value::Boolean(val.trunc() % 2.0 == 0.0)
        },

        "ISODD" => {
            require_args(name, args, 1)?;
            let val = evaluate(&args[0], ctx)?
                .as_cell_number()
                .ok_or_else(|| EvalError::new("ISODD requires a number"))?;
            Value::Boolean(same((val.trunc() % 2.0).abs(), 1.0))
        },

        "ISREF" => {
            require_args(name, args, 1)?;
            // A name, a cell of a column or INDEX, OFFSET and INDIRECT's
            // result is a reference in Excel; a value that is typed or worked
            // out is not. An IS function never fails: a name that names
            // nothing (#NAME?) is FALSE
            Value::Boolean(
                chosen(&args[0], ctx, Choice::Read)
                    .is_some_and(|arg| evaluate(arg, ctx).is_ok() && !is_typed(arg, ctx)),
            )
        },

        "ISFORMULA" => {
            require_args(name, args, 1)?;
            // A value written in the formula is no reference: Excel refuses
            // =ISFORMULA(5) as a formula (the maintainer's Excel, 2026-12-13)
            if matches!(
                &args[0],
                Expr::Number(_) | Expr::Text(_) | Expr::Boolean(_) | Expr::Array { .. }
            ) {
                return Err(EvalError::new(
                    "#VALUE!: ISFORMULA needs a reference, a name or a cell, and a value written in the formula is none (Excel refuses such a formula)",
                ));
            }
            // A name that is no reference is #VALUE!, as Excel's page says
            Value::Boolean(formula_in(&args[0], ctx, Choice::Read).ok_or_else(|| {
                EvalError::new("#VALUE!: ISFORMULA needs a reference, and a LET or LAMBDA name bound to a value is none")
            })?)
        },

        "NA" => {
            require_args(name, args, 0)?;
            // #N/A, an error like any other: IFERROR, IFNA, ISERROR and ISNA
            // see it, and a formula that reads it fails, as in Excel (an empty
            // cell, Value::Null, is not an error: ADR-059)
            return Err(EvalError::new("#N/A: NA()"));
        },

        "TYPE" => {
            require_args(name, args, 1)?;
            // Excel TYPE function returns:
            // 1 = number (an empty cell too), 2 = text, 4 = logical, 16 = error, 64 = array
            // An array is 64, whatever its items hold (ADR-093)
            let type_num = match super::error_item::holding(&args[0], ctx) {
                // An item's error met where Excel may have answered
                Err(e) if super::error_item::unread(&e) => return Err(e),
                Ok(Value::Number(_) | Value::Null) => 1.0,
                Ok(value) if is_a_date(&value, &args[0]) => 1.0,
                Ok(Value::Text(_)) => 2.0,
                Ok(Value::Boolean(_)) => 4.0,
                Ok(Value::Array(_)) => 64.0,
                Err(_) | Ok(Value::Lambda { .. } | Value::Error(_)) => 16.0, // a Lambda has no Excel equivalent
            };
            Value::Number(type_num)
        },

        "N" => {
            require_args(name, args, 1)?;
            let val = evaluate(&args[0], ctx)?;
            // A number stays, TRUE is 1, a date is its day number (Excel's
            // N page: a date gives its serial number; ADR-054, decision 1),
            // and anything else is 0: FALSE, text, an empty cell. Text typed
            // in the formula is text, a date's shape or not, as in Excel
            // (N("2024-01-15") is 0). An array is read item by item
            // (each_item.rs) before it gets here.
            let num = match val {
                Value::Number(n) => n,
                Value::Boolean(true) => 1.0,
                Value::Text(text) if !typed_text(&args[0]) => {
                    super::excel_date_serial(&text).unwrap_or(0.0)
                },
                _ => 0.0,
            };
            Value::Number(num)
        },

        _ => return Ok(None),
    };

    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::super::tests::eval;
    use super::*;

    #[test]
    fn test_isnumber() {
        let ctx = EvalContext::new();
        assert_eq!(eval("ISNUMBER(5)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(
            eval("ISNUMBER(\"text\")", &ctx).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_istext() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("ISTEXT(\"hello\")", &ctx).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(eval("ISTEXT(123)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_islogical() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("ISLOGICAL(TRUE())", &ctx).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            eval("ISLOGICAL(FALSE())", &ctx).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(eval("ISLOGICAL(1)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_iseven() {
        let ctx = EvalContext::new();
        assert_eq!(eval("ISEVEN(4)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("ISEVEN(5)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("ISEVEN(0)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("ISEVEN(-2)", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_isodd() {
        let ctx = EvalContext::new();
        assert_eq!(eval("ISODD(5)", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("ISODD(4)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("ISODD(-3)", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_iserror() {
        let ctx = EvalContext::new();
        // Division by zero is an error
        assert_eq!(eval("ISERROR(1/0)", &ctx).unwrap(), Value::Boolean(true));
        // Valid expression is not an error
        assert_eq!(eval("ISERROR(1/2)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_iserror_edge_cases() {
        let ctx = EvalContext::new();

        // Edge case 10: ISERROR(1/0) = TRUE
        assert_eq!(eval("ISERROR(1/0)", &ctx).unwrap(), Value::Boolean(true));

        // Edge case 11: ISERROR(5) = FALSE
        assert_eq!(eval("ISERROR(5)", &ctx).unwrap(), Value::Boolean(false));

        // Additional edge cases for ISERROR
        // ISERROR with SQRT of negative = TRUE
        assert_eq!(
            eval("ISERROR(SQRT(-1))", &ctx).unwrap(),
            Value::Boolean(true)
        );

        // ISERROR with LOG of zero = TRUE
        assert_eq!(
            eval("ISERROR(LOG10(0))", &ctx).unwrap(),
            Value::Boolean(true)
        );

        // ISERROR with LN of zero = TRUE
        assert_eq!(eval("ISERROR(LN(0))", &ctx).unwrap(), Value::Boolean(true));

        // ISERROR with MOD by zero = TRUE
        assert_eq!(
            eval("ISERROR(MOD(5, 0))", &ctx).unwrap(),
            Value::Boolean(true)
        );

        // ISERROR with valid calculation = FALSE
        assert_eq!(
            eval("ISERROR(10 * 2)", &ctx).unwrap(),
            Value::Boolean(false)
        );

        // ISERROR with valid function call = FALSE
        assert_eq!(
            eval("ISERROR(SQRT(16))", &ctx).unwrap(),
            Value::Boolean(false)
        );

        // ISERROR with text = FALSE
        assert_eq!(
            eval("ISERROR(\"text\")", &ctx).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_na() {
        let ctx = EvalContext::new();
        // NA() is the error #N/A, not an empty value (ADR-059: an empty cell
        // is Null, and the two must differ for IFERROR and ISBLANK)
        let error = eval("NA()", &ctx).unwrap_err().to_string();
        assert!(error.contains("#N/A"), "{error}");
    }

    #[test]
    fn test_isna() {
        let ctx = EvalContext::new();
        // ISNA sees the #N/A of NA()
        assert_eq!(eval("ISNA(NA())", &ctx).unwrap(), Value::Boolean(true));
        // Regular number is not NA
        assert_eq!(eval("ISNA(5)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_iserror_detects_na() {
        let ctx = EvalContext::new();
        // ISERROR should detect NA() as an error (Excel-compatible behavior)
        // In Excel, #N/A is an error type and ISERROR returns TRUE for ALL errors
        assert_eq!(eval("ISERROR(NA())", &ctx).unwrap(), Value::Boolean(true));
        // Also test in IF context (common pattern)
        assert_eq!(
            eval("IF(ISERROR(NA()), 1, 0)", &ctx).unwrap(),
            Value::Number(1.0)
        );
    }

    #[test]
    fn test_isblank() {
        let ctx = EvalContext::new();
        // An error is not an empty cell (Excel: ISBLANK(NA()) is FALSE)
        assert_eq!(eval("ISBLANK(NA())", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("ISBLANK(0)", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("ISBLANK(\"\")", &ctx).unwrap(), Value::Boolean(false));
        // Empty string is not blank
    }

    #[test]
    fn test_type() {
        let ctx = EvalContext::new();
        assert_eq!(eval("TYPE(5)", &ctx).unwrap(), Value::Number(1.0)); // number
        assert_eq!(eval("TYPE(\"text\")", &ctx).unwrap(), Value::Number(2.0)); // text
        assert_eq!(eval("TYPE(TRUE())", &ctx).unwrap(), Value::Number(4.0)); // logical
    }

    #[test]
    fn test_n() {
        let ctx = EvalContext::new();
        assert_eq!(eval("N(5)", &ctx).unwrap(), Value::Number(5.0));
        assert_eq!(eval("N(TRUE())", &ctx).unwrap(), Value::Number(1.0));
        assert_eq!(eval("N(FALSE())", &ctx).unwrap(), Value::Number(0.0));
        assert_eq!(eval("N(\"text\")", &ctx).unwrap(), Value::Number(0.0));
    }

    #[test]
    fn test_isref() {
        let ctx = EvalContext::new();
        assert_eq!(eval("ISREF(5)", &ctx).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_isformula() {
        // The maintainer's Excel for iPhone refuses =ISFORMULA(5) as a
        // formula (2026-12-13: "There's a problem with this formula"): a
        // value is no reference, so Forge refuses it, with a message, where it
        // gave FALSE (E-ISFORMULA-OF-AN-UNKNOWN-NAME)
        let ctx = EvalContext::new();
        for formula in [
            "ISFORMULA(5)",
            "ISFORMULA(\"x\")",
            "ISFORMULA(TRUE)",
            "ISFORMULA({1,2})",
        ] {
            let got = eval(formula, &ctx).map_err(|e| e.to_string());
            assert!(
                matches!(&got, Err(e) if e.contains("ISFORMULA needs a reference")),
                "{formula}: {got:?}"
            );
        }
    }

    /// Fixes for what the generated cases found (ADR-062) that the engines cannot
    /// check: answers Forge gives on its own, with the reason, and the exact
    /// values where every engine loses digits.
    mod generated_cases {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::{EvalContext, Value};

        #[test]
        fn na_is_an_error_and_an_empty_cell_is_not() {
            h::is_exactly("TYPE(NA())", 16.0);
            assert_eq!(
                h::eval("ISBLANK(NA())", &EvalContext::new()).unwrap(),
                Value::Boolean(false)
            );
            h::fails_with("NA() + 1", "#N/A");
            h::is_exactly("IFNA(NA(), 5)", 5.0);
            h::fails_with("IFNA(1/0, 5)", "");
        }
    }

    /// Past 2^63 a float is even, as is every float from 2^53 on: the cast
    /// to an i64 stopped at its largest, an odd number, so ISEVEN(1E+20)
    /// was FALSE. The remainder of the float, as Gnumeric takes it.
    #[test]
    fn a_number_past_any_integer_is_even() {
        use crate::core::array_calculator::evaluator::tests as h;
        assert!(h::truth("ISEVEN(1E+20)"));
        assert!(!h::truth("ISODD(1E+20)"));
        assert!(h::truth("ISEVEN(1E+300)"));
        assert!(h::truth("ISEVEN(9007199254740993)"));
        assert!(h::truth("ISODD(-3.5)"));
        assert!(h::truth("ISEVEN(-2.5)"));
        assert!(h::truth("ISEVEN(-0.5)"));
        assert!(!h::truth("ISODD(4)"));
    }

    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::{
            each_argument, fails_with, is_exactly,
        };
        each_argument("ISEVEN", &[("2", Some("ISEVEN requires a number"))]);
        each_argument("ISODD", &[("3", Some("ISODD requires a number"))]);
        each_argument("N", &[("3", None)]);
        fails_with("NA(1)", "NA requires 0 argument(s), got 1");
        // An array is type 64
        is_exactly("TYPE({1, 2})", 64.0);
    }

    /// E-INFORMATION-OF-AN-ARRAY: ISNUMBER, ISTEXT, ISLOGICAL, ISBLANK and N
    /// read each value of an array, as Excel does. The maintainer's Excel
    /// for iPhone (2026-12-12, `validation/sweep/excel_asked.py` rows 44 and
    /// 45) gives ISNUMBER({1,2}) TRUE and N({1,2}) 1 in one cell, the first
    /// of the array each gives; the sums are Excel's rule worked by hand.
    mod of_an_array {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::{EvalContext, Value};

        /// The value of `out.x = formula` in a model, or why it has none
        fn cell(formula: &str) -> Result<f64, String> {
            let text = format!(
                "_forge_version: \"5.4.0\"\nout:\n  x: {{formula: \"={}\"}}\n",
                formula.replace('"', "\\\"")
            );
            let model =
                crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
                    .unwrap_or_default();
            let result = crate::core::array_calculator::ArrayCalculator::new(model)
                .calculate_all()
                .map_err(|e| e.to_string())?;
            Ok(result.scalars["out.x"].value.unwrap_or(f64::NAN))
        }

        /// A one-cell array formula in Excel shows the first answer; a
        /// scalar of Forge holds one value, so the first is taken with
        /// INDEX, and a scalar given the whole array is refused, as it is
        /// for MOD({1,2}, 2), never answered with one value in silence
        #[test]
        fn the_first_answer_is_the_maintainers_excel() {
            // TRUE is 1 in a cell of numbers
            assert_eq!(cell("IF(INDEX(ISNUMBER({1,2}), 1), 1, 0)"), Ok(1.0));
            assert_eq!(cell("INDEX(N({1,2}), 1)"), Ok(1.0));
            assert_eq!(cell("IF(INDEX(ISTEXT({\"a\",1}), 1), 1, 0)"), Ok(1.0));
            assert_eq!(cell("IF(INDEX(ISLOGICAL({TRUE,1}), 1), 1, 0)"), Ok(1.0));
            for formula in ["N({1,2})", "IF(ISNUMBER({1,2}), 1, 0)"] {
                let got = cell(formula);
                assert!(
                    matches!(&got, Err(e) if e.contains("returns 2 values")),
                    "{formula}: {got:?}"
                );
            }
        }

        #[test]
        fn each_value_is_read() {
            // 1 and 3 are numbers, "a" is not
            assert!(h::near(
                h::number("SUMPRODUCT(--ISNUMBER({1,\"a\",3}))"),
                2.0
            ));
            // 1 + 2
            assert!(h::near(h::number("SUM(N({1,2}))"), 3.0));
            // TRUE is 1, "a" and FALSE 0, 5 itself
            assert!(h::near(h::number("SUM(N({TRUE,\"a\",FALSE,5}))"), 6.0));
            // "a" and "b" are text
            assert!(h::near(
                h::number("SUMPRODUCT(--ISTEXT({\"a\",1,\"b\"}))"),
                2.0
            ));
            // TRUE and FALSE are logical
            assert!(h::near(
                h::number("SUMPRODUCT(--ISLOGICAL({TRUE,1,FALSE}))"),
                2.0
            ));
            assert_eq!(
                h::eval("ISNUMBER({1;\"a\"})", &EvalContext::new()),
                Ok(Value::Array(
                    vec![Value::Boolean(true), Value::Boolean(false)].into()
                ))
            );
            // TYPE reads the array whole: 64
            h::is_exactly("TYPE({1,2})", 64.0);
        }

        #[test]
        fn isblank_reads_each_cell_of_a_column() {
            let ctx = h::table(&[(
                "c",
                vec![Value::Number(1.0), Value::Null, Value::Text(String::new())],
            )]);
            // the empty cell alone; "" is text, not empty
            assert!(h::near(
                h::number_in("SUMPRODUCT(--ISBLANK(t.c))", &ctx),
                1.0
            ));
            assert!(h::near(
                h::number_in("SUMPRODUCT(--ISNUMBER(t.c))", &ctx),
                1.0
            ));
            assert!(h::near(h::number_in("SUM(N(t.c))", &ctx), 1.0));
        }
    }

    /// E-DATE-READ-AS-A-NUMBER, its N part: N of a date is its day number,
    /// as Excel's N page says (a date gives its serial number), the days
    /// since 1899-12-30. By hand: 2 days to 1900-01-01, then 124 years to
    /// 2024-01-01 of 365 days and 30 leap days (1904 to 2020; 1900 is none),
    /// 45290, so 2024-01-01 is 45292 and 2024-01-15 is 45306.
    mod n_of_a_date {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::Value;

        pub(super) fn calculated(text: &str) -> crate::types::ParsedModel {
            let model =
                crate::parser::parse_model_text("m.yaml", text, &std::collections::HashMap::new())
                    .unwrap_or_default();
            crate::core::array_calculator::ArrayCalculator::new(model)
                .calculate_all()
                .unwrap_or_default()
        }

        #[test]
        fn n_of_a_date_is_its_day_number() {
            h::is_exactly("N(DATE(2024,1,15))", 45306.0);
            h::is_exactly("N(DATE(2024,1,1))", 45292.0);
            // a number stays itself
            h::is_exactly("N(45306)", 45306.0);
            let ctx = h::table(&[(
                "d",
                vec![
                    Value::Text("2024-01-15".to_string()),
                    Value::Text("n/a".to_string()),
                ],
            )]);
            h::is_exactly_in("N(INDEX(t.d, 1))", &ctx, 45306.0);
            // text that is no date stays 0
            h::is_exactly_in("N(INDEX(t.d, 2))", &ctx, 0.0);
            h::is_exactly("N(\"2024-01\")", 0.0);
            // text typed in is text, as Excel's N page says: 0
            h::is_exactly("N(\"2024-01-15\")", 0.0);
            assert!(h::near(h::number("SUM(N({\"2024-01-15\",1}))"), 1.0));
            // a name bound to a date is that date
            h::is_exactly("LET(x, DATE(2024,1,15), N(x))", 45306.0);
        }

        #[test]
        fn n_of_a_date_scalar_and_a_date_column_in_a_model() {
            let result = calculated(
                "_forge_version: \"5.4.0\"\ninputs:\n  when: 2024-01-15\nout:\n  a: {formula: \"=N(inputs.when)\"}\n  b: {formula: \"=N(INDEX(g.d, 1))\"}\n  c: {formula: \"=N(DATE(2024,1,15))\"}\ng:\n  d: [2024-01-15, 2024-02-01]\n",
            );
            for name in ["out.a", "out.b", "out.c"] {
                assert_eq!(
                    result.scalars.get(name).and_then(|v| v.value),
                    Some(45306.0),
                    "{name}"
                );
            }
        }
    }

    /// E-DATE-TYPE-AND-ISNUMBER: a date is a number to ISNUMBER, ISTEXT and
    /// TYPE, as the maintainer's Excel for iPhone gives it (2026-12-13):
    /// ISNUMBER(DATE(2024,1,15)) TRUE, TYPE(DATE(2024,1,15)) 1 and
    /// ISTEXT(DATE(2024,1,15)) FALSE. Text typed in the formula stays text,
    /// as Excel's pages say: ISNUMBER("2024-01-15") FALSE, TYPE 2.
    mod a_date_is_a_number {
        use super::n_of_a_date::calculated;
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::Value;

        #[test]
        fn isnumber_istext_and_type_of_a_date_are_the_maintainers_excel() {
            assert!(h::truth("ISNUMBER(DATE(2024,1,15))"));
            assert!(!h::truth("ISTEXT(DATE(2024,1,15))"));
            h::is_exactly("TYPE(DATE(2024,1,15))", 1.0);
            // text made by & or a text function is text too, as in Excel's
            // N page (text gives 0): E-N-OF-TEXT-SHAPED-AS-A-DATE's first
            // and third cases
            h::is_exactly("N(\"2024-01-\" & \"15\")", 0.0);
            h::is_exactly("N(TEXT(DATE(2024,1,15), \"yyyy-mm-dd\"))", 0.0);
            assert!(h::truth("ISTEXT(LEFT(\"2024-01-15x\", 10))"));
            h::is_exactly("N(EDATE(DATE(2024,1,15), 1))", 45337.0);
            // text typed in is text
            assert!(!h::truth("ISNUMBER(\"2024-01-15\")"));
            assert!(h::truth("ISTEXT(\"2024-01-15\")"));
            h::is_exactly("TYPE(\"2024-01-15\")", 2.0);
            // a date column's cell, and each cell of the column
            let ctx = h::table(&[(
                "d",
                vec![
                    Value::Text("2024-01-15".to_string()),
                    Value::Text("n/a".to_string()),
                ],
            )]);
            assert_eq!(
                h::eval("ISNUMBER(INDEX(t.d, 1))", &ctx),
                Ok(Value::Boolean(true))
            );
            assert_eq!(
                h::eval("ISTEXT(INDEX(t.d, 1))", &ctx),
                Ok(Value::Boolean(false))
            );
            h::is_exactly_in("TYPE(INDEX(t.d, 1))", &ctx, 1.0);
            // text that is no date stays text
            assert_eq!(
                h::eval("ISTEXT(INDEX(t.d, 2))", &ctx),
                Ok(Value::Boolean(true))
            );
            h::is_exactly_in("TYPE(INDEX(t.d, 2))", &ctx, 2.0);
            assert!(h::near(
                h::number_in("SUMPRODUCT(--ISNUMBER(t.d))", &ctx),
                1.0
            ));
        }

        #[test]
        fn a_date_scalar_and_a_date_columns_cell_in_a_model() {
            let result = calculated(
                "_forge_version: \"5.4.0\"\ninputs:\n  when: 2024-01-15\nout:\n  a: {formula: \"=IF(ISNUMBER(inputs.when), 1, 0)\"}\n  b: {formula: \"=IF(ISTEXT(inputs.when), 1, 0)\"}\n  c: {formula: \"=TYPE(inputs.when)\"}\n  d: {formula: \"=IF(ISNUMBER(INDEX(g.d, 1)), 1, 0)\"}\n  e: {formula: \"=TYPE(INDEX(g.d, 2))\"}\ng:\n  d: [2024-01-15, 2024-02-01]\n",
            );
            for (name, expected) in [
                ("out.a", 1.0),
                ("out.b", 0.0),
                ("out.c", 1.0),
                ("out.d", 1.0),
                ("out.e", 1.0),
            ] {
                assert_eq!(
                    result.scalars.get(name).and_then(|v| v.value),
                    Some(expected),
                    "{name}"
                );
            }
        }
    }

    /// Blind cases (ADR-090), written by a fresh agent of another model from
    /// the four items and Excel's pages alone, each with its source as it
    /// wrote it, on its model ([`MODEL`](blind::MODEL)): inputs.price 10,
    /// inputs.calc a formula giving 20, inputs.when a date, and a table g of
    /// numbers, texts, a column with an empty cell, dates and a formula
    /// column. `#NAME?` is Forge's refusal of a name that names nothing
    /// (Unknown variable), `#DIV/0!` its "Division by zero".
    mod blind {
        use crate::types::ScalarKind;

        const MODEL: &str = "_forge_version: \"5.4.0\"\ninputs:\n  price: 10\n  calc: {formula: \"=inputs.price * 2\"}\n  when: 2024-01-15\ng:\n  b: [1, 2, 0]\n  t: [a, \"\", \"5\"]\n  e: [1, null, 3]\n  d: [2024-01-15, 2024-02-01, 2023-12-31]\n  k: \"=b * 1\"\n";

        /// The model of the blind cases of E-DATE-TYPE-AND-ISNUMBER: dates,
        /// a quoted date-shaped text, texts and numbers
        const DATE_MODEL: &str = "_forge_version: \"5.4.0\"\ninputs:\n  price: 10\n  when: 2024-01-15\n  label: \"2024-01-15\"\ng:\n  d: [2024-01-15, 2024-02-01, 2023-12-31]\n  t: [a, 2024-01-15x, b]\n  b: [1, 2, 0]\n";

        /// What `formula` gives as out.x on `model`: a number, TRUE or
        /// FALSE, or the error's message
        fn answer_in(model: &str, formula: &str) -> String {
            let text = format!("{model}out:\n  x: {{formula: '={formula}'}}\n");
            let model =
                crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
                    .unwrap_or_default();
            match crate::core::array_calculator::ArrayCalculator::new(model).calculate_all() {
                Err(e) => e.to_string(),
                Ok(result) => {
                    let x = &result.scalars["out.x"];
                    let value = x.value.unwrap_or(f64::NAN);
                    match x.kind {
                        ScalarKind::Logical if value == 0.0 => "FALSE".to_string(),
                        ScalarKind::Logical => "TRUE".to_string(),
                        _ => value.to_string(),
                    }
                },
            }
        }

        /// Whether Forge's answer is the case's figure: an error when the
        /// message holds its code (Unknown variable for #NAME?)
        pub(super) fn agrees(got: &str, expected: &str) -> bool {
            match expected {
                "#NAME?" => got.contains("Unknown variable"),
                "#DIV/0!" => got.contains("Division by zero"),
                code if code.starts_with('#') => got.contains(code),
                _ => got == expected,
            }
        }

        pub(super) const CASES: &[(&str, &str, &str)] = &[
            // ---- Item 1: IS functions and N over arrays ----
            ("SUMPRODUCT(--ISNUMBER({1,\"a\",3}))", "2", "1+0+1"),
            ("SUMPRODUCT(--ISNUMBER({1,2}))", "2", "1+1"),
            ("INDEX(ISNUMBER({1,\"a\"}),1,1)", "TRUE", "element 1 is a number"),
            ("INDEX(ISNUMBER({1,\"a\"}),1,2)", "FALSE", "element 2 is text"),
            ("SUMPRODUCT(--ISNUMBER({5}))", "1", "array of one item"),
            ("SUMPRODUCT(--ISNUMBER({TRUE,FALSE}))", "0", "Excel ISNUMBER: logicals are not numbers"),
            ("SUMPRODUCT(--ISTEXT({1,\"a\",\"b\"}))", "2", "0+1+1"),
            ("SUMPRODUCT(--ISTEXT({\"\"}))", "1", "empty text is text"),
            ("INDEX(ISTEXT({\"a\";1}),1)", "TRUE", "first element is text"),
            ("INDEX(ISTEXT({\"a\";1}),2)", "FALSE", "second element is a number"),
            ("SUMPRODUCT(--ISLOGICAL({TRUE,1,FALSE,\"x\"}))", "2", "1+0+1+0"),
            ("SUMPRODUCT(--ISBLANK({1,2}))", "0", "array-constant items are never blank"),
            ("SUMPRODUCT(--ISNUMBER(g.b))", "3", "1,2,0 are all numbers"),
            ("SUMPRODUCT(--ISNUMBER(g.t))", "0", "texts are not numbers, even \"5\""),
            ("SUMPRODUCT(--ISTEXT(g.t))", "3", "\"a\", \"\" and \"5\" are text"),
            ("SUMPRODUCT(--ISBLANK(g.e))", "1", "one empty cell"),
            ("SUMPRODUCT(--ISNUMBER(g.e))", "2", "empty cell is not a number: 1,3"),
            ("SUMPRODUCT(--ISBLANK(g.t))", "0", "empty text is not blank"),
            ("INDEX(ISNUMBER(g.t),3)", "FALSE", "\"5\" is text"),
            ("SUM(N({1,2}))", "3", "Excel N page: 1+2"),
            ("SUM(N({-1,-2}))", "-3", "negatives pass through"),
            ("SUM(N({0}))", "0", "zero"),
            ("INDEX(N({1,2}),1,2)", "2", "element 2"),
            ("ROWS(N({1;2;3}))", "3", "shape kept: 3 rows"),
            ("SUM(N({1,TRUE,\"a\"}))", "2", "N: TRUE is 1, text is 0: 1+1+0"),
            ("SUM(N(g.b))", "3", "1+2+0"),
            ("SUM(N(g.t))", "0", "Excel N page: text gives 0, even \"5\""),
            ("SUM(N(g.e))", "4", "1+0+3, empty cell is 0"),
            ("TYPE({1,2})", "64", "Excel TYPE page: array is 64"),
            ("TYPE(g.b)", "64", "a range is read whole: 64"),
            ("TYPE({1})", "64", "array of one item is still an array"),
            ("TYPE(5)", "1", "Excel TYPE page: number 1"),
            ("TYPE(\"a\")", "2", "Excel TYPE page: text 2"),
            ("TYPE(TRUE)", "4", "Excel TYPE page: logical 4"),
            ("TYPE(1/0)", "16", "Excel TYPE page: error 16"),
            ("ISNUMBER(\"5\")", "FALSE", "numeric text is text"),
            ("ISNUMBER(inputs.price)", "TRUE", "constant 10"),
            ("ISNUMBER(TRUE)", "FALSE", "logical is not a number"),
            ("ISLOGICAL(TRUE)", "TRUE", "Excel ISLOGICAL"),
            ("ISLOGICAL(1)", "FALSE", "Excel ISLOGICAL"),
            ("ISTEXT(\"\")", "TRUE", "empty text is text"),
            ("ISBLANK(\"\")", "FALSE", "empty text is not blank"),
            ("ISBLANK(inputs.price)", "FALSE", "holds 10"),
            ("N(TRUE)", "1", "Excel N page: TRUE is 1"),
            ("N(FALSE)", "0", "Excel N page: FALSE is 0"),
            ("N(\"a\")", "0", "Excel N page: text is 0"),
            ("N(-3)", "-3", "number passes through"),
            ("N(inputs.calc)", "20", "10*2"),
            ("N(inputs.price)", "10", "constant"),
            // ---- Item 2: N of a date ----
            ("N(DATE(2024,1,15))", "45306", "serial: 2024-01-01 is 45292, plus 14"),
            ("N(inputs.when)", "45306", "same date, held as a date"),
            ("N(DATE(2023,12,31))", "45291", "45292 minus 1"),
            ("N(DATE(1900,1,1))", "1", "Excel serial 1"),
            ("N(DATE(1900,3,1))", "61", "Excel serial of 1900-03-01 (after Excel's fictitious Feb 29)"),
            ("SUM(N(g.d))", "135920", "45306+45323+45291"),
            ("INDEX(N(g.d),2)", "45323", "2024-02-01 = 45292+31"),
            ("N(inputs.when)-N(DATE(2024,1,1))", "14", "45306-45292"),
            ("N(\"2024-01-15\")", "0", "Excel N page: text gives 0"),
            ("ISNUMBER(inputs.when)", "TRUE", "a date is a number in Excel (see doubts)"),
            ("ISTEXT(inputs.when)", "FALSE", "a date is a number in Excel (see doubts)"),
            // ---- Item 3: ISFORMULA through LET ----
            ("LET(x, IF(RAND()<2, inputs.calc, inputs.price), ISFORMULA(x))", "TRUE", "condition always true, so x is inputs.calc, a formula cell"),
            ("LET(x, IF(RAND()>2, inputs.calc, inputs.price), ISFORMULA(x))", "FALSE", "condition always false, so x is inputs.price, a constant cell"),
            ("LET(x, CHOOSE(2-(RAND()<2), inputs.calc, inputs.price), ISFORMULA(x))", "TRUE", "index is always 1, so x is inputs.calc"),
            ("LET(x, CHOOSE(1+(RAND()>2), inputs.calc, inputs.price), ISFORMULA(x))", "TRUE", "index is always 1, so x is inputs.calc"),
            ("LET(x, CHOOSE(1+(RAND()<2), inputs.calc, inputs.price), ISFORMULA(x))", "FALSE", "index is always 2, so x is inputs.price"),
            ("LET(x, inputs.calc, ISFORMULA(x))", "TRUE", "a name bound to a reference to a formula cell"),
            ("LET(x, inputs.price, ISFORMULA(x))", "FALSE", "a name bound to a reference to a constant cell"),
            ("LET(x, 5, ISFORMULA(x))", "#VALUE!", "Excel ISFORMULA page: not a reference is #VALUE!"),
            ("LET(x, 1+1, ISFORMULA(x))", "#VALUE!", "a computed value is not a reference"),
            ("ISFORMULA(inputs.calc)", "TRUE", "formula cell"),
            ("ISFORMULA(inputs.price)", "FALSE", "constant cell"),
            ("ISFORMULA(INDEX(g.k,1))", "TRUE", "INDEX returns a reference to a formula cell"),
            ("ISFORMULA(INDEX(g.b,1))", "FALSE", "INDEX returns a reference to a constant cell"),
            // The agent read #VALUE! from Excel's page; the maintainer's Excel
            // refuses the formula at entry (2026-12-13), as Forge now does,
            // with a #VALUE! message
            ("ISFORMULA(5)", "#VALUE!", "Excel ISFORMULA page"),
            // ---- Item 4: a name that names nothing (#NAME?) ----
            ("IFERROR(nothing_here, 7)", "7", "IFERROR catches #NAME?; warning expected"),
            ("IFERROR(nothing_here+1, 7)", "7", "#NAME? propagates, then IFERROR; warning expected"),
            ("IFNA(nothing_here, 7)", "#NAME?", "IFNA catches only #N/A; warning expected"),
            ("IFNA(NA(), 7)", "7", "Excel IFNA page; no warning"),
            ("IFNA(1/0, 7)", "#DIV/0!", "Excel IFNA page: only #N/A; no warning"),
            ("IFERROR(1/0, 7)", "7", "Excel IFERROR page; no warning"),
            ("IFERROR(inputs.price, 7)", "10", "no error; no warning"),
            ("ISNUMBER(nothing_here)", "FALSE", "IS functions return FALSE on errors; warning expected"),
            ("ISTEXT(nothing_here)", "FALSE", "IS functions return FALSE on errors; warning expected"),
            ("ISLOGICAL(nothing_here)", "FALSE", "IS functions return FALSE on errors; warning expected"),
            ("ISBLANK(nothing_here)", "FALSE", "IS functions return FALSE on errors; warning expected"),
            ("ISERROR(nothing_here)", "TRUE", "#NAME? is an error; warning expected"),
            ("ISNA(nothing_here)", "FALSE", "#NAME? is not #N/A; warning expected"),
            ("TYPE(nothing_here)", "16", "Excel TYPE page: error is 16; warning expected"),
            ("N(nothing_here)", "#NAME?", "N does not catch errors; warning expected only if N counts as an IS function (see doubts)"),
            ("LET(nothing_here, 3, IFERROR(nothing_here, 7))", "3", "LET binds the name; no warning"),
            ("LET(nothing_here, 3, ISNUMBER(nothing_here))", "TRUE", "LET binds the name; no warning"),
        ];

        /// Blind cases of E-DATE-TYPE-AND-ISNUMBER (ADR-090), by a fresh
        /// agent on Sonnet 5.5 from the item, the maintainer's Excel answers
        /// and Excel's pages alone, on [`DATE_MODEL`], as it wrote them.
        /// Serials: 2024-01-15 = 45306 (hand: 2024-01-01 = 45292, +14);
        /// 2024-02-01 = 45323; 2023-12-31 = 45291
        const DATE_CASES: &[(&str, &str, &str)] = &[
            // Maintainer's Excel (2026-12-13)
            (
                "ISNUMBER(DATE(2024,1,15))",
                "TRUE",
                "maintainer's Excel for iPhone",
            ),
            (
                "TYPE(DATE(2024,1,15))",
                "1",
                "maintainer's Excel for iPhone",
            ),
            (
                "ISTEXT(DATE(2024,1,15))",
                "FALSE",
                "maintainer's Excel for iPhone",
            ),
            ("N(DATE(2024,1,15))", "45306", "hand: serial of 2024-01-15"),
            (
                "ISNONTEXT(DATE(2024,1,15))",
                "TRUE",
                "ISNONTEXT page: TRUE for anything not text; follows ISTEXT FALSE",
            ),
            (
                "ISBLANK(DATE(2024,1,15))",
                "FALSE",
                "ISBLANK page: only an empty cell is blank",
            ),
            (
                "ISLOGICAL(DATE(2024,1,15))",
                "FALSE",
                "ISLOGICAL page: a number is not logical",
            ),
            // Typed text stays text
            (
                "ISNUMBER(\"2024-01-15\")",
                "FALSE",
                "task statement / Excel ISNUMBER page: text literal",
            ),
            ("ISTEXT(\"2024-01-15\")", "TRUE", "task statement"),
            (
                "TYPE(\"2024-01-15\")",
                "2",
                "task statement; TYPE page: text is 2",
            ),
            (
                "N(\"2024-01-15\")",
                "0",
                "task statement; N page: text is 0",
            ),
            (
                "ISNUMBER(\"2024-13-01\")",
                "FALSE",
                "text literal, not a valid date either",
            ),
            ("ISTEXT(\"2024-13-01\")", "TRUE", "text literal"),
            ("TYPE(\"2024-1-15\")", "2", "text literal"),
            ("N(\"2024-1-15\")", "0", "N of a text literal"),
            ("ISTEXT(\"2024-01\")", "TRUE", "text literal"),
            ("ISNUMBER(\"2024-01\")", "FALSE", "text literal"),
            // Inputs and columns
            (
                "ISNUMBER(inputs.when)",
                "TRUE",
                "date input is a date; follows maintainer's Excel",
            ),
            ("TYPE(inputs.when)", "1", "date input"),
            ("N(inputs.when)", "45306", "hand: serial"),
            ("ISTEXT(inputs.when)", "FALSE", "date input"),
            (
                "ISTEXT(inputs.label)",
                "TRUE",
                "text field holding date-shaped text; Excel text cell",
            ),
            ("N(inputs.label)", "0", "N of text"),
            ("ISNUMBER(INDEX(g.d,2))", "TRUE", "date column cell"),
            ("N(INDEX(g.d,2))", "45323", "hand: 45306+17"),
            ("TYPE(INDEX(g.d,3))", "1", "date column cell"),
            (
                "SUMPRODUCT(--ISNUMBER(g.d))",
                "3",
                "all three cells are dates",
            ),
            ("SUMPRODUCT(--ISTEXT(g.d))", "0", "no date cell is text"),
            ("SUM(g.d)", "135920", "hand: 45306+45323+45291"),
            (
                "SUMPRODUCT(g.d*g.b)",
                "135952",
                "hand: 45306*1+45323*2+45291*0",
            ),
            ("SUMPRODUCT(--ISTEXT(g.t))", "3", "all three are text"),
            (
                "SUMPRODUCT(--ISNUMBER(g.t))",
                "0",
                "'2024-01-15x' is text, not a date",
            ),
            ("TYPE(INDEX(g.t,2))", "2", "text column cell"),
            // Arithmetic, comparison, concatenation
            ("DATE(2024,1,15)+1", "45307", "hand: serial+1, a number"),
            (
                "ISNUMBER(DATE(2024,1,15)+1)",
                "TRUE",
                "arithmetic gives a number",
            ),
            ("inputs.when-DATE(2023,12,31)", "15", "hand: 45306-45291"),
            ("IF(DATE(2024,1,15)=inputs.when,1,0)", "1", "same serial"),
            (
                "ISTEXT(DATE(2024,1,15)&\"\")",
                "TRUE",
                "concatenation yields text \"45306\"",
            ),
            // Other date functions
            (
                "ISNUMBER(EDATE(DATE(2024,1,31),1))",
                "TRUE",
                "EDATE page: returns a serial",
            ),
            (
                "N(EDATE(DATE(2024,1,31),1))",
                "45351",
                "hand: 2024-02-29 = 45323+28",
            ),
            (
                "TYPE(EOMONTH(DATE(2024,1,15),0))",
                "1",
                "EOMONTH page: serial",
            ),
            (
                "N(EOMONTH(DATE(2024,1,15),0))",
                "45322",
                "hand: 2024-01-31 = 45292+30",
            ),
            ("YEAR(inputs.when)", "2024", "YEAR page"),
            // IF, LET, IFERROR
            (
                "ISNUMBER(IF(TRUE,inputs.when,0))",
                "TRUE",
                "IF passes the value through",
            ),
            (
                "TYPE(IF(FALSE,1,DATE(2024,1,15)))",
                "1",
                "IF passes the value through",
            ),
            (
                "LET(x,DATE(2024,1,15),ISNUMBER(x))",
                "TRUE",
                "LET binds the value unchanged",
            ),
            ("LET(x,inputs.when,x+1)", "45307", "hand"),
            ("IFERROR(DATE(2024,1,15)+0,0)", "45306", "hand"),
            // Edges of DATE
            (
                "N(DATE(1900,1,1))",
                "1",
                "DATE page: 1900 system, 1900-01-01 is 1",
            ),
            ("ISNUMBER(DATE(1900,1,1))", "TRUE", "serial 1 is a number"),
            (
                "N(DATE(1900,3,1))",
                "61",
                "Excel's 1900 leap-year quirk: 1900-02-29 is 60",
            ),
            (
                "N(DATE(1900,2,29))",
                "60",
                "Excel's 1900 leap-year quirk (nonexistent day)",
            ),
            (
                "ISNUMBER(DATE(2024,13,40))",
                "TRUE",
                "DATE page: month and day roll over; gives 2025-02-09",
            ),
            (
                "N(DATE(2024,13,40))",
                "45697",
                "hand: 2025-01-01 = 45658, +39",
            ),
            ("YEAR(DATE(2024,13,40))", "2025", "rollover"),
            (
                "N(DATE(2024,1,0))",
                "45291",
                "day 0 is the day before: 2023-12-31",
            ),
            (
                "N(DATE(2024,0,1))",
                "45261",
                "month 0 is Dec 2023: 45291-30",
            ),
            ("DATE(-1,1,1)", "#NUM!", "DATE page: negative year is #NUM!"),
            (
                "ISNUMBER(DATE(-1,1,1))",
                "FALSE",
                "ISNUMBER of an error is FALSE",
            ),
            (
                "DATE(10000,1,1)",
                "#NUM!",
                "DATE page: year >= 10000 is #NUM!",
            ),
            (
                "ISNUMBER(IFERROR(DATE(-1,1,1),DATE(2024,1,15)))",
                "TRUE",
                "IFERROR falls back to a date",
            ),
        ];

        /// Blind cases of ISNONTEXT (ADR-090), by a fresh agent on Sonnet
        /// 5.5 from Excel's ISNONTEXT page alone, on [`MODEL`], as it wrote
        /// them
        const NONTEXT_CASES: &[(&str, &str, &str)] = &[
            // numbers, booleans
            ("ISNONTEXT(inputs.price)", "TRUE", "Excel ISNONTEXT page: a number is not text"),
            ("ISNONTEXT(0)", "TRUE", "Excel page: zero is a number, not text"),
            ("ISNONTEXT(-5)", "TRUE", "Excel page: a negative number is not text"),
            ("ISNONTEXT(TRUE)", "TRUE", "Excel page: a logical value is not text"),
            ("ISNONTEXT(FALSE)", "TRUE", "Excel page: a logical value is not text"),
            ("ISNONTEXT(INDEX(g.b,3))", "TRUE", "g.b row 3 is the number 0, not text"),
            // text
            ("ISNONTEXT(\"a\")", "FALSE", "Excel page: text gives FALSE"),
            ("ISNONTEXT(\"\")", "FALSE", "Excel page: empty text is still text"),
            ("ISNONTEXT(\"5\")", "FALSE", "Excel page: numeric-looking text is text"),
            ("ISNONTEXT(\"2024-01-15\")", "FALSE", "text typed in the formula stays text, even when shaped like a date"),
            ("ISNONTEXT(INDEX(g.t,1))", "FALSE", "g.t row 1 is the text a"),
            ("ISNONTEXT(INDEX(g.t,2))", "FALSE", "g.t row 2 is empty text, which is text"),
            ("ISNONTEXT(INDEX(g.t,3))", "FALSE", "g.t row 3 is the text 5, which is text"),
            // blank cell
            ("ISNONTEXT(INDEX(g.e,2))", "TRUE", "Excel page: a blank cell is not text"),
            // errors
            ("ISNONTEXT(1/0)", "TRUE", "Excel page: an error value is not text (#DIV/0!)"),
            ("ISNONTEXT(NA())", "TRUE", "Excel page: an error value is not text (#N/A)"),
            ("ISNONTEXT(nothing_here)", "TRUE", "an unknown name is #NAME?, an error, so not text; ISNONTEXT does not propagate errors"),
            ("ISNONTEXT(\"a\"+1)", "TRUE", "\"a\"+1 is #VALUE!, an error, so not text"),
            ("ISNONTEXT(IFERROR(1/0,\"err\"))", "FALSE", "IFERROR returns the text err, which is text"),
            // dates
            ("ISNONTEXT(DATE(2024,1,15))", "TRUE", "a date is a number (serial 45306); the maintainer's Excel gives ISTEXT(DATE(2024,1,15)) FALSE"),
            ("ISNONTEXT(inputs.when)", "TRUE", "a date input is a date, so not text"),
            ("ISNONTEXT(INDEX(g.d,2))", "TRUE", "g.d row 2 is a date, so not text"),
            ("SUMPRODUCT(--ISNONTEXT(g.d))", "3", "all 3 dates are non-text: 1+1+1"),
            ("ISNONTEXT(TEXT(inputs.when,\"yyyy-mm-dd\"))", "FALSE", "TEXT returns text"),
            // arrays and columns
            ("SUMPRODUCT(--ISNONTEXT(g.b))", "3", "3 numbers, all non-text"),
            ("SUMPRODUCT(--ISNONTEXT(g.t))", "0", "all 3 are text (a, empty text, 5): 0+0+0"),
            ("SUMPRODUCT(--ISNONTEXT(g.e))", "3", "1, blank and 3 are all non-text: 1+1+1"),
            ("SUMPRODUCT(--ISNONTEXT({1,\"a\"}))", "1", "task statement: {TRUE,FALSE} sums to 1"),
            ("SUMPRODUCT(--ISNONTEXT({1,2,3}))", "3", "three numbers"),
            ("SUM(IF(ISNONTEXT({1,\"a\",\"\",TRUE}),1,0))", "2", "{TRUE,FALSE,FALSE,TRUE}: the number and the boolean are non-text"),
            // text produced by functions
            ("ISNONTEXT(TEXT(5,\"0\"))", "FALSE", "TEXT returns text"),
            ("ISNONTEXT(1&\"\")", "FALSE", "& returns text"),
            ("ISNONTEXT(inputs.price&\"\")", "FALSE", "& returns text: \"10\""),
            // coercion and conversion
            ("ISNONTEXT(\"5\"+1)", "TRUE", "\"5\"+1 = 6, a number"),
            ("ISNONTEXT(VALUE(\"5\"))", "TRUE", "VALUE returns the number 5"),
            // composition
            ("NOT(ISNONTEXT(\"x\"))", "TRUE", "NOT(FALSE)"),
            ("IF(ISNONTEXT(inputs.price),1,0)", "1", "TRUE branch"),
            ("LET(x,\"a\",ISNONTEXT(x))", "FALSE", "x is bound to text"),
            ("LET(x,2,ISNONTEXT(x))", "TRUE", "x is bound to a number"),
        ];

        /// Cases whose figure a ruling of the maintainer settles otherwise
        /// than their author read it: each case stays as written, and Forge's
        /// figure under the ruling is the one asserted
        const RULED: &[(&str, &str)] = &[
            // Their author expected Excel's text cell (TRUE, 0); the
            // maintainer ruled (2026-12-14) that a date-shaped value in the
            // model, quoted or not (label: "2024-01-15"), is a date (ADR-054)
            ("ISTEXT(inputs.label)", "FALSE"),
            ("N(inputs.label)", "45306"),
        ];

        /// What a case that does not hold says: Forge's answer, the figure
        /// asserted (the case's, or the ruled one) and the case's own figure
        /// and source; `None` when it holds
        fn mismatch(
            model: &str,
            &(formula, expected, source): &(&str, &str, &str),
        ) -> Option<String> {
            let got = answer_in(model, formula);
            let figure = RULED
                .iter()
                .find(|(ruled, _)| *ruled == formula)
                .map_or(expected, |(_, ruled)| ruled);
            (!agrees(&got, figure)).then(|| {
                format!("{formula}: {got}, expected {figure} (blind {expected}, {source})")
            })
        }

        #[test]
        fn the_blind_cases_hold() {
            let failed: Vec<String> = [
                (MODEL, CASES),
                (DATE_MODEL, DATE_CASES),
                (MODEL, NONTEXT_CASES),
            ]
            .iter()
            .flat_map(|(model, cases)| cases.iter().filter_map(|c| mismatch(model, c)))
            .collect();
            assert_eq!(failed, Vec::<String>::new());
            // a case that does not hold is named, with its figure and source
            assert_eq!(
                mismatch(MODEL, &("1 + 1", "3", "a made-up case")),
                Some("1 + 1: 2, expected 3 (blind 3, a made-up case)".to_string())
            );
        }
    }
}
