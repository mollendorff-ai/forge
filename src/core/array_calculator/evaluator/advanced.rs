//! Advanced functions: LAMBDA, LET, SWITCH

use super::each_choice::{each_choice, is_by_item};
use super::error_item::{holding, met, AGGREGATE};
use super::{error_item, evaluate, values_equal, EvalContext, EvalError, Expr, Reference, Value};
use num_traits::ToPrimitive;

/// Try to evaluate an advanced function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "LAMBDA" => {
            // LAMBDA(param1, param2, ..., body) - returns a lambda value
            let (params, body) = lambda(args)?;
            Value::Lambda {
                params,
                body,
                names: std::sync::Arc::new(ctx.names_here()),
            }
        },

        "PREV" => prev(args, ctx)?,

        "LET" => {
            // LET(name1, value1, [name2, value2, ...], calculation)
            if args.len() < 3 || args.len().is_multiple_of(2) {
                return Err(EvalError::new(
                    "LET requires pairs of name/value plus a calculation",
                ));
            }

            let mut new_ctx = ctx.clone();

            let num_pairs = (args.len() - 1) / 2;
            for i in 0..num_pairs {
                let name_expr = &args[i * 2];
                let value_expr = &args[i * 2 + 1];

                let name = match name_expr {
                    Expr::Reference(Reference::Scalar(n)) => n.clone(),
                    _ => return Err(EvalError::new("LET variable name must be an identifier")),
                };

                // An error is what the name holds, met by what reads it; an
                // array keeps the errors of its items (ADR-093)
                let value =
                    super::error_item::kept(super::error_item::holding(value_expr, &new_ctx));
                let typed = super::typed::is_typed(value_expr, &new_ctx);
                // A name bound to a reference names what that does, for
                // ISFORMULA, read before the name is bound
                let holds =
                    !typed && super::info::holds_formula(value_expr, &new_ctx) == Some(true);
                let texts = super::info::typed_texts(value_expr, &value, &new_ctx);
                new_ctx.bind(name.clone(), value, typed);
                new_ctx.typed_names.names_text(&name, texts);
                if !typed {
                    new_ctx.typed_names.names_formula(&name, holds);
                }
            }

            // The result is handed on, its items' errors kept (ADR-093)
            super::error_item::holding(&args[args.len() - 1], &new_ctx)?
        },

        "SWITCH" => {
            // An expression, then a value and its result, as in Excel
            if args.len() < 3 {
                return Err(EvalError::new("SWITCH requires at least 3 arguments"));
            }
            switch(args, ctx)?
        },

        _ => return Ok(None),
    };

    Ok(Some(result))
}

/// `SWITCH(expression, value1, result1, [value2, result2], ..., [default])`
fn switch(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let (matches, default) = matched_and_default(args.len());
    let no_match = || EvalError::new("#N/A: SWITCH: no match found");
    let expression = holding(&args[0], ctx)?;
    let mut by_item = is_by_item(&expression);
    let mut known = vec![(0, expression.clone())];
    if !by_item {
        let expression = met(expression, AGGREGATE)?;
        for at in matches.clone() {
            let value = holding(&args[at], ctx)?;
            by_item = is_by_item(&value);
            known.push((at, value.clone()));
            if by_item {
                break;
            }
            if values_equal(&expression, &met(value, AGGREGATE)?) {
                super::typed::record_given(args, Some(at + 1));
                return holding(&args[at + 1], ctx);
            }
        }
    }
    if by_item {
        return Ok(each_choice("SWITCH", args, known, ctx, |items| {
            let expression = items.at(0)?;
            for at in matches.clone() {
                if values_equal(expression, items.at(at)?) {
                    return Ok(at + 1);
                }
            }
            default.ok_or_else(no_match)
        }));
    }
    let default = default.ok_or_else(no_match)?;
    super::typed::record_given(args, Some(default));
    holding(&args[default], ctx)
}

/// The places of the values `SWITCH` matches among its `arguments`, each
/// followed by its result, and of its default when it has one
fn matched_and_default(
    arguments: usize,
) -> (std::iter::StepBy<std::ops::Range<usize>>, Option<usize>) {
    let default = arguments.is_multiple_of(2).then(|| arguments - 1);
    ((1..arguments - 1).step_by(2), default)
}

