//! Information functions: IS*, NA, TYPE, N

use super::typed::{self, is_typed, Binding};
use super::{evaluate, is_na_error, require_args, EvalContext, EvalError, Expr, Value};
use crate::core::array_calculator::parser::Reference;
use crate::core::precision::same;

/// How [`chosen`] learns which argument an `IF` or a `CHOOSE` gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// By reading its condition or index: the call is not evaluated
    /// otherwise (`ISREF(IF(...))`, `ISFORMULA(IF(...))`), so this is the
    /// one reading
    Read,
    /// By what it recorded when it was just evaluated
    /// ([`typed::record_given`]): a `LET` or `LAMBDA` name bound to it holds
    /// the value of that reading, and a second reading of a volatile
    /// condition could choose another (E-LET-CHOICE-READ-TWICE-IN-ISFORMULA)
    Recorded,
}

/// The argument an `IF` or a `CHOOSE` hands on, as Excel hands on a
/// reference: the one its condition or index chooses, and `None` when that
/// is a value (a condition that fails, an index with no argument, an `IF`
/// without the branch it chooses, an array of conditions). Any other call
/// is itself.
fn chosen<'a>(arg: &'a Expr, ctx: &EvalContext, choice: Choice) -> Option<&'a Expr> {
    let Expr::FunctionCall { name, args } = arg else {
        return Some(arg);
    };
    let is_if = name.eq_ignore_ascii_case("IF");
    if !(is_if || name.eq_ignore_ascii_case("CHOOSE")) || args.len() < 2 {
        return Some(arg);
    }
    let pick = match choice {
        Choice::Recorded => typed::given_by(args).and_then(|at| args.get(at)),
        Choice::Read if is_if => match evaluate(&args[0], ctx) {
            Ok(condition) if condition.is_truthy() => args.get(1),
            Ok(_) => args.get(2),
            Err(_) => None,
        },
        Choice::Read => {
            let index = evaluate(&args[0], ctx).ok().and_then(|v| v.as_number());
            // CHOOSE counts from 1; a fraction is cut, as Excel does
            index.and_then(|n| {
                args[1..]
                    .iter()
                    .zip(1_u32..)
                    .find(|(_, at)| same(f64::from(*at), n.trunc()))
                    .map(|(branch, _)| branch)
            })
        },
    };
    pick.and_then(|branch| chosen(branch, ctx, choice))
}

/// Whether `arg` names a scalar or a column whose value a formula gives, or a
/// cell of such a column: `None` for a name that `LET` or `LAMBDA` bound to a
/// value, which is no reference. Anything else (a value, an operation,
/// INDEX) is not known to hold one.
///
/// For `LET` and `LAMBDA`, which call it on an argument they have just
/// evaluated: an `IF` or a `CHOOSE` in it gives the argument it recorded.
pub(super) fn holds_formula(arg: &Expr, ctx: &EvalContext) -> Option<bool> {
    formula_in(arg, ctx, Choice::Recorded)
}

/// [`holds_formula`], each `IF` and `CHOOSE` read as `choice` says
fn formula_in(arg: &Expr, ctx: &EvalContext, choice: Choice) -> Option<bool> {
    match chosen(arg, ctx, choice) {
        Some(Expr::Reference(Reference::TableColumn { table, column })) => {
            Some(ctx.formula_names.contains(&format!("{table}.{column}")))
        },
        Some(Expr::Reference(Reference::Scalar(name))) => {
            // A name that LET or LAMBDA bound is what it was bound to, not
            // the cell of the same name
            match ctx.typed_names.formula_of(name) {
                Some(Binding::Value) => return None,
                Some(Binding::Reference { holds_formula }) => return Some(holds_formula),
                None => {},
            }
            // A column of the row's own table first, as in evaluation: a
            // data column of that name hides a scalar with a formula
            if let Some(table) = ctx
                .formula_table
                .as_ref()
                .filter(|table| ctx.tables.get(*table).is_some_and(|c| c.contains_key(name)))
            {
                return Some(ctx.formula_names.contains(&format!("{table}.{name}")));
            }
            Some(
                ctx.formula_names.contains(
                    ctx.aliases
                        .as_ref()
                        .and_then(|aliases| aliases.get(name))
                        .unwrap_or(name),
                ),
            )
        },
        Some(Expr::ArrayIndex { array, .. }) => formula_in(array, ctx, choice),
        Some(Expr::FunctionCall { name, args }) if name.eq_ignore_ascii_case("INDEX") => Some(
            args.first()
                .is_some_and(|table| formula_in(table, ctx, choice) == Some(true)),
        ),
        _ => Some(false),
    }
}

