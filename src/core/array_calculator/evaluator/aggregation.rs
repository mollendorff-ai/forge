//! Aggregation functions: SUM, AVERAGE, COUNT, MIN, MAX, PRODUCT, MEDIAN
//!
//! Functions: SUM, AVERAGE, MIN, MAX, COUNT, PRODUCT, COUNTA, MEDIAN

use super::{
    collect_value_list, evaluate, number_or_date, EvalContext, EvalError, Expr, Grid, Value,
};
use crate::core::precision;

/// `SUM`: left to right, as Excel adds. Its last addition is 0 when it
/// nearly cancels, as the last `+` of a formula is (ADR-066).
fn sum(values: &[f64]) -> f64 {
    let total = match values.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            let before = rest.iter().sum::<f64>();
            precision::final_sum(before, *last, before + last)
        },
        _ => values.iter().sum::<f64>(),
    };
    // + 0.0: the sum of nothing is 0, not -0
    total + 0.0
}

/// Try to evaluate an aggregation function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    // ═══════════════════════════════════════════════════════════════════════════
    // ═══════════════════════════════════════════════════════════════════════════
    let result = match name {
        "SUM" => Value::Number(sum(&collect_value_list(args, ctx)?.0)),

        "AVERAGE" => {
            let values = collect_value_list(args, ctx)?.0;
            if values.is_empty() {
                return Err(EvalError::new("AVERAGE of empty set"));
            }
            Value::Number(values.iter().sum::<f64>() / precision::count(values.len()))
        },

        "MIN" => {
            let (values, dates) = collect_value_list(args, ctx)?;
            values
                .into_iter()
                .min_by(f64::total_cmp)
                // No numbers (only empty cells or text): 0, as in Excel
                .map_or(Value::Number(0.0), |n| number_or_date(n, dates))
        },

        "MAX" => {
            let (values, dates) = collect_value_list(args, ctx)?;
            values
                .into_iter()
                .max_by(f64::total_cmp)
                // No numbers (only empty cells or text): 0, as in Excel
                .map_or(Value::Number(0.0), |n| number_or_date(n, dates))
        },

        "COUNT" => count_numbers(args, ctx)?,

        // ═══════════════════════════════════════════════════════════════════════════
        // ═══════════════════════════════════════════════════════════════════════════
        "AVG" => {
            // Alias for AVERAGE
            let values = collect_value_list(args, ctx)?.0;
            if values.is_empty() {
                return Err(EvalError::new("AVG of empty set"));
            }
            Value::Number(values.iter().sum::<f64>() / precision::count(values.len()))
        },

        "PRODUCT" => {
            let values = collect_value_list(args, ctx)?.0;
            if values.is_empty() {
                Value::Number(0.0)
            } else {
                Value::Number(values.iter().product())
            }
        },

        // Empty cells and empty text, as in Excel (ADR-059)
        "COUNTBLANK" => {
            super::require_args(name, args, 1)?;
            let blank = |v: &Value| match v {
                Value::Null => true,
                Value::Text(t) => t.is_empty(),
                _ => false,
            };
            let count = match evaluate(&args[0], ctx)? {
                Value::Array(arr) => arr.iter().filter(|v| blank(v)).count(),
                single => usize::from(blank(&single)),
            };
            Value::Number(precision::count(count))
        },

        "COUNTA" => {
            let mut count = 0;
            for arg in args {
                // An item or an argument in error is a value (ADR-093)
                let val = super::error_item::counted(arg, ctx)?;
                match val {
                    Value::Array(arr) => {
                        count += arr.iter().filter(|v| !matches!(v, Value::Null)).count();
                    },
                    Value::Null => {},
                    _ => count += 1,
                }
            }
            Value::Number(precision::count(count))
        },

        "MEDIAN" => {
            let mut values = collect_value_list(args, ctx)?.0;
            if values.is_empty() {
                return Err(EvalError::new("MEDIAN of empty set"));
            }
            values.sort_by(f64::total_cmp);
            let mid = values.len() / 2;
            if values.len() % 2 == 0 {
                Value::Number(f64::midpoint(values[mid - 1], values[mid]))
            } else {
                Value::Number(values[mid])
            }
        },

        "SUMPRODUCT" => sumproduct(args, ctx)?,

        _ => return Ok(None),
    };

    Ok(Some(result))
}