/// The parameters and the body of `LAMBDA(param1, param2, ..., body)`, the
/// body a copy, so each call evaluates nodes of its own
/// ([`super::typed::record_given`]).
pub(super) fn lambda(args: &[Expr]) -> Result<(Vec<String>, Box<Expr>), EvalError> {
    let Some((body, names)) = args.split_last() else {
        return Err(EvalError::new("LAMBDA requires at least a body"));
    };
    let params = names
        .iter()
        .zip(1..)
        .map(|(param, at)| match param {
            Expr::Reference(Reference::Scalar(name)) => Ok(name.clone()),
            _ => Err(EvalError::new(format!(
                "LAMBDA parameter {at} must be an identifier"
            ))),
        })
        .collect::<Result<_, _>>()?;
    Ok((params, Box::new(body.clone())))
}

/// `PREV(value, first, [back])`: `value` as it is `back` rows up (1 if not
/// given), and `first` in the rows that have no row that far up (ADR-053).
///
/// Only `value` is read in the earlier row; `first` and `back` are read in
/// the row of the formula.
fn prev(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    if !(2..=3).contains(&args.len()) {
        return Err(EvalError::new(
            "PREV takes a value, what to use in the first row, and optionally how many rows back: \
             PREV(balance, 0)",
        ));
    }
    let Some(row) = ctx.row() else {
        return Err(EvalError::new(
            "PREV reads the row above, so it works only in a table's row formula",
        ));
    };
    let back = match args.get(2) {
        None => Some(1),
        Some(expr) => evaluate(expr, ctx)?
            .as_number()
            .filter(|n| n.fract() == 0.0)
            .and_then(|n| n.to_usize())
            .filter(|back| (1..=1_000_000_000).contains(back)),
    };
    let Some(back) = back else {
        return Err(EvalError::new(
            "PREV: the number of rows back must be a whole number, 1 or more",
        ));
    };
    if row < back {
        return evaluate(&args[1], ctx);
    }
    let lag = ctx.lag.get();
    ctx.lag.set(lag + back);
    let value = evaluate(&args[0], ctx);
    ctx.lag.set(lag);
    value
}