/// Try to evaluate an info function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "ISBLANK" => {
            require_args(name, args, 1)?;
            // An IS function never fails: an error is FALSE here, as in Excel
            Value::Boolean(matches!(
                super::each_item::refused(evaluate(&args[0], ctx))?,
                Ok(Value::Null)
            ))
        },

        "ISERROR" => {
            require_args(name, args, 1)?;
            // Every error, #N/A among them; an empty cell is not one (ADR-059)
            Value::Boolean(super::each_item::refused(evaluate(&args[0], ctx))?.is_err())
        },

        "ISNA" => {
            require_args(name, args, 1)?;
            // #N/A only: NA() and a lookup that finds nothing
            Value::Boolean(
                matches!(super::each_item::refused(evaluate(&args[0], ctx))?, Err(e) if is_na_error(&e)),
            )
        },

        "ISNUMBER" => {
            require_args(name, args, 1)?;
            Value::Boolean(matches!(
                super::each_item::refused(evaluate(&args[0], ctx))?,
                Ok(Value::Number(_))
            ))
        },

        "ISTEXT" => {
            require_args(name, args, 1)?;
            Value::Boolean(matches!(
                super::each_item::refused(evaluate(&args[0], ctx))?,
                Ok(Value::Text(_))
            ))
        },

        "ISLOGICAL" => {
            require_args(name, args, 1)?;
            Value::Boolean(matches!(
                super::each_item::refused(evaluate(&args[0], ctx))?,
                Ok(Value::Boolean(_))
            ))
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
            let type_num = match super::each_item::refused(evaluate(&args[0], ctx))? {
                Ok(Value::Number(_) | Value::Null) => 1.0,
                Ok(Value::Text(_)) => 2.0,
                Ok(Value::Boolean(_)) => 4.0,
                Ok(Value::Array(_)) => 64.0,
                Err(_) | Ok(Value::Lambda { .. }) => 16.0, // a Lambda has no Excel equivalent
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
            let typed_text = matches!(&args[0], Expr::Text(_) | Expr::Array { .. });
            let num = match val {
                Value::Number(n) => n,
                Value::Boolean(true) => 1.0,
                Value::Text(text) if !typed_text => super::excel_date_serial(&text).unwrap_or(0.0),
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
        let ctx = EvalContext::new();
        assert_eq!(eval("ISFORMULA(5)", &ctx).unwrap(), Value::Boolean(false));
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

    /// ISREF and ISFORMULA on a model, as Excel's pages say (Gnumeric 1.12,
    /// recalculating the exported workbook, gives the same six figures):
    /// inputs: {price: 10, calc: =inputs.price * 2}, g: {b: [1, 2, 0], k: =b * 1}
    mod on_a_model {
        use crate::core::array_calculator::ArrayCalculator;
        use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

        fn answer(formula: &str) -> f64 {
            let mut model = ParsedModel::new();
            model.add_scalar(
                "inputs.price".to_string(),
                Variable::new("inputs.price".to_string(), Some(10.0), None),
            );
            model.add_scalar(
                "inputs.calc".to_string(),
                Variable::new(
                    "inputs.calc".to_string(),
                    None,
                    Some("=inputs.price * 2".to_string()),
                ),
            );
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0, 0.0]),
            ));
            table.add_row_formula("k".to_string(), "=b * 1".to_string());
            model.add_table(table);
            model.add_scalar(
                "out.x".to_string(),
                Variable::new(
                    "out.x".to_string(),
                    None,
                    Some(format!("=IF({formula}, 1, 0)")),
                ),
            );
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            result.scalars["out.x"].value.unwrap()
        }

        #[test]
        fn isref_is_true_for_a_name_and_a_cell() {
            assert!(answer("ISREF(inputs.price)").abs() > 0.5);
            assert!(answer("ISREF(g.b)").abs() > 0.5);
            assert!(answer("ISREF(INDEX(g.b, 2))").abs() > 0.5);
            assert!(answer("ISREF(g.b[1])").abs() > 0.5);
        }

        #[test]
        fn isref_is_false_for_a_value() {
            assert!(answer("ISREF(5)").abs() < 0.5);
            assert!(answer("ISREF(inputs.price * 2)").abs() < 0.5);
            assert!(answer("ISREF(nothing_here)").abs() < 0.5);
            // An IF with no value to give for its condition is FALSE
            assert!(answer("ISREF(IF(FALSE, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(CHOOSE(1, 5, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(CHOOSE(0, 5, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(CHOOSE(3, 5, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(IF(1/0, inputs.price, inputs.price))").abs() < 0.5);
            assert!(answer("ISFORMULA(IF(FALSE, inputs.calc))").abs() < 0.5);
            assert!(answer("ISFORMULA(CHOOSE(2, 5, inputs.calc))").abs() > 0.5);
            assert!(answer("ISREF(CHOOSE(2.9, 5, inputs.price))").abs() > 0.5);
        }

        #[test]
        fn isformula_is_true_for_a_name_a_column_and_a_cell_with_a_formula() {
            assert!(answer("ISFORMULA(inputs.calc)").abs() > 0.5);
            assert!(answer("ISFORMULA(g.k)").abs() > 0.5);
            assert!(answer("ISFORMULA(g.k[1])").abs() > 0.5);
            assert!(answer("ISFORMULA(INDEX(g.k, 2))").abs() > 0.5);
            assert!(answer("ISFORMULA(INDEX(g.b, 2))").abs() < 0.5);
            assert!(answer("ISFORMULA(INDEX())").abs() < 0.5);
            assert!(answer("ISFORMULA(SUM(g.k))").abs() < 0.5);
            // A short name stands for the scalar it names
            assert!(answer("ISFORMULA(calc)").abs() > 0.5);
        }

        #[test]
        fn isformula_is_false_without_one() {
            assert!(answer("ISFORMULA(inputs.price)").abs() < 0.5);
            assert!(answer("ISFORMULA(g.b)").abs() < 0.5);
            assert!(answer("ISFORMULA(5)").abs() < 0.5);
            assert!(answer("ISFORMULA(inputs.calc + 1)").abs() < 0.5);
        }

        // E-ISFORMULA-OF-A-LET-NAME. Excel's ISFORMULA page: a reference that
        // is not valid for the function, such as a defined name that is not a
        // reference, is #VALUE!; a LET name is the value it is bound to (a
        // reference when it is bound to one), never the cell of its spelling.
        fn model_with(formula: &str, row: bool) -> ParsedModel {
            let mut model = ParsedModel::new();
            model.add_scalar(
                "inputs.price".to_string(),
                Variable::new("inputs.price".to_string(), Some(10.0), None),
            );
            model.add_scalar(
                "inputs.calc".to_string(),
                Variable::new(
                    "inputs.calc".to_string(),
                    None,
                    Some("=inputs.price * 2".to_string()),
                ),
            );
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0]),
            ));
            table.add_row_formula("k".to_string(), "=b * 1".to_string());
            if row {
                table.add_row_formula("r".to_string(), format!("={formula}"));
            }
            model.add_table(table);
            if !row {
                model.add_scalar(
                    "out.x".to_string(),
                    Variable::new("out.x".to_string(), None, Some(format!("={formula}"))),
                );
            }
            model
        }

        fn let_answer(formula: &str) -> Result<f64, String> {
            let result = ArrayCalculator::new(model_with(formula, false))
                .calculate_all()
                .map_err(|e| e.to_string())?;
            Ok(result.scalars["out.x"].value.unwrap_or(f64::NAN))
        }

        #[test]
        fn a_let_name_bound_to_a_value_is_no_cell_with_a_formula() {
            for formula in [
                "LET(calc, 5, ISFORMULA(calc))",
                "LET(calc, inputs.price * 2, ISFORMULA(calc))",
                "LET(calc, TRUE, ISFORMULA(calc))",
                "LET(calc, 5, IF(ISFORMULA(calc), 1, 0))",
                "LAMBDA(calc, ISFORMULA(calc))(5)",
            ] {
                let got = let_answer(formula);
                assert!(
                    matches!(&got, Err(e) if e.contains("#VALUE!")),
                    "{formula}: {got:?}"
                );
            }
        }

        #[test]
        fn a_let_name_bound_to_a_reference_is_that_reference() {
            for (formula, expected) in [
                // the mirror: r is inputs.calc, which holds a formula
                ("IF(LET(r, inputs.calc, ISFORMULA(r)), 1, 0)", 1.0),
                ("IF(LET(r, inputs.price, ISFORMULA(r)), 1, 0)", 0.0),
                ("IF(LET(r, inputs.price, ISREF(r)), 1, 0)", 1.0),
                // through a name bound to a name, a cell and a choice
                ("IF(LET(r, inputs.calc, s, r, ISFORMULA(s)), 1, 0)", 1.0),
                ("IF(LET(r, g.k, ISFORMULA(INDEX(r, 1))), 1, 0)", 1.0),
                ("IF(LET(r, g.b, ISFORMULA(INDEX(r, 1))), 1, 0)", 0.0),
                (
                    "IF(LET(r, inputs.calc, ISFORMULA(IF(TRUE, r, 5))), 1, 0)",
                    1.0,
                ),
                // a rebound name is what it is bound to last
                ("IF(LET(r, inputs.calc, r, 5, ISREF(r)), 1, 0)", 0.0),
                ("IF(LET(calc, inputs.calc, ISFORMULA(calc)), 1, 0)", 1.0),
                ("IF(LET(calc, inputs.price, ISFORMULA(calc)), 1, 0)", 0.0),
            ] {
                assert_eq!(let_answer(formula), Ok(expected), "{formula}");
            }
        }

        // Blind cases of a fresh agent (ADR-090), its A1 being inputs.price
        // (a constant) and its A2 inputs.calc (a formula)
        #[test]
        fn isformula_of_let_names_blind_cases() {
            for (formula, expected) in [
                ("IF(LET(a, inputs.calc, ISFORMULA(a)), 1, 0)", Ok(1.0)),
                ("IF(LET(a, inputs.price, ISFORMULA(a)), 1, 0)", Ok(0.0)),
                ("IF(LET(a, inputs.calc, b, a, ISFORMULA(b)), 1, 0)", Ok(1.0)),
                (
                    "IF(LET(a, IF(TRUE, inputs.calc, inputs.price), ISFORMULA(a)), 1, 0)",
                    Ok(1.0),
                ),
                (
                    "LET(a, inputs.price, a + IF(ISFORMULA(inputs.calc), 1, 0))",
                    Ok(11.0),
                ),
            ] {
                assert_eq!(let_answer(formula), expected, "{formula}");
            }
            for formula in [
                "LET(a, TRUE, ISFORMULA(a))",
                "LET(a, \"inputs.calc\", ISFORMULA(a))",
                "LET(a, inputs.calc * 1, ISFORMULA(a))",
            ] {
                let got = let_answer(formula);
                assert!(
                    matches!(&got, Err(e) if e.contains("#VALUE!")),
                    "{formula}: {got:?}"
                );
            }
        }

        // The mirror in a LAMBDA: a parameter bound to a reference is that
        // reference (Excel's ISFORMULA page), a value is no reference
        #[test]
        fn a_lambda_parameter_is_what_it_is_bound_to() {
            for (formula, expected) in [
                ("IF(LAMBDA(r, ISFORMULA(r))(inputs.calc), 1, 0)", 1.0),
                ("IF(LAMBDA(r, ISFORMULA(r))(inputs.price), 1, 0)", 0.0),
                ("IF(LAMBDA(calc, ISFORMULA(calc))(inputs.price), 1, 0)", 0.0),
            ] {
                assert_eq!(let_answer(formula), Ok(expected), "{formula}");
            }
        }

        // E-LET-CHOICE-READ-TWICE-IN-ISFORMULA: Excel reads IF's condition
        // once, so the reference ISFORMULA sees is the one whose value a
        // holds. inputs.calc is 20 and inputs.price 10, so a = inputs.calc
        // exactly when a came from inputs.calc, the cell with a formula.
        // Reading the condition again draws again: two independent draws
        // disagree half the time, and 200 runs all agree with chance 2^-200.
        #[test]
        fn a_let_name_bound_to_a_volatile_choice_is_the_reference_it_holds() {
            let formula = "LET(a, IF(RAND() < 0.5, inputs.calc, inputs.price), \
                           IF(ISFORMULA(a) = (a = inputs.calc), 1, 0) + 10 * (a = inputs.calc))";
            let mut from_calc = 0;
            for _ in 0..200 {
                let got = let_answer(formula);
                assert!(got == Ok(1.0) || got == Ok(11.0), "{formula}: {got:?}");
                from_calc += usize::from(got == Ok(11.0));
            }
            // both branches were taken, so the test held something
            assert!((1..200).contains(&from_calc), "{from_calc}");
            // the same through CHOOSE, and a LAMBDA's parameter
            for formula in [
                "LET(a, CHOOSE(IF(RAND() < 0.5, 1, 2), inputs.calc, inputs.price), \
                 IF(ISFORMULA(a) = (a = inputs.calc), 1, 0))",
                "LAMBDA(a, IF(ISFORMULA(a) = (a = inputs.calc), 1, 0))\
                 (IF(RAND() < 0.5, inputs.calc, inputs.price))",
            ] {
                for _ in 0..200 {
                    assert_eq!(let_answer(formula), Ok(1.0), "{formula}");
                }
            }
        }

        #[test]
        fn a_let_name_spelt_like_a_formula_column_in_a_row_formula() {
            // g.k holds a formula; LET binds k to 5 in the row formula
            for (formula, ok) in [
                ("LET(k, 5, IF(ISFORMULA(k), 1, 0))", false),
                ("LET(k, g.b, IF(ISFORMULA(k), 1, 0))", true),
            ] {
                let got = ArrayCalculator::new(model_with(formula, true)).calculate_all();
                assert_eq!(got.is_ok(), ok, "{formula}");
                if let Err(e) = got {
                    assert!(e.to_string().contains("#VALUE!"), "{formula}: {e}");
                }
            }
        }

        #[test]
        fn isformula_in_a_row_formula_reads_the_tables_own_column() {
            let mut model = ParsedModel::new();
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0]),
            ));
            table.add_row_formula("k".to_string(), "=b * 1".to_string());
            table.add_row_formula("f".to_string(), "=IF(ISFORMULA(k), 1, 0)".to_string());
            table.add_row_formula("p".to_string(), "=IF(ISFORMULA(b), 1, 0)".to_string());
            model.add_table(table);
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            let numbers = |c: &str| {
                result.tables["g"].columns[c]
                    .values
                    .numbers()
                    .unwrap()
                    .to_vec()
            };
            assert_eq!(numbers("f"), vec![1.0, 1.0]);
            assert_eq!(numbers("p"), vec![0.0, 0.0]);
        }

        #[test]
        fn a_data_column_hides_a_scalar_with_a_formula_of_the_same_short_name() {
            // g.b is data, inputs.b has a formula: in g's rows, b is the column
            let mut model = ParsedModel::new();
            model.add_scalar(
                "inputs.b".to_string(),
                Variable::new("inputs.b".to_string(), None, Some("=1 + 1".to_string())),
            );
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0]),
            ));
            table.add_row_formula("p".to_string(), "=IF(ISFORMULA(b), 1, 0)".to_string());
            table.add_row_formula(
                "q".to_string(),
                "=IF(ISFORMULA(inputs.b), 1, 0)".to_string(),
            );
            model.add_table(table);
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            let numbers = |c: &str| {
                result.tables["g"].columns[c]
                    .values
                    .numbers()
                    .unwrap()
                    .to_vec()
            };
            assert_eq!(numbers("p"), vec![0.0, 0.0]);
            assert_eq!(numbers("q"), vec![1.0, 1.0]);
        }

        /// Cases written blind (ADR-090) by a fresh agent from Excel's pages
        /// alone, its numbers in the comments. Left out: those it marked
        /// undecided, INDIRECT and OFFSET, array constants, and cells of
        /// text.
        #[test]
        fn the_cases_written_blind() {
            let cases: [(&str, bool); 41] = [
                ("ISREF(nosuch.name)", false),                              // 1
                ("ISREF(nosuch)", false),                                   // 2
                ("ISREF(10)", false),                                       // 5
                ("ISREF(0)", false),                                        // 6
                ("ISREF(\"x\")", false),                                    // 7
                ("ISREF(\"inputs.price\")", false),                         // 8
                ("ISREF(TRUE)", false),                                     // 9
                ("ISREF(inputs.price)", true),                              // 11
                ("ISREF(price)", true),                                     // 12
                ("ISREF(inputs.calc)", true),                               // 13
                ("ISREF((inputs.price))", true),                            // 15
                ("ISREF(inputs.price * 2)", false),                         // 16
                ("ISREF(inputs.price + 0)", false),                         // 17
                ("ISREF(-inputs.price)", false),                            // 18
                ("ISREF(g.b)", true),                                       // 20
                ("ISREF(g.k)", true),                                       // 21
                ("ISREF(g.b[0])", true),                                    // 22
                ("ISREF(g.k[0])", true),                                    // 23
                ("ISREF(g.b[2])", true),                                    // 24
                ("ISREF(INDEX(g.k, 2))", true),                             // 25
                ("ISREF(INDEX(g.b, 3))", true),                             // 26
                ("ISREF(INDEX(INDEX(g.k, 2), 1))", true),                   // 27
                ("ISREF(INDEX(g.b, 5))", false),                            // 28
                ("ISREF(IF(TRUE, inputs.price, inputs.calc))", true),       // 30
                ("ISREF(IF(FALSE, inputs.price, 5))", false),               // 31
                ("ISREF(IF(g.b[0] > 0, g.k[0], g.k[1]))", true),            // 32
                ("ISREF(SUM(g.b))", false),                                 // 33
                ("ISREF(1/0)", false),                                      // 34
                ("ISREF(NA())", false),                                     // 35
                ("ISFORMULA(inputs.calc)", true),                           // 47
                ("ISFORMULA(calc)", true),                                  // 48
                ("ISFORMULA(inputs.price)", false),                         // 49
                ("ISFORMULA(g.b[0])", false),                               // 51
                ("ISFORMULA(g.b[2])", false),                               // 52
                ("ISFORMULA(g.k[0])", true),                                // 53
                ("ISFORMULA(g.k[2])", true),                                // 54
                ("ISFORMULA(INDEX(g.k, 2))", true),                         // 55
                ("ISFORMULA(INDEX(g.b, 3))", false),                        // 56
                ("ISFORMULA(INDEX(INDEX(g.k, 3), 1))", true),               // 57
                ("ISFORMULA(IF(TRUE, inputs.calc, inputs.price))", true),   // 59
                ("ISFORMULA(IF(FALSE, inputs.calc, inputs.price))", false), // 60
            ];
            for (formula, expected) in cases {
                assert_eq!(answer(formula) > 0.5, expected, "{formula}");
            }
        }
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

        fn calculated(text: &str) -> crate::types::ParsedModel {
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
}