/// `COUNT(a, b, ...)`: how many numbers there are, as Excel counts them
fn count_numbers(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let mut count = 0;
    for arg in args {
        // An item or an argument in error is no number (ADR-093)
        let val = super::error_item::counted(arg, ctx)?;
        match val {
            Value::Array(arr) => {
                count += arr.iter().filter_map(super::range::range_number).count();
            },
            Value::Number(_) => count += 1,
            // A date counts as the number it is (ADR-054)
            Value::Text(text) if super::date_serial(&text).is_some() => count += 1,
            // TRUE and "5" typed into the list count (E-TYPED-LOGICAL-AND-TEXT-ARGS)
            other if super::typed::is_typed(arg, ctx) => {
                let read = super::typed::listed_number_if_any(&other)?;
                count += usize::from(read.is_some());
            },
            _ => {},
        }
    }
    Ok(Value::Number(precision::count(count)))
}

/// `SUMPRODUCT(a, b, ...)`: multiply the arrays element by element and add up.
///
/// As in Excel: 1 to 255 arguments, text and booleans inside an array count
/// as 0, and arrays of different lengths are an error (`#VALUE!`). A single
/// number is an array of one.
fn sumproduct(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    if args.is_empty() || args.len() > 255 {
        return Err(EvalError::refusal(
            "SUMPRODUCT takes 1 to 255 arrays (#VALUE!)",
        ));
    }
    let mut arrays: Vec<Grid> = Vec::with_capacity(args.len());
    for arg in args {
        arrays.push(evaluate(arg, ctx)?.into_grid());
    }
    // The arrays have the same rows and columns, as Excel's SUMPRODUCT page
    // says: a row and a column of the same length do not (E-ROW-AND-COLUMN-SHAPE)
    let shape = |grid: &Grid| (grid.rows(), grid.columns());
    if let Some(other) = arrays.iter().find(|a| shape(a) != shape(&arrays[0])) {
        return Err(EvalError::new(format!(
            "SUMPRODUCT arrays have different rows and columns ({} by {} and {} by {}) (#VALUE!)",
            arrays[0].rows(),
            arrays[0].columns(),
            other.rows(),
            other.columns()
        )));
    }
    // What is not a number counts as 0, as in Excel
    let number = |v: &Value| if let Value::Number(n) = v { *n } else { 0.0 };
    Ok(Value::Number(
        (0..arrays[0].len())
            .map(|i| arrays.iter().map(|a| number(&a[i])).product::<f64>())
            .sum(),
    ))
}

#[cfg(test)]
mod sumproduct_tests {
    use super::super::tests::eval;
    use super::*;
    use std::collections::HashMap;