/// The body of `callable`, a `LAMBDA`, and the names it reads when it is
/// called with `args`: its parameters and the names of the place the `LAMBDA`
/// is written in, as in Excel, never those of the place that calls it.
///
/// Both are boxed: a `LAMBDA` that calls itself holds them at each level.
pub(super) fn called(
    callable: &Expr,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<(Box<Expr>, Box<EvalContext>), EvalError> {
    let (params, body, mut new_ctx) = match callable {
        // Written where it is called: its names are those here
        Expr::FunctionCall { name, args } if name.eq_ignore_ascii_case("LAMBDA") => {
            let (params, body) = lambda(args)?;
            (params, body, Box::new(ctx.clone()))
        },
        _ => match evaluate(callable, ctx)? {
            Value::Lambda {
                params,
                body,
                names,
            } => (params, body, Box::new(ctx.with_names(&names))),
            _ => return Err(EvalError::new("Cannot call non-lambda value")),
        },
    };
    if args.len() != params.len() {
        return Err(EvalError::new(format!(
            "Lambda expects {} arguments, got {}",
            params.len(),
            args.len()
        )));
    }
    new_ctx.calls.enter();
    for (param, arg) in params.iter().zip(args) {
        // An error is what the parameter holds, met by what reads it, as a
        // LET name does (ADR-093)
        let value = error_item::kept(error_item::holding(arg, ctx));
        new_ctx.bind_arg(param, value, arg, ctx);
    }
    Ok((body, new_ctx))
}

#[cfg(test)]
mod tests {
    use super::super::tests::eval;
    use super::*;

    /// A LAMBDA reads the names of the place it is written in (Excel's
    /// LAMBDA and LET pages: a name's scope is the LET or LAMBDA it is
    /// defined in), not those of its caller. By hand: 0 + 1, 0 + 10, 1 + 2,
    /// 1 + 2 + 3 and, called with 5, 5 + 1 and 5 + 2. Forge gave 2 for the
    /// first two, the caller's name, and refused the third
    #[test]
    fn a_lambda_reads_the_names_of_where_it_is_written() {
        use super::super::tests as h;
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("rate".into(), Value::Number(10.0));
        for (formula, expected) in [
            (
                "LET(a, 1, f, LAMBDA(x, x + a), LAMBDA(a, CHOOSE(1, f)(0))(2))",
                1.0,
            ),
            (
                "LET(f, LAMBDA(x, x + rate), LAMBDA(rate, CHOOSE(1, f)(0))(2))",
                10.0,
            ),
            ("LAMBDA(x, LAMBDA(y, x + y))(1)(2)", 3.0),
            ("LAMBDA(x, LAMBDA(y, LAMBDA(z, x + y + z)))(1)(2)(3)", 6.0),
            (
                "LET(add, LAMBDA(n, LAMBDA(x, x + n)), f, CHOOSE(1, add)(1), g, CHOOSE(1, add)(2), \
                 CHOOSE(1, f)(5) * 10 + CHOOSE(1, g)(5))",
                67.0,
            ),
        ] {
            h::is_exactly_in(formula, &ctx, expected);
        }
    }

    #[test]
    fn test_let() {
        let ctx = EvalContext::new();
        // LET(x, 10, y, 20, x + y)
        assert_eq!(
            eval("LET(x, 10, y, 20, x + y)", &ctx).unwrap(),
            Value::Number(30.0)
        );
    }

    #[test]
    fn test_switch() {
        let ctx = EvalContext::new();
        // SWITCH(2, 1, "one", 2, "two", 3, "three")
        assert_eq!(
            eval("SWITCH(2, 1, \"one\", 2, \"two\", 3, \"three\")", &ctx).unwrap(),
            Value::Text("two".to_string())
        );

        // SWITCH with default
        assert_eq!(
            eval("SWITCH(5, 1, \"one\", 2, \"two\", \"default\")", &ctx).unwrap(),
            Value::Text("default".to_string())
        );
    }

    #[test]
    fn test_lambda() {
        let ctx = EvalContext::new();
        // Create a lambda and call it: LAMBDA(x, x * 2)(5)
        let result = eval("LAMBDA(x, x * 2)(5)", &ctx).unwrap();
        assert_eq!(result, Value::Number(10.0));
    }

    #[test]
    fn test_nested_functions() {
        let ctx = EvalContext::new();
        // Test nested function calls still work
        assert_eq!(eval("LET(a, 5, a * 2)", &ctx).unwrap(), Value::Number(10.0));
    }
}

// ══════════════════════════════════════════════════════════════════════════════
// Integration tests moved from tests/advanced.rs
// ══════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod integration_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_let_function() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "simple_let".to_string(),
            Variable::new(
                "simple_let".to_string(),
                None,
                Some("=LET(x, 10, x * 2)".to_string()),
            ),
        );

        model.add_scalar(
            "multi_var".to_string(),
            Variable::new(
                "multi_var".to_string(),
                None,
                Some("=LET(x, 5, y, 3, x + y)".to_string()),
            ),
        );

        model.add_scalar(
            "dependent".to_string(),
            Variable::new(
                "dependent".to_string(),
                None,
                Some("=LET(a, 10, b, a * 2, b + 5)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let simple = result.scalars.get("simple_let").unwrap().value.unwrap();
        assert!(
            (simple - 20.0).abs() < 0.001,
            "LET(x, 10, x * 2) should return 20, got {simple}"
        );

        let multi = result.scalars.get("multi_var").unwrap().value.unwrap();
        assert!(
            (multi - 8.0).abs() < 0.001,
            "LET(x, 5, y, 3, x + y) should return 8, got {multi}"
        );

        let dep = result.scalars.get("dependent").unwrap().value.unwrap();
        assert!(
            (dep - 25.0).abs() < 0.001,
            "LET(a, 10, b, a * 2, b + 5) should return 25, got {dep}"
        );
    }

    #[test]
    fn test_let_with_aggregation() {
        let mut model = ParsedModel::new();

        let mut sales = Table::new("sales".to_string());
        sales.add_column(Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0, 400.0, 500.0]),
        ));
        model.add_table(sales);

        model.add_scalar(
            "tax".to_string(),
            Variable::new(
                "tax".to_string(),
                None,
                Some("=LET(total, SUM(sales.revenue), rate, 0.1, total * rate)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let tax = result.scalars.get("tax").unwrap().value.unwrap();
        assert!(
            (tax - 150.0).abs() < 0.001,
            "LET with SUM should return 150, got {tax}"
        );
    }

    #[test]
    fn test_switch_function() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "matched".to_string(),
            Variable::new(
                "matched".to_string(),
                None,
                Some("=SWITCH(2, 1, 0.05, 2, 0.10, 3, 0.15)".to_string()),
            ),
        );

        model.add_scalar(
            "with_default".to_string(),
            Variable::new(
                "with_default".to_string(),
                None,
                Some("=SWITCH(4, 1, 100, 2, 200, 50)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let matched = result.scalars.get("matched").unwrap().value.unwrap();
        assert!(
            (matched - 0.10).abs() < 0.001,
            "SWITCH(2, ...) should return 0.10, got {matched}"
        );

        let with_default = result.scalars.get("with_default").unwrap().value.unwrap();
        assert!(
            (with_default - 50.0).abs() < 0.001,
            "SWITCH(4, ..., 50) should return default 50, got {with_default}"
        );
    }

    #[test]
    fn test_lambda_function() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "double".to_string(),
            Variable::new(
                "double".to_string(),
                None,
                Some("=LAMBDA(x, x * 2)(5)".to_string()),
            ),
        );

        model.add_scalar(
            "add".to_string(),
            Variable::new(
                "add".to_string(),
                None,
                Some("=LAMBDA(x, y, x + y)(3, 4)".to_string()),
            ),
        );

        model.add_scalar(
            "compound".to_string(),
            Variable::new(
                "compound".to_string(),
                None,
                Some("=LAMBDA(p, r, n, p * (1 + r) ^ n)(1000, 0.05, 10)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let double = result.scalars.get("double").unwrap().value.unwrap();
        assert!(
            (double - 10.0).abs() < 0.001,
            "LAMBDA(x, x*2)(5) should return 10, got {double}"
        );

        let add = result.scalars.get("add").unwrap().value.unwrap();
        assert!(
            (add - 7.0).abs() < 0.001,
            "LAMBDA(x, y, x+y)(3, 4) should return 7, got {add}"
        );

        let compound = result.scalars.get("compound").unwrap().value.unwrap();
        assert!(
            (compound - 1628.89).abs() < 0.1,
            "LAMBDA compound interest should return ~1628.89, got {compound}"
        );
    }

    #[test]
    fn test_let_function_simple() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        data.row_formulas.insert(
            "result".to_string(),
            "=LET(x, value * 2, x + 5)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let col = result
            .tables
            .get("data")
            .unwrap()
            .columns
            .get("result")
            .unwrap();
        let values = col.values.numbers().unwrap();
        let values = values.as_ref();
        assert_exact!(values[0], 25.0);
        assert_exact!(values[1], 45.0);
        assert_exact!(values[2], 65.0);
    }

    #[test]
    fn test_switch_with_default() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "code".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 99.0]),
        ));
        data.row_formulas.insert(
            "label".to_string(),
            "=SWITCH(code, 1, 100, 2, 200, 0)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let col = result
            .tables
            .get("data")
            .unwrap()
            .columns
            .get("label")
            .unwrap();
        let values = col.values.numbers().unwrap();
        let values = values.as_ref();
        assert_exact!(values[0], 100.0);
        assert_exact!(values[1], 200.0);
        assert_exact!(values[2], 0.0);
    }

    #[test]
    fn test_lambda_with_multiple_args() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "a".to_string(),
            ColumnValue::Number(vec![2.0, 3.0]),
        ));
        data.add_column(Column::new(
            "b".to_string(),
            ColumnValue::Number(vec![3.0, 4.0]),
        ));
        data.row_formulas.insert(
            "product".to_string(),
            "=LAMBDA(x, y, x * y)(a, b)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let col = result
            .tables
            .get("data")
            .unwrap()
            .columns
            .get("product")
            .unwrap();
        let values = col.values.numbers().unwrap();
        let values = values.as_ref();
        assert_exact!(values[0], 6.0, "2 * 3 = 6");
        assert_exact!(values[1], 12.0, "3 * 4 = 12");
    }

    #[test]
    fn test_let_function_v2() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "let_result".to_string(),
            Variable::new(
                "let_result".to_string(),
                None,
                Some("=LET(x, 10, y, 20, x + y)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let let_val = result.scalars.get("let_result").unwrap().value.unwrap();
        assert_exact!(let_val, 30.0, "LET(x, 10, y, 20, x + y) should return 30");
    }

    #[test]
    fn test_lambda_function_v2() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "lambda_result".to_string(),
            Variable::new(
                "lambda_result".to_string(),
                None,
                Some("=LAMBDA(x, x * 2)(5)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let lambda_val = result.scalars.get("lambda_result").unwrap().value.unwrap();
        assert_exact!(lambda_val, 10.0, "LAMBDA(x, x * 2)(5) should return 10");
    }

    #[test]
    fn test_switch_function_v2() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "code".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        data.row_formulas.insert(
            "value".to_string(),
            "=SWITCH(code, 1, 100, 2, 200, 3, 300, 0)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        let model = result.unwrap();
        assert_eq!(
            model.tables["data"].columns["value"].values,
            ColumnValue::Number(vec![100.0, 200.0, 300.0])
        );
    }

    #[test]
    fn test_switch_match_first() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "x".to_string(),
            Variable::new("x".to_string(), Some(1.0), None),
        );
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(x, 1, 100, 2, 200, -1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), 100.0);
    }

    #[test]
    fn test_switch_default_value() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "x".to_string(),
            Variable::new("x".to_string(), Some(99.0), None),
        );
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(x, 1, 100, 2, 200, -1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), -1.0);
    }

    #[test]
    fn test_switch_insufficient_args() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(1, 2)".to_string()),
            ),
        );
        // An expression, a value and its result at least, as in Excel
        let calculator = ArrayCalculator::new(model);
        let error = calculator.calculate_all().unwrap_err().to_string();
        assert!(
            error.contains("SWITCH requires at least 3 arguments"),
            "{error}"
        );
    }

    #[test]
    fn test_lambda_single_param() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LAMBDA(x, x*2)(5)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), 10.0);
    }

    #[test]
    fn test_let_simple() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(x, 10, x*2)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), 20.0);
    }

    #[test]
    fn test_let_multiple_vars() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(x, 10, y, 20, x+y)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), 30.0);
    }
}

