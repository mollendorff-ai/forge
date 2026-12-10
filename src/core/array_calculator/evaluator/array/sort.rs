//! SORT array function

use crate::core::array_calculator::evaluator::number_or;
use crate::core::array_calculator::evaluator::{
    collect_numeric_values, require_args_range, EvalContext, EvalError, Expr, Value,
};

/// Evaluate SORT function - sorts numeric values in ascending order
pub fn eval_sort(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("SORT", args, 1, 2)?;
    // The values are the first argument's only: the order is no value to sort
    let mut values = collect_numeric_values(&args[..1], ctx)?;
    // sort_index is from 1 to the array's columns; Forge's arrays are one column
    if args.len() > 1 {
        let index = number_or(&args[1], ctx, 1.0)?;
        if index < 1.0 {
            return Err(EvalError::new(format!(
                "#VALUE!: SORT: sort_index {index} must be from 1 to the array's columns"
            )));
        }
    }
    values.sort_by(f64::total_cmp);
    Ok(Value::Array(
        values
            .into_iter()
            .map(Value::Number)
            .collect::<Vec<_>>()
            .into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use crate::core::array_calculator::evaluator::{EvalContext, Value};
    use std::collections::HashMap;

    // SORT's sort_index is from 1 to the array's columns: 0 or below is
    // #VALUE! (E-FILTER-SORT-BAD-ARGUMENTS; Excel and LibreOffice 26, arrayf.py
    // cases s_index_zero and s_index_negative)
    #[test]
    fn sort_refuses_an_index_below_one() {
        use super::super::super::tests::fails_with;
        fails_with("SUM(SORT({3;1;2}, 0))", "#VALUE!");
        fails_with("SUM(SORT({3;1;2}, -1))", "#VALUE!");
    }

    // Blind cases of a fresh agent (ADR-090), figures from Excel's rules or by
    // hand as it wrote them: sort_index 1 of one column sorts ascending.
    #[test]
    fn sort_blind_cases() {
        use super::super::super::tests::is_exactly;
        is_exactly("INDEX(SORT({3;1;2}, 1), 1)", 1.0);
        is_exactly("SUM(SORT({-3;1;0}, 1))", -2.0);
        is_exactly("SUM(SORT({5}, 1))", 5.0);
    }

    #[test]
    fn test_sort() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(3.0),
                Value::Number(1.0),
                Value::Number(4.0),
                Value::Number(1.0),
                Value::Number(5.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        let numbers = |values: &[f64]| {
            Value::Array(
                values
                    .iter()
                    .copied()
                    .map(Value::Number)
                    .collect::<Vec<_>>()
                    .into(),
            )
        };
        let result = eval("SORT(t.data)", &ctx).unwrap();
        assert_eq!(result, numbers(&[1.0, 1.0, 3.0, 4.0, 5.0]));
        // The second argument is Excel's sort_index, no value of its own
        let result = eval("SORT(t.data, 1)", &ctx).unwrap();
        assert_eq!(result, numbers(&[1.0, 1.0, 3.0, 4.0, 5.0]));
    }

    #[test]
    fn an_error_in_any_argument_is_the_sorts_error() {
        super::super::super::tests::each_argument("SORT", &[("1", None), ("1", None)]);
    }
}

#[cfg(test)]
mod integration_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_sort_function_coverage() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![30.0, 10.0, 20.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "min_value".to_string(),
            Variable::new(
                "min_value".to_string(),
                None,
                Some("=MIN(SORT(data.values))".to_string()),
            ),
        );
        model.add_scalar(
            "max_value".to_string(),
            Variable::new(
                "max_value".to_string(),
                None,
                Some("=MAX(SORT(data.values))".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let min_val = result.scalars.get("min_value").unwrap().value.unwrap();
        assert_exact!(min_val, 10.0, "MIN(SORT(...)) should return 10.0");

        let max_val = result.scalars.get("max_value").unwrap().value.unwrap();
        assert_exact!(max_val, 40.0, "MAX(SORT(...)) should return 40.0");
    }
}

#[cfg(test)]
mod edge_case_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_sort_ascending_first() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![5.0, 3.0, 1.0, 4.0, 2.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=INDEX(SORT(data.values), 1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(1.0));
    }

    #[test]
    fn test_sort_and_min() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![3.0, 1.0, 4.0, 1.0, 5.0]),
        ));
        model.add_table(data);
        model.add_scalar(
            "min".to_string(),
            Variable::new(
                "min".to_string(),
                None,
                Some("=MIN(SORT(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let min_val = result.scalars.get("min").unwrap().value.unwrap();
        assert_exact!(min_val, 1.0);
    }

    #[test]
    fn test_sort_ascending_last() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![5.0, 3.0, 1.0, 4.0, 2.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=INDEX(SORT(data.values), 5)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(5.0));
    }

    #[test]
    fn test_sort_preserves_count() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![5.0, 3.0, 1.0, 4.0, 2.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNT(SORT(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(5.0));
    }
}