    fn ctx() -> EvalContext {
        let mut c = EvalContext::new();
        let mut t = HashMap::new();
        let nums = |v: &[f64]| v.iter().map(|n| Value::Number(*n)).collect::<Vec<_>>();
        t.insert("a".into(), nums(&[1.0, 2.0, 3.0]));
        t.insert("b".into(), nums(&[4.0, 5.0, 6.0]));
        t.insert("c".into(), nums(&[1.0, 2.0]));
        t.insert(
            "m".into(),
            vec![
                Value::Number(1.0),
                Value::Text("x".into()),
                Value::Number(3.0),
            ],
        );
        c.tables.insert(
            "t".to_string(),
            t.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        c
    }

    // E-ROW-AND-COLUMN-SHAPE: SUMPRODUCT's arrays must have the same rows
    // and columns (Excel's SUMPRODUCT page: otherwise #VALUE!); a row of
    // three and a column of three do not (Excel, LibreOffice and Gnumeric
    // #VALUE!, as the item reports; Forge gave 14).
    #[test]
    fn sumproduct_refuses_a_row_by_a_column() {
        use super::super::tests::{fails_with, is_exactly};
        fails_with("SUMPRODUCT({1,2,3}, {1;2;3})", "#VALUE!");
        is_exactly("SUMPRODUCT({1,2,3}, {1,2,3})", 14.0);
        is_exactly("SUMPRODUCT({1;2;3}, {1;2;3})", 14.0);
    }

    #[test]
    fn multiplies_and_adds() {
        let c = ctx();
        assert_eq!(
            eval("SUMPRODUCT(t.a, t.b)", &c).unwrap(),
            Value::Number(32.0)
        );
        assert_eq!(eval("SUMPRODUCT(t.a)", &c).unwrap(), Value::Number(6.0));
        assert_eq!(
            eval("SUMPRODUCT(t.a, t.b, t.a)", &c).unwrap(),
            Value::Number(78.0)
        );
    }

    #[test]
    fn text_counts_as_zero() {
        // 1*4 + 0*5 + 3*6
        assert_eq!(
            eval("SUMPRODUCT(t.m, t.b)", &ctx()).unwrap(),
            Value::Number(22.0)
        );
    }

    #[test]
    fn different_lengths_are_value_errors() {
        let err = eval("SUMPRODUCT(t.a, t.c)", &ctx()).unwrap_err();
        assert!(err.to_string().contains("#VALUE!"), "{err}");
    }

    #[test]
    fn works_on_arithmetic_arrays() {
        assert_eq!(
            eval("SUMPRODUCT((t.a > 1) * t.b)", &ctx()).unwrap(),
            Value::Number(11.0)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::eval;
    use super::*;
    use std::collections::HashMap;

    // ADR-060 addendum: the largest or smallest of dates is a date, so a date
    // format on it is read as one (roadmap T1-DATE-OF-MAX)
    #[test]
    fn max_and_min_of_dates_are_dates() {
        let ctx = EvalContext::new();
        let date = |text: &str| Value::Text(text.to_string());
        assert_eq!(
            eval(
                "MAX(DATE(2026,1,5), DATE(2026,3,1), DATE(2025,12,31))",
                &ctx
            )
            .unwrap(),
            date("2026-03-01")
        );
        assert_eq!(
            eval(
                "MIN(DATE(2026,1,5), DATE(2026,3,1), DATE(2025,12,31))",
                &ctx
            )
            .unwrap(),
            date("2025-12-31")
        );
        assert_eq!(
            eval("MAX({\"2026-01-05\", \"2029-09-08\"})", &ctx).unwrap(),
            date("2029-09-08")
        );
    }

    #[test]
    fn max_and_min_with_a_number_among_the_dates_stay_numbers() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("MAX(DATE(2026,1,5), 5)", &ctx).unwrap(),
            Value::Number(46027.0)
        );
        assert_eq!(
            eval("MIN(DATE(2026,1,5), 5)", &ctx).unwrap(),
            Value::Number(5.0)
        );
        assert_eq!(eval("MAX(1, 2)", &ctx).unwrap(), Value::Number(2.0));
    }

    #[test]
    fn test_aggregation_with_scalars() {
        let ctx = EvalContext::new();
        assert_eq!(eval("SUM(1, 2, 3)", &ctx).unwrap(), Value::Number(6.0));
        assert_eq!(eval("AVERAGE(2, 4, 6)", &ctx).unwrap(), Value::Number(4.0));
        assert_eq!(eval("MIN(5, 2, 8)", &ctx).unwrap(), Value::Number(2.0));
        assert_eq!(eval("MAX(5, 2, 8)", &ctx).unwrap(), Value::Number(8.0));
    }

    #[test]
    fn test_aggregation_with_array() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "values".to_string(),
            vec![
                Value::Number(10.0),
                Value::Number(20.0),
                Value::Number(30.0),
            ],
        );
        ctx.tables.insert(
            "data".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(eval("SUM(data.values)", &ctx).unwrap(), Value::Number(60.0));
        assert_eq!(
            eval("AVERAGE(data.values)", &ctx).unwrap(),
            Value::Number(20.0)
        );
    }

