//! Conditional functions: IF, IFERROR, IFNA, IFS
//!
//! Functions: IF, IFERROR, IFNA, IFS

use crate::core::array_calculator::evaluator::error_item::{holding, kept, met, AGGREGATE};
use crate::core::array_calculator::evaluator::typed;
use crate::core::array_calculator::evaluator::{
    evaluate, is_na_error, require_args, require_args_range, EvalContext, EvalError, Expr, Grid,
    Value,
};

/// Text as Excel reads it as a condition: TRUE or FALSE (in any case) is
/// that value, and a date its day number, which is TRUE (ADR-054); any other
/// text is no logical value (E-LOGICAL-TYPED-TEXT)
pub(super) fn text_condition(text: &str) -> Option<bool> {
    match text.to_uppercase().as_str() {
        "TRUE" => Some(true),
        "FALSE" => Some(false),
        // A date's day number is 61 or more, never 0: TRUE
        _ => crate::core::array_calculator::evaluator::excel_date_serial(text).map(|_| true),
    }
}

/// A value read as one condition of IF, IFS or NOT: a number is TRUE unless
/// it is 0, an empty cell is FALSE, and text is read by [`text_condition`];
/// other text is #VALUE!, as in Excel (`IF("x", 1, 2)`, `IF("1", 1, 2)`)
pub(super) fn condition(name: &str, value: &Value) -> Result<bool, EvalError> {
    match value {
        Value::Text(text) => text_condition(text).ok_or_else(|| {
            EvalError::new(format!(
                "#VALUE!: {name}'s condition is the text \"{text}\", which is neither TRUE nor FALSE"
            ))
        }),
        // The callers hand on an array of one value only
        Value::Array(items) => items.first().map_or(Ok(false), |only| condition(name, only)),
        // An item of an array condition in error (ADR-093)
        Value::Error(e) => Err(e.clone()),
        other => Ok(other.is_truthy()),
    }
}

/// Evaluate IF function - conditional evaluation
pub fn eval_if(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range(name, args, 2, 3)?;
    let condition = holding(&args[0], ctx)?;
    if let Value::Array(conditions) = &condition {
        if conditions.len() != 1 {
            typed::forget_given(args);
            return Ok(eval_if_array(conditions, args, ctx).shaped_like(conditions));
        }
    }
    // IF of an error is that error, in Excel too
    let condition = met(condition, AGGREGATE)?;
    // The call says which argument it gave, so the type is not read from a
    // second reading of a condition that may be volatile
    // (an IF with no else gives FALSE: the argument at 2 is none)
    let holds = self::condition(name, &condition)?;
    let at = if holds { 1 } else { 2 };
    typed::record_given(args, Some(at));
    // The result keeps its items' errors for what reads them (ADR-093)
    if holds {
        holding(&args[1], ctx)
    } else if args.len() > 2 {
        holding(&args[2], ctx)
    } else {
        Ok(Value::Boolean(false))
    }
}

/// Evaluate IF with an array condition, choosing a result for each element.
///
/// With no else branch a false element becomes Null, which aggregates skip,
/// so `AVERAGE(IF(a > 1, a))` averages only the matching values.
///
/// Excel and `LibreOffice` give each element its own result, so an error in
/// one element of a branch is an error only where that branch is chosen:
/// `SUM(IF(a > 0, 10 / a, 0))` with a = 0, 1, 2 is 15, and a branch no
/// element chooses is never an error. An element's error, of its condition
/// (text that is no logical value is #VALUE!) or of the branch it chooses,
/// is kept in its item (ADR-093). A branch that is an error as a whole is
/// evaluated again for each element that chooses it, at that element's row.
fn eval_if_array(conditions: &Grid, args: &[Expr], ctx: &EvalContext) -> Value {
    let rows = conditions.len();
    let when_true = holding(&args[1], ctx);
    let when_false = args.get(2).map(|arg| (arg, holding(arg, ctx)));
    let mut by_row = None;
    // The argument each item is given, so that N reads the item by it
    let mut given = Vec::with_capacity(rows);
    let items = conditions
        .iter()
        .enumerate()
        .map(|(row, item)| {
            let mut chosen = |arg, whole| chosen_element(arg, whole, row, rows, ctx, &mut by_row);
            let holds = condition("IF", item);
            // With no else the argument at 2 is none; an item whose condition
            // is in error is never read
            given.push(if matches!(holds, Ok(true)) { 1 } else { 2 });
            kept(holds.and_then(|holds| {
                if holds {
                    chosen(&args[1], &when_true)
                } else if let Some((arg, whole)) = &when_false {
                    chosen(arg, whole)
                } else {
                    Ok(Value::Null)
                }
            }))
        })
        .collect::<Vec<_>>();
    typed::record_items(args, conditions.columns(), given);
    Value::Array(items.into())
}

/// The element at `row` of the branch `arg`, whose value as a whole is
/// `whole`: when that is an error, the branch at that row alone (in a context
/// made once, in `by_row`), unless a row formula is already at one row
fn chosen_element(
    arg: &Expr,
    whole: &Result<Value, EvalError>,
    row: usize,
    rows: usize,
    ctx: &EvalContext,
    by_row: &mut Option<EvalContext>,
) -> Result<Value, EvalError> {
    match whole {
        Ok(value) => element(value, row, rows),
        Err(error) if ctx.row().is_some() => Err(error.clone()),
        Err(_) => {
            let row_ctx = by_row.get_or_insert_with(|| {
                let mut row_ctx = ctx.clone();
                row_ctx.row_count = Some(rows);
                row_ctx.hidden_row.set(0);
                row_ctx.whole_args.borrow_mut().clear();
                row_ctx
            });
            row_ctx.current_row = Some(row);
            element(&holding(arg, row_ctx)?, row, rows)
        },
    }
}