// ══════════════════════════════════════════════════════════════════════════════
// Edge case tests moved from tests/advanced_function_edge_cases.rs
// ══════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod edge_case_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{ParsedModel, Variable};

    // LET Tests

    #[test]
    fn test_let_single() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(x, 5, x * 2)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(10.0));
    }

    #[test]
    fn test_let_two_vars() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(x, 5, y, 3, x + y)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(8.0));
    }

    #[test]
    fn test_let_dependent() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(x, 5, y, x * 2, y + 1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(11.0));
    }

    #[test]
    fn test_let_with_sum() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(x, SUM(1,2,3), x * 2)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(12.0));
    }

    #[test]
    fn test_let_nested() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(a, 2, b, LET(c, a*2, c+1), b)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(5.0));
    }

    #[test]
    fn test_let_complex() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LET(rate, 0.08, price, 100, price * (1 + rate))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(108.0));
    }

    // SWITCH Tests

    #[test]
    fn test_switch_first() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(1, 1, 100, 2, 200, 999)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(100.0));
    }

    #[test]
    fn test_switch_last() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(2, 1, 100, 2, 200, 999)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(200.0));
    }

    #[test]
    fn test_switch_default() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(99, 1, 100, 2, 200, 999)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(999.0));
    }

    #[test]
    fn test_switch_numeric() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SWITCH(2, 1, 10, 2, 20, 3, 30)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(20.0));
    }

    // IFS Tests

    #[test]
    fn test_ifs_first_true() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=IFS(TRUE, 1, FALSE, 2)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(1.0));
    }

    #[test]
    fn test_ifs_second_true() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=IFS(FALSE, 1, TRUE, 2)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(2.0));
    }

    #[test]
    fn test_ifs_with_comparison() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=IFS(5>10, 100, 5<10, 200)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(200.0));
    }

    #[test]
    fn test_ifs_with_and() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=IFS(AND(1>0, 2>0), 100, TRUE, 200)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(100.0));
    }

    #[test]
    fn test_ifs_with_or() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=IFS(OR(1>10, 2>10), 100, TRUE, 200)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(200.0));
    }

    /// An error where the rows back go is that error
    #[test]
    fn prev_rows_back_that_fail_fail() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("x", h::numbers(&[1.0, 2.0]))]).with_row(1, 2);
        let e = h::error_in("PREV(t.x, 0, 1/0)", &ctx);
        assert!(e.contains("Division by zero"), "{e}");
        assert!(h::error_in("PREV(t.x, 0, 1.5)", &ctx).contains("whole number"));
        assert!(h::error_in("PREV(t.x, 0, 1E+10)", &ctx).contains("whole number"));
    }

    /// SWITCH compares its value with each case as `=` does, so a date is its
    /// day number (ADR-054, decision 1; Excel's SWITCH page: the value is
    /// compared with each case, and in Excel a date is the number 45306 for
    /// 2024-01-15, by hand the days from 1899-12-30). So
    /// SWITCH(DATE(2024, 1, 15), 45306, "a", "b") is "a", and so is a date
    /// column's cell and a date written in the formula; a number that is
    /// another day is "b"
    #[test]
    fn a_date_as_switch_value_is_its_day_number() {
        use crate::core::array_calculator::evaluator::tests::{self as h, eval};
        use crate::core::array_calculator::evaluator::Value;
        let ctx = h::table(&[("d", h::texts(&["2024-01-15"]))]);
        for (formula, expected) in [
            ("SWITCH(DATE(2024, 1, 15), 45306, \"a\", \"b\")", "a"),
            ("SWITCH(INDEX(t.d, 1), 45306, \"a\", \"b\")", "a"),
            ("SWITCH(\"2024-01-15\", 45306, \"a\", \"b\")", "a"),
            ("SWITCH(45306, DATE(2024, 1, 15), \"a\", \"b\")", "a"),
            ("SWITCH(DATE(2024, 1, 15), 45307, \"a\", \"b\")", "b"),
            (
                "SWITCH(DATE(2024, 1, 15), DATE(2024, 1, 15), \"a\", \"b\")",
                "a",
            ),
        ] {
            assert_eq!(
                eval(formula, &ctx),
                Ok(Value::Text(expected.to_string())),
                "{formula}"
            );
        }
    }

    /// A LAMBDA's parameters and a LET's names must be names; an error in
    /// any part of LET or SWITCH is passed on; SWITCH with no match and no
    /// default is #N/A
    #[test]
    fn names_errors_and_no_match() {
        use crate::core::array_calculator::evaluator::tests::fails_with;
        fails_with("LAMBDA(1, 2)", "LAMBDA parameter 1 must be an identifier");
        fails_with(
            "LAMBDA(1, 2)(3)",
            "LAMBDA parameter 1 must be an identifier",
        );
        fails_with("LET(1, 2, 3)", "LET variable name must be an identifier");
        for formula in [
            "LET(x, nope, x)",
            "LET(x, 1, nope)",
            "SWITCH(nope, 1, 2)",
            "SWITCH(1, nope, 2)",
            "SWITCH(1, 1, nope)",
            "SWITCH(1, 2, 3, nope)",
        ] {
            fails_with(formula, "Unknown variable: nope");
        }
        fails_with("SWITCH(1, 2, 3)", "#N/A: SWITCH: no match found");
    }
}