    #[test]
    fn test_count() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "values".to_string(),
            vec![
                Value::Number(1.0),
                Value::Text("text".to_string()),
                Value::Number(3.0),
                Value::Null,
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(eval("COUNT(t.values)", &ctx).unwrap(), Value::Number(2.0));
    }

    #[test]
    fn test_aggregation_edge_cases() {
        let ctx = EvalContext::new();
        // SUM(1, 2, 3) = 6
        assert_eq!(eval("SUM(1, 2, 3)", &ctx).unwrap(), Value::Number(6.0));
        // AVERAGE(2, 4, 6) = 4
        assert_eq!(eval("AVERAGE(2, 4, 6)", &ctx).unwrap(), Value::Number(4.0));
        // MIN(5, 3, 8, 1) = 1
        assert_eq!(eval("MIN(5, 3, 8, 1)", &ctx).unwrap(), Value::Number(1.0));
        // MAX(5, 3, 8, 1) = 8
        assert_eq!(eval("MAX(5, 3, 8, 1)", &ctx).unwrap(), Value::Number(8.0));
    }

    #[test]
    fn test_count_edge_cases() {
        let ctx = EvalContext::new();
        // COUNT(1, 2, 3, 4, 5) = 5
        assert_eq!(
            eval("COUNT(1, 2, 3, 4, 5)", &ctx).unwrap(),
            Value::Number(5.0)
        );
    }

    #[test]
    fn test_sum_empty() {
        let ctx = EvalContext::new();
        // SUM() = 0 (empty)
        assert_eq!(eval("SUM()", &ctx).unwrap(), Value::Number(0.0));
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // EXTENDED AGGREGATION FUNCTIONS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_median() {
        let ctx = EvalContext::new();
        assert_eq!(eval("MEDIAN(1, 3, 5)", &ctx).unwrap(), Value::Number(3.0));
        assert_eq!(
            eval("MEDIAN(1, 2, 3, 4)", &ctx).unwrap(),
            Value::Number(2.5)
        );
    }

    #[test]
    fn test_counta() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "values".to_string(),
            vec![
                Value::Number(1.0),
                Value::Text("text".to_string()),
                Value::Number(3.0),
                Value::Null,
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(eval("COUNTA(t.values)", &ctx).unwrap(), Value::Number(3.0));
    }

    #[test]
    fn test_product() {
        let ctx = EvalContext::new();
        assert_eq!(eval("PRODUCT(2, 3, 4)", &ctx).unwrap(), Value::Number(24.0));
    }
}