/// The element at `row` of a branch's value: an array of one value per
/// condition, one value for all, or a scalar
fn element(branch: &Value, row: usize, rows: usize) -> Result<Value, EvalError> {
    match branch {
        Value::Array(items) if items.len() == rows => Ok(items[row].clone()),
        Value::Array(items) if items.len() == 1 => Ok(items[0].clone()),
        Value::Array(items) => Err(EvalError::new(format!(
            "IF: condition has {rows} values but a result has {}",
            items.len()
        ))),
        scalar => Ok(scalar.clone()),
    }
}

/// Evaluate IFERROR function - returns fallback value on error
/// In Excel, IFERROR catches ALL errors including #N/A
pub fn eval_iferror(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    // An empty cell is no error: it stays empty, which reads as 0 (ADR-059)
    let value = evaluate(&args[0], ctx);
    // The call says which argument it gave, as IF does, so the text it
    // hands on stays text to N (E-IFERROR-HANDS-ON-TYPED-TEXT)
    typed::record_given(args, Some(usize::from(value.is_err())));
    value.or_else(|_| evaluate(&args[1], ctx))
}

/// Evaluate IFNA function - returns fallback value when result is NA (null)
pub fn eval_ifna(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    // #N/A (NA() or a lookup that finds nothing) gives the fallback; any
    // other error stays an error, as in Excel
    let value = evaluate(&args[0], ctx);
    let fallback = matches!(&value, Err(e) if is_na_error(e));
    // The call says which argument it gave, as IFERROR does
    typed::record_given(args, Some(usize::from(fallback)));
    if fallback {
        evaluate(&args[1], ctx)
    } else {
        value
    }
}