// ══════════════════════════════════════════════════════════════════════════════
// Integration tests (moved from tests/aggregation.rs)
// ══════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod integration_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_aggregation_sum() {
        let mut model = ParsedModel::new();

        let mut table = Table::new("sales".to_string());
        table.add_column(Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0, 400.0]),
        ));
        model.add_table(table);

        let total_revenue = Variable::new(
            "total_revenue".to_string(),
            None,
            Some("=SUM(sales.revenue)".to_string()),
        );
        model.add_scalar("total_revenue".to_string(), total_revenue);

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let total = result.scalars.get("total_revenue").unwrap();
        assert_eq!(total.value, Some(1000.0));
    }

    #[test]
    fn test_aggregation_average() {
        let mut model = ParsedModel::new();

        let mut table = Table::new("metrics".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0]),
        ));
        model.add_table(table);

        let avg_value = Variable::new(
            "avg_value".to_string(),
            None,
            Some("=AVERAGE(metrics.values)".to_string()),
        );
        model.add_scalar("avg_value".to_string(), avg_value);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().unwrap();

        let avg = result.scalars.get("avg_value").unwrap();
        assert_eq!(avg.value, Some(25.0));
    }

    #[test]
    fn test_aggregation_max_min() {
        let mut model = ParsedModel::new();

        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![15.0, 42.0, 8.0, 23.0]),
        ));
        model.add_table(table);

        let max_value = Variable::new(
            "max_value".to_string(),
            None,
            Some("=MAX(data.values)".to_string()),
        );
        model.add_scalar("max_value".to_string(), max_value);

        let min_value = Variable::new(
            "min_value".to_string(),
            None,
            Some("=MIN(data.values)".to_string()),
        );
        model.add_scalar("min_value".to_string(), min_value);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().unwrap();

        assert_eq!(result.scalars.get("max_value").unwrap().value, Some(42.0));
        assert_eq!(result.scalars.get("min_value").unwrap().value, Some(8.0));
    }

    #[test]
    fn test_median_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 30.0, 20.0, 40.0, 50.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "median_val".to_string(),
            Variable::new(
                "median_val".to_string(),
                None,
                Some("=MEDIAN(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let median = result.scalars.get("median_val").unwrap().value.unwrap();
        assert_exact!(median, 30.0);
    }

    #[test]
    fn test_median_even_count() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "median_val".to_string(),
            Variable::new(
                "median_val".to_string(),
                None,
                Some("=MEDIAN(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let median = result.scalars.get("median_val").unwrap().value.unwrap();
        assert_exact!(median, 25.0);
    }

    #[test]
    fn test_count_function() {
        let mut model = ParsedModel::new();

        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        model.add_table(table);

        model.add_scalar(
            "cnt".to_string(),
            Variable::new(
                "cnt".to_string(),
                None,
                Some("=COUNT(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let cnt = result.scalars.get("cnt").unwrap().value.unwrap();
        assert!((cnt - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_counta_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "items".to_string(),
            ColumnValue::Text(vec!["A".to_string(), "B".to_string(), "C".to_string()]),
        ));
        model.add_table(data);

        model.add_scalar(
            "cnt".to_string(),
            Variable::new(
                "cnt".to_string(),
                None,
                Some("=COUNTA(data.items)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let count = result.scalars.get("cnt").unwrap().value.unwrap();
        assert_exact!(count, 3.0);
    }

    #[test]
    fn test_product_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![2.0, 3.0, 4.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "prod".to_string(),
            Variable::new(
                "prod".to_string(),
                None,
                Some("=PRODUCT(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let product = result.scalars.get("prod").unwrap().value.unwrap();
        assert_exact!(product, 24.0);
    }

    #[test]
    fn test_large_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 50.0, 30.0, 70.0, 20.0, 90.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "largest".to_string(),
            Variable::new(
                "largest".to_string(),
                None,
                Some("=LARGE(data.values, 1)".to_string()),
            ),
        );
        model.add_scalar(
            "second_largest".to_string(),
            Variable::new(
                "second_largest".to_string(),
                None,
                Some("=LARGE(data.values, 2)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        assert_exact!(result.scalars.get("largest").unwrap().value.unwrap(), 90.0);
        assert_exact!(
            result.scalars.get("second_largest").unwrap().value.unwrap(),
            70.0
        );
    }

    #[test]
    fn test_small_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 50.0, 30.0, 70.0, 20.0, 90.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "smallest".to_string(),
            Variable::new(
                "smallest".to_string(),
                None,
                Some("=SMALL(data.values, 1)".to_string()),
            ),
        );
        model.add_scalar(
            "second_smallest".to_string(),
            Variable::new(
                "second_smallest".to_string(),
                None,
                Some("=SMALL(data.values, 2)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        assert_exact!(result.scalars.get("smallest").unwrap().value.unwrap(), 10.0);
        assert_exact!(
            result
                .scalars
                .get("second_smallest")
                .unwrap()
                .value
                .unwrap(),
            20.0
        );
    }

    #[test]
    fn test_sum_aggregation_simple() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "total".to_string(),
            Variable::new(
                "total".to_string(),
                None,
                Some("=SUM(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let total = result.scalars.get("total").unwrap().value.unwrap();
        assert_exact!(total, 60.0);
    }

    #[test]
    fn test_sum_empty_table() {
        let mut model = ParsedModel::new();
        let table = Table::new("empty".to_string());
        model.add_table(table);

        model.add_scalar(
            "total".to_string(),
            Variable::new(
                "total".to_string(),
                None,
                Some("=SUM(empty.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        // Should handle missing column gracefully
        assert!(result.is_err());
    }

    #[test]
    fn test_median_odd_count() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![5.0, 1.0, 9.0, 3.0, 7.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "med".to_string(),
            Variable::new(
                "med".to_string(),
                None,
                Some("=MEDIAN(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let scalar = model.scalars.get("med").unwrap();
        assert_exact!(scalar.value.unwrap(), 5.0);
    }

    #[test]
    fn test_median_even_array_count() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "med".to_string(),
            Variable::new(
                "med".to_string(),
                None,
                Some("=MEDIAN(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let scalar = model.scalars.get("med").unwrap();
        assert_exact!(scalar.value.unwrap(), 2.5); // (2+3)/2
    }

    #[test]
    fn test_avg_aggregation_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "avg_val".to_string(),
            Variable::new(
                "avg_val".to_string(),
                None,
                Some("=AVG(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        // Values: [10, 20, 30, 40] - average = 25.0
        let avg = result.scalars.get("avg_val").unwrap().value.unwrap();
        assert_exact!(avg, 25.0);
    }

    #[test]
    fn test_max_aggregation_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 50.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "max_val".to_string(),
            Variable::new(
                "max_val".to_string(),
                None,
                Some("=MAX(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
    }

    #[test]
    fn test_min_aggregation_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 50.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "min_val".to_string(),
            Variable::new(
                "min_val".to_string(),
                None,
                Some("=MIN(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
    }

    #[test]
    fn test_median_aggregation_scalar() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 3.0, 5.0, 7.0, 9.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "med_val".to_string(),
            Variable::new(
                "med_val".to_string(),
                None,
                Some("=MEDIAN(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
    }

    #[test]
    fn test_empty_array_median() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.columns.insert(
            "values".to_string(),
            Column::new("values".to_string(), ColumnValue::Number(vec![])),
        );
        model.add_table(data);

        model.add_scalar(
            "med".to_string(),
            Variable::new(
                "med".to_string(),
                None,
                Some("=MEDIAN(data.values)".to_string()),
            ),
        );

        // The median of nothing is an error, as Excel's #NUM!
        let error = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(error.contains("MEDIAN of empty set"), "{error}");
    }

    #[test]
    fn test_sumproduct_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "qty".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        data.add_column(Column::new(
            "price".to_string(),
            ColumnValue::Number(vec![5.0, 10.0, 15.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "total".to_string(),
            Variable::new(
                "total".to_string(),
                None,
                Some("=SUMPRODUCT(data.qty, data.price)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);

        // 10*5 + 20*10 + 30*15
        let result = calculator.calculate_all().unwrap();
        assert_eq!(result.scalars["total"].value, Some(700.0));
    }

    #[test]
    fn test_count_function_v2() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "cnt".to_string(),
            Variable::new(
                "cnt".to_string(),
                None,
                Some("=COUNT(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
    }

    #[test]
    fn test_counta_with_empty_strings() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Text(vec!["a".to_string(), String::new(), "b".to_string()]),
        ));
        model.add_table(data);

        model.add_scalar(
            "count".to_string(),
            Variable::new(
                "count".to_string(),
                None,
                Some("=COUNTA(data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        // COUNTA: ["a", "", "b"] - counts all values (including empty strings)
        // Standard Excel behavior: COUNTA counts all non-blank cells, treating "" as having data
        let count = result.scalars.get("count").unwrap().value.unwrap();
        assert_exact!(count, 3.0);
    }

    #[test]
    fn test_countblank_function() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Text(vec![
                "a".to_string(),
                String::new(),
                "b".to_string(),
                String::new(),
            ]),
        ));
        model.add_table(data);

        model.add_scalar(
            "count".to_string(),
            Variable::new(
                "count".to_string(),
                None,
                Some("=COUNTBLANK(data.values)".to_string()),
            ),
        );
        // Empty text counts as empty, as in Excel (ADR-059)
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(result.scalars["count"].value, Some(2.0));
    }

    #[test]
    fn test_countunique_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 10.0, 30.0, 20.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "unique_count".to_string(),
            Variable::new(
                "unique_count".to_string(),
                None,
                Some("=COUNTUNIQUE(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        // Values: [10, 20, 10, 30, 20, 40] - unique count = 4 (10, 20, 30, 40)
        let count = result.scalars.get("unique_count").unwrap().value.unwrap();
        assert_exact!(count, 4.0);
    }

    #[test]
    fn test_rank_eq_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "scores".to_string(),
            ColumnValue::Number(vec![85.0, 90.0, 78.0, 92.0, 88.0]),
        ));
        model.add_table(data);

        // Test RANK.EQ with descending order (default)
        model.add_scalar(
            "rank_92_desc".to_string(),
            Variable::new(
                "rank_92_desc".to_string(),
                None,
                Some("=RANK.EQ(92, data.scores)".to_string()),
            ),
        );
        model.add_scalar(
            "rank_90_desc".to_string(),
            Variable::new(
                "rank_90_desc".to_string(),
                None,
                Some("=RANK.EQ(90, data.scores, 0)".to_string()),
            ),
        );

        // Test RANK with ascending order
        model.add_scalar(
            "rank_78_asc".to_string(),
            Variable::new(
                "rank_78_asc".to_string(),
                None,
                Some("=RANK(78, data.scores, 1)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        // Descending: [92, 90, 88, 85, 78] - ranks: 1, 2, 3, 4, 5
        assert_exact!(
            result.scalars.get("rank_92_desc").unwrap().value.unwrap(),
            1.0
        );
        assert_exact!(
            result.scalars.get("rank_90_desc").unwrap().value.unwrap(),
            2.0
        );

        // Ascending: [78, 85, 88, 90, 92] - 78 is rank 1
        assert_exact!(
            result.scalars.get("rank_78_asc").unwrap().value.unwrap(),
            1.0
        );
    }

    #[test]
    fn test_maxifs_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("sales".to_string());
        data.add_column(Column::new(
            "amount".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 150.0, 300.0, 250.0]),
        ));
        data.add_column(Column::new(
            "region".to_string(),
            ColumnValue::Text(vec![
                "East".to_string(),
                "West".to_string(),
                "East".to_string(),
                "West".to_string(),
                "East".to_string(),
            ]),
        ));
        data.add_column(Column::new(
            "quarter".to_string(),
            ColumnValue::Number(vec![1.0, 1.0, 2.0, 2.0, 2.0]),
        ));
        model.add_table(data);

        // Max amount where region=East
        model.add_scalar(
            "max_east".to_string(),
            Variable::new(
                "max_east".to_string(),
                None,
                Some("=MAXIFS(sales.amount, sales.region, \"East\")".to_string()),
            ),
        );

        // Max amount where region=East AND quarter=2
        model.add_scalar(
            "max_east_q2".to_string(),
            Variable::new(
                "max_east_q2".to_string(),
                None,
                Some("=MAXIFS(sales.amount, sales.region, \"East\", sales.quarter, 2)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        // East amounts: [100, 150, 250] - max = 250
        assert_exact!(
            result.scalars.get("max_east").unwrap().value.unwrap(),
            250.0
        );

        // East + Q2 amounts: [150, 250] - max = 250
        assert_exact!(
            result.scalars.get("max_east_q2").unwrap().value.unwrap(),
            250.0
        );
    }

    #[test]
    fn test_minifs_function() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("sales".to_string());
        data.add_column(Column::new(
            "amount".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 150.0, 300.0, 250.0]),
        ));
        data.add_column(Column::new(
            "region".to_string(),
            ColumnValue::Text(vec![
                "East".to_string(),
                "West".to_string(),
                "East".to_string(),
                "West".to_string(),
                "East".to_string(),
            ]),
        ));
        data.add_column(Column::new(
            "quarter".to_string(),
            ColumnValue::Number(vec![1.0, 1.0, 2.0, 2.0, 2.0]),
        ));
        model.add_table(data);

        // Min amount where region=West
        model.add_scalar(
            "min_west".to_string(),
            Variable::new(
                "min_west".to_string(),
                None,
                Some("=MINIFS(sales.amount, sales.region, \"West\")".to_string()),
            ),
        );

        // Min amount where region=East AND quarter=2
        model.add_scalar(
            "min_east_q2".to_string(),
            Variable::new(
                "min_east_q2".to_string(),
                None,
                Some("=MINIFS(sales.amount, sales.region, \"East\", sales.quarter, 2)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        // West amounts: [200, 300] - min = 200
        assert_exact!(
            result.scalars.get("min_west").unwrap().value.unwrap(),
            200.0
        );

        // East + Q2 amounts: [150, 250] - min = 150
        assert_exact!(
            result.scalars.get("min_east_q2").unwrap().value.unwrap(),
            150.0
        );
    }

    /// An error in an argument is passed on
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::each_argument;
        for name in [
            "SUM",
            "AVERAGE",
            "MIN",
            "MAX",
            "COUNT",
            "AVG",
            "PRODUCT",
            "COUNTA",
            "MEDIAN",
            "SUMPRODUCT",
            "COUNTBLANK",
        ] {
            each_argument(name, &[("{1, 2, 3}", None)]);
        }
    }

    /// An argument in error is no number to COUNT and a value to COUNTA, as
    /// an item of an array is (E-ERROR-IN-AN-ARGUMENT): Excel's COUNT page,
    /// "Arguments that are error values or text that cannot be translated into
    /// numbers are not counted", and its COUNTA page, which counts "error
    /// values"; `LibreOffice` and Gnumeric give the same figures. The error was
    /// the answer. A name that names nothing is still refused, which Excel
    /// counts as #NAME?: a misspelt column would be 0 in silence
    #[test]
    fn an_argument_in_error_is_counted_as_an_item_is() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, expected) in [
            ("COUNT(NA(), 1)", 1.0),
            ("COUNT(1/0, 1)", 1.0),
            ("COUNT(1/0)", 0.0),
            ("COUNT(1, SQRT(-1), {1,2}/{0,1}, \"5\")", 3.0),
            ("COUNTA(NA(), 1)", 2.0),
            ("COUNTA(1/0)", 1.0),
            ("COUNTA(1/0, {1,2}/{0,1}, \"a\")", 4.0),
        ] {
            h::is_exactly(formula, expected);
        }
        for formula in ["COUNT(nope, 1)", "COUNTA(nope, 1)"] {
            h::fails_with(formula, "Unknown variable: nope");
        }
        h::fails_with("COUNTA(NOPE(1), 1)", "Unknown function: NOPE");
        // Excel's TRANSPOSE hands the error on in its item, and COUNT gives 1
        h::fails_with("COUNT(SORT({1,2}/{0,1}))", "not read as an answer");
    }

    /// One value given on its own: a blank is counted by COUNTBLANK and not
    /// by COUNTA, any other value the other way round, and SUMPRODUCT takes a
    /// number as an array of one and anything else as 0
    #[test]
    fn single_values() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("COUNTBLANK(\"\")", 1.0);
        h::is_exactly("COUNTBLANK(5)", 0.0);
        h::is_exactly("COUNTA(5, \"a\")", 2.0);
        h::is_exactly_in("COUNTA(blank)", &h::empty_cells(), 0.0);
        h::is_exactly("SUMPRODUCT(5, 2)", 10.0);
        h::is_exactly("SUMPRODUCT(\"a\")", 0.0);
    }
}