/// Evaluate IFS function - multiple condition checks
pub fn eval_ifs(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    // IFS(condition1, value1, condition2, value2, ...)
    // Returns the value corresponding to the first TRUE condition
    if args.is_empty() || !args.len().is_multiple_of(2) {
        return Err(EvalError::new(
            "IFS requires an even number of arguments (condition, value pairs)",
        ));
    }
    for (pair, at) in args.chunks(2).zip((0..).step_by(2)) {
        let condition = evaluate(&pair[0], ctx)?;
        if matches!(&condition, Value::Array(items) if items.len() != 1) {
            return Err(EvalError::new("IFS: a condition must be a single value"));
        }
        if self::condition("IFS", &condition)? {
            typed::record_given(args, Some(at + 1));
            return holding(&pair[1], ctx);
        }
    }
    typed::forget_given(args);
    Err(EvalError::new(
        "#N/A: IFS: no condition is TRUE (consider adding TRUE as the last condition)",
    ))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use super::*;
    use crate::core::array_calculator::evaluator::tests::array_ctx;

    #[test]
    fn test_if() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("IF(5 > 3, \"yes\", \"no\")", &ctx).unwrap(),
            Value::Text("yes".to_string())
        );
        assert_eq!(
            eval("IF(5 < 3, \"yes\", \"no\")", &ctx).unwrap(),
            Value::Text("no".to_string())
        );
    }

    #[test]
    fn test_if_edge_cases() {
        let ctx = EvalContext::new();
        // IF(2, 100, 200) = 100 (nonzero condition)
        assert_eq!(eval("IF(2, 100, 200)", &ctx).unwrap(), Value::Number(100.0));
        // IF(0, 100, 200) = 200 (zero condition)
        assert_eq!(eval("IF(0, 100, 200)", &ctx).unwrap(), Value::Number(200.0));
    }

    #[test]
    fn test_iferror() {
        let ctx = EvalContext::new();
        // Division by zero returns the fallback value
        assert_eq!(eval("IFERROR(1/0, 0)", &ctx).unwrap(), Value::Number(0.0));
        // No error returns the original value
        assert_eq!(eval("IFERROR(10/2, 0)", &ctx).unwrap(), Value::Number(5.0));
    }

    #[test]
    fn test_iferror_catches_na() {
        let ctx = EvalContext::new();
        // IFERROR should catch NA() as an error (Excel-compatible)
        assert_eq!(
            eval("IFERROR(NA(), 10)", &ctx).unwrap(),
            Value::Number(10.0)
        );
        // Nested: IFERROR catches NA, returns 10, ISERROR(10) = FALSE
        assert_eq!(
            eval("IF(ISERROR(IFERROR(NA(), 10)), 1, 0)", &ctx).unwrap(),
            Value::Number(0.0)
        );
    }

    #[test]
    fn test_iferror_edge_cases_comprehensive() {
        let ctx = EvalContext::new();

        // Edge case 1: IFERROR(1/0, -1) = -1 (div by zero caught)
        assert_eq!(eval("IFERROR(1/0, -1)", &ctx).unwrap(), Value::Number(-1.0));

        // Edge case 2: IFERROR(5, -1) = 5 (no error)
        assert_eq!(eval("IFERROR(5, -1)", &ctx).unwrap(), Value::Number(5.0));

        // Edge case 3: IFERROR(10/2, -1) = 5 (division ok)
        assert_eq!(eval("IFERROR(10/2, -1)", &ctx).unwrap(), Value::Number(5.0));

        // Edge case 6: IFERROR(SQRT(-1), -1) = -1 (sqrt negative caught)
        assert_eq!(
            eval("IFERROR(SQRT(-1), -1)", &ctx).unwrap(),
            Value::Number(-1.0)
        );

        // Edge case 7: IFERROR(LOG10(0), -1) = -1 (log zero caught)
        assert_eq!(
            eval("IFERROR(LOG10(0), -1)", &ctx).unwrap(),
            Value::Number(-1.0)
        );

        // Edge case 8: IFERROR(LN(0), -1) = -1 (ln zero caught)
        assert_eq!(
            eval("IFERROR(LN(0), -1)", &ctx).unwrap(),
            Value::Number(-1.0)
        );

        // Edge case 12: IFERROR(MOD(5, 0), -1) = -1 (mod by zero caught)
        assert_eq!(
            eval("IFERROR(MOD(5, 0), -1)", &ctx).unwrap(),
            Value::Number(-1.0)
        );
    }

    #[test]
    fn test_iferror_nested_edge_case() {
        let ctx = EvalContext::new();

        // Edge case 9: IFERROR(IFERROR(1/0, 1/0), -99) = -99 (nested)
        // Inner IFERROR tries to catch 1/0 but fallback is also 1/0 (error)
        // Outer IFERROR catches that error and returns -99
        assert_eq!(
            eval("IFERROR(IFERROR(1/0, 1/0), -99)", &ctx).unwrap(),
            Value::Number(-99.0)
        );

        // Additional nested test with valid fallback
        assert_eq!(
            eval("IFERROR(IFERROR(1/0, 42), 99)", &ctx).unwrap(),
            Value::Number(42.0)
        );
    }

    #[test]
    fn test_if_lazy_evaluation() {
        let ctx = EvalContext::new();

        // Edge case 4: IF(FALSE, 1/0, 5) = 5 (lazy eval - false branch not evaluated)
        assert_eq!(eval("IF(FALSE, 1/0, 5)", &ctx).unwrap(), Value::Number(5.0));

        // Edge case 5: IF(TRUE, 10, 1/0) = 10 (lazy eval - false branch not evaluated)
        assert_eq!(
            eval("IF(TRUE, 10, 1/0)", &ctx).unwrap(),
            Value::Number(10.0)
        );

        // Additional lazy eval test: IF(0, SQRT(-1), 100) = 100
        // True branch (error) should not be evaluated when condition is false
        assert_eq!(
            eval("IF(0, SQRT(-1), 100)", &ctx).unwrap(),
            Value::Number(100.0)
        );

        // Additional lazy eval test: IF(1, 200, MOD(5, 0)) = 200
        // False branch (error) should not be evaluated when condition is true
        assert_eq!(
            eval("IF(1, 200, MOD(5, 0))", &ctx).unwrap(),
            Value::Number(200.0)
        );

        // Additional lazy eval test: IF(1, LN(0), 300) = error (true branch is evaluated and has error)
        let result = eval("IF(1, LN(0), 300)", &ctx);
        assert!(result.is_err());

        // Additional lazy eval test: IF(0, 400, LOG10(0)) = error (false branch is evaluated and has error)
        let result = eval("IF(0, 400, LOG10(0))", &ctx);
        assert!(result.is_err());
    }

    #[test]
    fn test_ifs() {
        let ctx = EvalContext::new();
        // First matching condition returns its value
        assert_eq!(
            eval(
                "IFS(5>10, \"big\", 5>3, \"medium\", TRUE(), \"small\")",
                &ctx
            )
            .unwrap(),
            Value::Text("medium".to_string())
        );
        // First condition matches
        assert_eq!(
            eval("IFS(1, \"first\", 1, \"second\")", &ctx).unwrap(),
            Value::Text("first".to_string())
        );
    }

    #[test]
    fn test_ifs_no_match() {
        let ctx = EvalContext::new();
        // No matching condition returns error
        let result = eval("IFS(0, \"no\", 0, \"nope\")", &ctx);
        assert!(result.is_err());
    }

    #[test]
    fn test_ifs_invalid_args() {
        let ctx = EvalContext::new();
        // Odd number of args is invalid
        let result = eval("IFS(1, \"yes\", 0)", &ctx);
        assert!(result.is_err());
    }

    #[test]
    fn test_ifna() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("valid".to_string(), Value::Number(10.0));
        // Non-null value returns the value
        assert_eq!(eval("IFNA(valid, 0)", &ctx).unwrap(), Value::Number(10.0));
    }

    #[test]
    fn test_if_with_array_condition() {
        let ctx = array_ctx();
        assert_eq!(
            eval("SUM(IF(p.a > 1, p.b, 0))", &ctx).unwrap(),
            Value::Number(50.0)
        );
        assert_eq!(
            eval("SUM(IF(p.a > 1, 1, p.b))", &ctx).unwrap(),
            Value::Number(12.0)
        );
        // No else branch: false elements are skipped, not counted as zero
        assert_eq!(
            eval("AVERAGE(IF(p.a > 1, p.b))", &ctx).unwrap(),
            Value::Number(25.0)
        );
    }

    /// A condition of one value is that value; with no else, false is FALSE
    #[test]
    fn a_one_value_condition_and_no_else() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("IF({TRUE}, 1, 2)", 1.0);
        assert!(!h::truth("IF(FALSE, 1)"));
    }

    /// With a condition of several values, a one-value result is used for
    /// each, a result of as many values is taken value by value, and a result
    /// of another length is an error; an error in a result is the error
    #[test]
    fn array_conditions_and_their_results() {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::{EvalContext, Value};
        let ctx = EvalContext::new();
        let n = Value::Number;
        assert_eq!(
            h::eval("IF({1, 0}, {5}, {7, 8})", &ctx).unwrap(),
            Value::Array(crate::core::array_calculator::evaluator::Grid::row(vec![
                n(5.0),
                n(8.0)
            ]))
        );
        h::fails_with(
            "IF({1, 0, 1}, {1, 2}, 0)",
            "IF: condition has 3 values but a result has 2",
        );
        h::fails_with("IF({1, 0}, 1/0, 2)", "Division by zero");
        h::fails_with("IF({1, 0}, 1, 1/0)", "Division by zero");
        h::fails_with("IFS(1/0, 1)", "Division by zero");
    }

    /// An array IF chooses each element's result, so an error in a branch
    /// is an error only where that branch is chosen, as in Excel and
    /// `LibreOffice`: with a = 0, 1, 2, `10 / a` is 10 and 5 in the rows that
    /// choose it (15 by hand), and `1 / 0` that no row chooses is no error
    #[test]
    fn an_error_in_a_branch_counts_only_where_it_is_chosen() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("a", h::numbers(&[0.0, 1.0, 2.0]))]);
        h::is_exactly_in("SUM(IF(t.a > 0, 10 / t.a, 0))", &ctx, 15.0);
        h::is_exactly_in("SUM(IF(t.a = 0, 0, 10 / t.a))", &ctx, 15.0);
        h::is_exactly_in("SUM(IF(t.a > 5, 1 / 0, 1))", &ctx, 3.0);
        // A row that chooses the error is the error
        h::fails_in("SUM(IF(t.a >= 0, 10 / t.a, 0))", &ctx, "Division by zero");
        // In a row formula, a whole column read by SUM is read the same way
        let row = ctx.with_row(0, 3);
        h::is_exactly_in("SUM(IF(t.a > 0, 10 / t.a, 0))", &row, 15.0);
        // An array condition in a row formula, outside a whole column: its
        // branches are already at the formula's row, so their error stays
        h::fails_in("IF({1, 0}, 1 / t.a, 2)", &row, "Division by zero");
    }

    /// An element's error stays in its item (ADR-093): of its condition, or of
    /// a branch that is an error as a whole and is worked again at the row
    /// that chooses it. By hand: 1/{1;0} > 0 is {TRUE;#DIV/0!}; ISEVEN of a
    /// whole column is refused, and at rows 2 and 3 is FALSE (1) and TRUE
    /// (2), so the sum is 5 + 0 + 1; ISEVEN("x") is #VALUE!, one item in
    /// error of three. An array of one item in error is its error
    #[test]
    fn an_elements_error_stays_in_its_item() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("SUMPRODUCT(--ISERROR(IF(1 / {1;0} > 0, 1, 2)))", 1.0);
        h::fails_with("IF(1 / {0}, 1, 2)", "Division by zero");
        h::fails_with("NOT(1 / {0})", "Division by zero");
        let ctx = h::table(&[
            ("a", h::numbers(&[0.0, 1.0, 2.0])),
            ("s", h::texts(&["2", "x", "4"])),
        ]);
        h::is_exactly_in("SUM(IF(t.a > 0, --ISEVEN(t.a), 5))", &ctx, 6.0);
        h::is_exactly_in(
            "SUMPRODUCT(--ISERROR(IF(t.a >= 0, ISEVEN(t.s), 0)))",
            &ctx,
            1.0,
        );
    }

    /// E-LOGICAL-TYPED-TEXT: text as a condition is a logical value only when
    /// it is TRUE or FALSE; any other text, numeric text and a padded
    /// " TRUE" included, is #VALUE! in IF, IFS and NOT. The maintainer's
    /// Excel for iPhone, 2026-12-12 (`validation/sweep/excel_asked.py`, rows
    /// 38 to 43): NOT("x"), IF("x",1,2), IF("",1,2), IF("1",1,2),
    /// IF(" TRUE",1,2) and IFS("x",1,TRUE,2) are #VALUE!
    #[test]
    fn typed_text_as_a_condition() {
        use crate::core::array_calculator::evaluator::tests as h;
        for formula in [
            "NOT(\"x\")",
            "IF(\"x\", 1, 2)",
            "IF(\"\", 1, 2)",
            "IF(\"1\", 1, 2)",
            "IF(\" TRUE\", 1, 2)",
            "IFS(\"x\", 1, TRUE, 2)",
        ] {
            h::fails_with(formula, "#VALUE!");
        }
        // TRUE and FALSE written as text are those values
        h::is_exactly("IF(\"TRUE\", 1, 2)", 1.0);
        h::is_exactly("IF(\"FALSE\", 1, 2)", 2.0);
        assert!(!h::truth("NOT(\"TRUE\")"));
        h::is_exactly("IFS(\"FALSE\", 1, \"TRUE\", 2)", 2.0);
    }

    /// An array of one text is that text: `IF({"x"}, 1, 2)` is #VALUE! as
    /// `IF("x", 1, 2)` is (the maintainer's Excel, row 39), and
    /// `IF({"TRUE"}, 1, 2)` 1. Each element of a longer array is read by the
    /// same rule: "TRUE" and "FALSE" are those values and a date is TRUE
    /// (its day number, ADR-054), so over `{"TRUE", "FALSE", "2026-01-31"}`
    /// IF gives 1, 0, 1 and NOT FALSE, TRUE, FALSE. Text that is no logical
    /// value is #VALUE! in its element, as in Excel (ADR-093; it was FALSE,
    /// as Forge held no error inside an array): IF({"x", TRUE}, 1, 0) is
    /// {#VALUE!, 1}, which SUM meets
    #[test]
    fn an_array_condition_reads_text_by_the_same_rule() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::fails_with("IF({\"x\"}, 1, 2)", "#VALUE!");
        h::is_exactly("IF({\"TRUE\"}, 1, 2)", 1.0);
        h::is_exactly(
            "SUMPRODUCT(IF({\"TRUE\", \"FALSE\", \"2026-01-31\"}, 1, 0), {1, 10, 100})",
            101.0,
        );
        h::is_exactly(
            "SUMPRODUCT(--NOT({\"TRUE\", \"FALSE\", \"2026-01-31\"}), {1, 10, 100})",
            10.0,
        );
        h::fails_with("SUM(IF({\"x\", TRUE}, 1, 0))", "#VALUE!");
        h::is_exactly("SUMPRODUCT(--ISERROR(IF({\"x\", TRUE}, 1, 0)))", 1.0);
        h::is_exactly("SUMPRODUCT(--ISERROR(NOT({\"x\", TRUE})))", 1.0);
        h::is_exactly("SUMPRODUCT(--IFERROR(NOT({\"x\", FALSE}), FALSE))", 1.0);
    }

    /// A date written in a formula is a date in Forge (ADR-060, as
    /// `DATE(2026, 1, 31)` gives the same text), so as a condition it is its
    /// day number, which is TRUE (ADR-054, decision 1)
    #[test]
    fn a_date_as_a_condition_is_true() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("IF(DATE(2026, 1, 31), 1, 2)", 1.0);
        h::is_exactly("IF(\"2026-01-31\", 1, 2)", 1.0);
        assert!(!h::truth("NOT(DATE(2026, 1, 31))"));
    }

    /// A date given as a scalar of the model (`when: 2024-01-15`) or as a
    /// date column's cell or whole column is its day number wherever a
    /// condition reads it (ADR-054, decision 1). Excel holds the date as the
    /// number 45306 (2024-01-15 less 1899-12-30, by hand), which is TRUE as a
    /// condition (IF's page: a number other than 0 is TRUE). The figures:
    /// IF(when, 1, 2) 1, AND(when, TRUE) 1 (TRUE), NOT(when) 0 (FALSE),
    /// IFS(when, 1, TRUE, 2) 1, AND(g.d) 1, OR(g.d) 1, XOR(g.d) 0 (two TRUE),
    /// IF(INDEX(g.d, 1), 1, 2) 1, SWITCH(when, 45306, 1, 2) 1
    #[test]
    fn a_date_of_the_model_as_a_condition_is_true() {
        use crate::core::array_calculator::ArrayCalculator;
        let cases = [
            ("=IF(i.when, 1, 2)", 1.0),
            ("=IF(AND(i.when, TRUE), 1, 0)", 1.0),
            ("=IF(NOT(i.when), 1, 0)", 0.0),
            ("=IFS(i.when, 1, TRUE, 2)", 1.0),
            ("=IF(AND(g.d), 1, 0)", 1.0),
            ("=IF(OR(g.d), 1, 0)", 1.0),
            ("=IF(XOR(g.d), 1, 0)", 0.0),
            ("=IF(INDEX(g.d, 1), 1, 2)", 1.0),
            ("=SWITCH(i.when, 45306, 1, 2)", 1.0),
        ];
        let got: Vec<Option<f64>> = cases
            .iter()
            .map(|(formula, _)| {
                let text = format!(
                    "_forge_version: \"5.4.0\"\ni:\n  when: 2024-01-15\ng:\n  d: [2024-01-15, 2024-02-01]\ns:\n  x: {{formula: '{formula}'}}\n"
                );
                crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
                    .ok()
                    .and_then(|model| ArrayCalculator::new(model).calculate_all().ok())
                    .and_then(|model| model.scalars.get("s.x").and_then(|s| s.value))
            })
            .collect();
        let expected: Vec<Option<f64>> = cases.iter().map(|(_, v)| Some(*v)).collect();
        assert_eq!(got, expected);
    }

    /// The scalar `s.x`, the formula given, calculated in `model`; `None`
    /// when the model does not calculate
    fn scalar_of(model: &str, formula: &str) -> Option<f64> {
        use crate::core::array_calculator::ArrayCalculator;
        let text = format!("{model}s:\n  x: {{formula: {formula:?}}}\n");
        crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
            .ok()
            .and_then(|model| ArrayCalculator::new(model).calculate_all().ok())
            .and_then(|model| model.scalars.get("s.x").and_then(|s| s.value))
    }

    /// Blind cases (ADR-090) of E-DATE-READ-AS-A-NUMBER, written by a fresh
    /// agent on Sonnet 5.5 from the roadmap item and Excel's pages alone
    /// (2026-12-13), on the model it was given; each figure and source as it
    /// wrote them. The ones it could express in Gnumeric's suite are in
    /// `validation/gnumeric/tests/functions/dates_as_conditions.yaml` too
    #[test]
    fn dates_as_conditions_blind() {
        const MODEL: &str = "_forge_version: \"5.4.0\"\ni:\n  when: 2024-01-15\n  zero: 0\ng:\n  d: [2024-01-15, 2024-02-01, 2023-12-31]\n  n: [0, 1, 2]\n  t: [\"x\", \"\", \"y\"]\n";
        let cases: [(&str, &str, f64, &str); 77] = [
            ("if_scalar_date", "=IF(i.when, 1, 0)", 1.0, "IF rule: a number is TRUE unless 0; 2024-01-15 is serial 45306, non-zero, so TRUE -> 1"),
            ("if_date_fn", "=IF(DATE(2024,1,15), 1, 0)", 1.0, "DATE gives serial 45306; non-zero -> TRUE -> 1"),
            ("if_index_date", "=IF(INDEX(g.d, 2), 1, 0)", 1.0, "INDEX picks 2024-02-01 = 45323; non-zero -> TRUE -> 1"),
            ("if_index_date_first", "=IF(INDEX(g.d, 1), 1, 0)", 1.0, "INDEX picks 2024-01-15 = 45306; non-zero -> TRUE -> 1"),
            ("if_date_text_literal", "=IF(\"2024-01-15\", 1, 0)", 1.0, "UNSURE: real Excel gives #VALUE! because text that is not TRUE/FALSE is not a condition. Forge's item says a date written as text is a date, so 45306 -> TRUE -> 1. The Excel recalculation may disagree; the maintainer should decide."),
            ("if_date_minus_same_is_zero", "=IF(i.when - DATE(2024,1,15), 1, 0)", 0.0, "45306 - 45306 = 0 -> FALSE -> 0"),
            ("if_date_minus_other_nonzero", "=IF(i.when - DATE(2024,1,14), 1, 0)", 1.0, "45306 - 45305 = 1 -> TRUE -> 1"),
            ("if_date_minus_literal_serial", "=IF(i.when - 45306, 1, 0)", 0.0, "45306 - 45306 = 0 -> FALSE -> 0"),
            ("if_index_minus_same_is_zero", "=IF(INDEX(g.d, 3) - DATE(2023,12,31), 1, 0)", 0.0, "2023-12-31 = 45291; 45291 - 45291 = 0 -> FALSE -> 0"),
            ("if_date_returned_arith", "=IF(i.when, i.when - 45000, 0)", 306.0, "TRUE branch: 45306 - 45000 = 306"),
            ("if_max_date", "=IF(DATE(9999,12,31), 1, 0)", 1.0, "serial 2958465, non-zero -> TRUE -> 1"),
            ("if_date_1900_01_01", "=IF(DATE(1900,1,1), 1, 0)", 1.0, "DATE(1900,1,1) = 1 in Excel (brief: Forge also gives 1); non-zero -> 1"),
            ("if_date_1900_02_28", "=IF(DATE(1900,2,28), 1, 0)", 1.0, "serial 59; non-zero -> 1"),
            ("if_date_1900_03_01", "=IF(DATE(1900,3,1), 1, 0)", 1.0, "serial 61 (Excel counts a fictitious 1900-02-29 as 60); non-zero -> 1"),
            ("if_date_year_zero", "=IF(DATE(0,1,1), 1, 0)", 1.0, "DATE rule: years 0 to 1899 are added to 1900, so DATE(0,1,1) = DATE(1900,1,1) = 1; non-zero -> 1"),
            ("if_date_1900_day_zero", "=IF(DATE(1900,1,0), 1, 0)", 0.0, "UNSURE: Excel gives serial 0 (shown as 1/0/1900), so FALSE -> 0. I am not certain Forge or Gnumeric accept day 0 here."),
            ("not_scalar_date", "=IF(NOT(i.when), 1, 0)", 0.0, "NOT(45306) = NOT(TRUE) = FALSE -> 0"),
            ("not_zero", "=IF(NOT(i.zero), 1, 0)", 1.0, "NOT(0) = TRUE -> 1 (control case)"),
            ("not_not_date", "=IF(NOT(NOT(i.when)), 1, 0)", 1.0, "NOT(NOT(TRUE)) = TRUE -> 1"),
            ("not_date_fn", "=IF(NOT(DATE(2024,1,15)), 1, 0)", 0.0, "NOT(45306) = FALSE -> 0"),
            ("not_index_date", "=IF(NOT(INDEX(g.d, 2)), 1, 0)", 0.0, "NOT(45323) = FALSE -> 0"),
            ("not_date_1900_01_01", "=IF(NOT(DATE(1900,1,1)), 1, 0)", 0.0, "NOT(1) = FALSE -> 0"),
            ("not_date_difference", "=IF(NOT(i.when - DATE(2024,1,15)), 1, 0)", 1.0, "45306 - 45306 = 0; NOT(0) = TRUE -> 1"),
            ("and_date_alone", "=IF(AND(i.when), 1, 0)", 1.0, "AND of a non-zero number = TRUE -> 1"),
            ("and_date_and_zero", "=IF(AND(i.when, i.zero), 1, 0)", 0.0, "AND(TRUE, 0) = FALSE -> 0"),
            ("and_date_and_true", "=IF(AND(i.when, TRUE), 1, 0)", 1.0, "AND(45306, TRUE) = TRUE -> 1"),
            ("and_three_dates", "=IF(AND(i.when, INDEX(g.d, 3), DATE(1900,1,1)), 1, 0)", 1.0, "45306, 45291 and 1 are all non-zero -> TRUE -> 1"),
            ("and_date_column", "=IF(AND(g.d), 1, 0)", 1.0, "range of 45306, 45323, 45291: all non-zero numbers are TRUE -> 1"),
            ("and_date_column_false", "=IF(AND(g.d, FALSE), 1, 0)", 0.0, "AND(..., FALSE) = FALSE -> 0"),
            ("and_date_column_true", "=IF(AND(g.d, TRUE), 1, 0)", 1.0, "all TRUE -> 1"),
            ("and_date_column_and_numbers", "=IF(AND(g.d, g.n), 1, 0)", 0.0, "g.n holds 0, which is FALSE -> AND is FALSE -> 0"),
            ("and_numbers_only", "=IF(AND(g.n), 1, 0)", 0.0, "g.n = [0,1,2] holds a 0 -> FALSE -> 0 (control case)"),
            ("and_text_range_error", "=IF(ISERROR(AND(g.t)), 1, 0)", 1.0, "AND rule: text and empty cells in a range are ignored; a range with no logical values gives #VALUE! -> ISERROR is TRUE -> 1"),
            ("or_date_alone", "=IF(OR(i.when), 1, 0)", 1.0, "OR(TRUE) = TRUE -> 1"),
            ("or_zero_and_date", "=IF(OR(i.zero, i.when), 1, 0)", 1.0, "OR(0, 45306) = TRUE -> 1"),
            ("or_zero_alone", "=IF(OR(i.zero), 1, 0)", 0.0, "OR(0) = FALSE -> 0 (control case)"),
            ("or_date_column_with_false", "=IF(OR(g.d, FALSE), 1, 0)", 1.0, "range of TRUE values, OR with FALSE = TRUE -> 1"),
            ("or_date_column_with_zero", "=IF(OR(g.d, i.zero), 1, 0)", 1.0, "TRUE values in the range -> TRUE -> 1"),
            ("or_date_column_and_numbers", "=IF(OR(g.d, g.n), 1, 0)", 1.0, "dates are TRUE -> 1"),
            ("or_date_column_and_text", "=IF(OR(g.d, g.t), 1, 0)", 1.0, "OR rule: text in a range is ignored; the dates are TRUE -> 1"),
            ("or_date_1900_day_zero_and_zero", "=IF(OR(i.zero, DATE(1900,3,1)), 1, 0)", 1.0, "OR(0, 61) = TRUE -> 1"),
            ("or_zero_difference", "=IF(OR(i.when - DATE(2024,1,15), i.zero), 1, 0)", 0.0, "45306 - 45306 = 0 and 0 -> OR is FALSE -> 0"),
            ("xor_date_alone", "=IF(XOR(i.when), 1, 0)", 1.0, "one TRUE input (odd) -> TRUE -> 1"),
            ("xor_two_dates", "=IF(XOR(i.when, i.when), 1, 0)", 0.0, "two TRUE inputs (even) -> FALSE -> 0"),
            ("xor_three_dates", "=IF(XOR(i.when, i.when, i.when), 1, 0)", 1.0, "three TRUE inputs (odd) -> TRUE -> 1"),
            ("xor_index_dates_pair", "=IF(XOR(INDEX(g.d, 1), INDEX(g.d, 2)), 1, 0)", 0.0, "45306 and 45323 are both TRUE: 2 TRUEs (even) -> FALSE -> 0"),
            ("xor_date_column", "=IF(XOR(g.d), 1, 0)", 1.0, "3 TRUE cells (odd) -> TRUE -> 1"),
            ("xor_date_column_and_true", "=IF(XOR(g.d, TRUE), 1, 0)", 0.0, "3 + 1 = 4 TRUEs (even) -> FALSE -> 0"),
            ("xor_date_column_and_zero", "=IF(XOR(g.d, i.zero), 1, 0)", 1.0, "3 TRUEs plus a FALSE (0) = 3 (odd) -> TRUE -> 1"),
            ("xor_date_column_and_numbers", "=IF(XOR(g.d, g.n), 1, 0)", 1.0, "g.d gives 3 TRUEs; g.n = [0,1,2] gives 2 (the 1 and the 2); total 5 (odd) -> TRUE -> 1"),
            ("xor_numbers_only", "=IF(XOR(g.n), 1, 0)", 0.0, "g.n = [0,1,2] has 2 TRUEs (even) -> FALSE -> 0 (control case)"),
            ("xor_date_and_zero_date_difference", "=IF(XOR(i.when, i.when - DATE(2024,1,15)), 1, 0)", 1.0, "TRUE and 0 (FALSE): 1 TRUE (odd) -> TRUE -> 1"),
            ("ifs_date_first", "=IFS(i.when, 1, TRUE, 2)", 1.0, "the first test, 45306, is TRUE -> returns 1"),
            ("ifs_zero_then_date", "=IFS(i.zero, 1, i.when, 2)", 2.0, "first test 0 is FALSE; second test 45306 is TRUE -> 2"),
            ("ifs_all_false_fallthrough", "=IFS(i.zero, 1, i.zero, 2, TRUE, 3)", 3.0, "the first two tests are FALSE; TRUE -> 3"),
            ("ifs_no_true_is_na", "=IF(ISNA(IFS(i.zero, 1, i.when - DATE(2024,1,15), 2)), 1, 0)", 1.0, "IFS rule: no TRUE test gives #N/A; both tests are 0 -> ISNA is TRUE -> 1"),
            ("ifs_date_column_cell", "=IFS(INDEX(g.d, 3) - DATE(2023,12,31), 1, INDEX(g.d, 3), 2)", 2.0, "first test 45291 - 45291 = 0 is FALSE; second test 45291 is TRUE -> 2"),
            ("nested_if_and_not", "=IF(AND(i.when, NOT(i.zero)), 1, 0)", 1.0, "AND(TRUE, NOT(0) = TRUE) -> 1"),
            ("nested_if_or_not", "=IF(OR(NOT(i.when), i.zero), 1, 0)", 0.0, "OR(NOT(45306) = FALSE, 0) -> FALSE -> 0"),
            ("nested_if_if_date", "=IF(IF(i.when, i.zero, 1), 1, 2)", 2.0, "the inner IF(TRUE, 0, 1) = 0, so the outer condition is FALSE -> 2"),
            ("switch_date_vs_serial", "=SWITCH(i.when, 45306, 1, 0)", 1.0, "SWITCH compares as =; 2024-01-15 = 45306 -> matches -> 1"),
            ("switch_date_vs_date_fn", "=SWITCH(i.when, DATE(2024,1,15), 1, 0)", 1.0, "45306 = 45306 -> 1"),
            ("switch_date_vs_other_serial_default", "=SWITCH(i.when, 45323, 1, 0)", 0.0, "2024-02-01 is 45323, not 45306 -> no match -> default 0"),
            ("switch_date_second_case", "=SWITCH(i.when, 45323, 1, 45306, 2, 0)", 2.0, "the first case does not match; the second, 45306, does -> 2"),
            ("switch_date_no_default_is_na", "=IF(ISNA(SWITCH(i.when, 45323, 1)), 1, 0)", 1.0, "SWITCH rule: no match and no default gives #N/A -> ISNA is TRUE -> 1"),
            ("switch_date_vs_text", "=SWITCH(i.when, \"x\", 1, 0)", 0.0, "SWITCH rule: a number never equals text -> default 0"),
            ("switch_date_vs_date_text_literal", "=SWITCH(i.when, \"2024-01-15\", 1, 0)", 1.0, "UNSURE: real Excel gives 0, since the text \"2024-01-15\" is not equal to the number 45306. Forge treats the formula text as a date, so 45306 = 45306 -> 1. The Excel recalculation may disagree; the maintainer should decide."),
            ("switch_date_plus_one", "=SWITCH(i.when + 1, 45307, 1, 0)", 1.0, "45306 + 1 = 45307 -> 1"),
            ("switch_index_date", "=SWITCH(INDEX(g.d, 2), 45323, 1, 0)", 1.0, "INDEX gives 2024-02-01 = 45323 -> 1"),
            ("switch_date_fn_vs_other_date_serial", "=SWITCH(DATE(2023,12,31), 45291, 1, 0)", 1.0, "2023-12-31 = 45291 -> 1"),
            ("switch_date_column_cell_vs_scalar", "=SWITCH(INDEX(g.d, 1), 45306, 1, 0)", 1.0, "g.d[1] = 2024-01-15 = 45306 -> 1"),
            ("switch_date_1900_01_01", "=SWITCH(DATE(1900,1,1), 1, 10, 20)", 10.0, "DATE(1900,1,1) = 1 -> matches case 1 -> 10"),
            ("switch_date_1900_02_28", "=SWITCH(DATE(1900,2,28), 59, 1, 0)", 1.0, "DATE(1900,2,28) = 59 -> 1"),
            ("switch_date_1900_03_01", "=SWITCH(DATE(1900,3,1), 61, 1, 0)", 1.0, "DATE(1900,3,1) = 61 -> 1"),
            ("switch_date_year_zero", "=SWITCH(DATE(0,1,1), 1, 1, 0)", 1.0, "DATE(0,1,1) = DATE(1900,1,1) = 1 -> 1"),
            ("switch_zero_vs_date_difference", "=SWITCH(i.when - DATE(2024,1,15), 0, 1, 2)", 1.0, "45306 - 45306 = 0 matches case 0 -> 1"),
            ("switch_max_date", "=SWITCH(DATE(9999,12,31), 2958465, 1, 0)", 1.0, "(9999-12-31 minus 1899-12-30) = 2958465 days -> 1"),
        ];
        // Each case's name and figure, as Forge gives it and as written
        let got: Vec<(&str, Option<f64>)> = cases
            .iter()
            .map(|(name, formula, _, _source)| (*name, scalar_of(MODEL, formula)))
            .collect();
        let expected: Vec<(&str, Option<f64>)> = cases
            .iter()
            .map(|(name, _, expected, _)| (*name, Some(*expected)))
            .collect();
        assert_eq!(got, expected);
    }
}
