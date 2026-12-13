//! SORT array function

use crate::core::array_calculator::evaluator::operators::sort_order;
use crate::core::array_calculator::evaluator::{
    evaluate, number_or, require_args_range, EvalContext, EvalError, Expr, Grid, Value,
};
use num_traits::ToPrimitive;

/// Evaluate SORT function - sorts the rows of an array in ascending order of
/// one of its columns, `sort_index` (the first when it is not given), as
/// Excel's SORT does: so the one row of a row constant stays as it is
/// (E-ARRAY-FUNCTIONS-ON-A-ROW). Every row is kept, in Excel's order:
/// numbers, then text without regard to case, then FALSE and TRUE, then
/// empty cells (E-UNIQUE-SORT-TEXT); rows that tie keep their order.
pub fn eval_sort(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("SORT", args, 1, 2)?;
    let grid = evaluate(&args[0], ctx)?.into_grid();
    let columns = grid.columns();
    // sort_index is from 1 to the array's columns, cut to a whole number
    let index = match args.get(1) {
        Some(arg) => number_or(arg, ctx, 1.0)?,
        None => 1.0,
    };
    let Some(by) = index
        .trunc()
        .to_usize()
        .filter(|by| (1..=columns).contains(by))
    else {
        return Err(EvalError::new(format!(
            "#VALUE!: SORT: sort_index {index} must be from 1 to the array's columns, {columns}"
        )));
    };
    let mut rows: Vec<&[Value]> = grid.chunks(columns).collect();
    rows.sort_by(|a, b| sort_order(&a[by - 1], &b[by - 1]));
    Ok(Value::Array(Grid::new(rows.concat(), columns)))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use crate::core::array_calculator::evaluator::{EvalContext, Value};
    use std::collections::HashMap;

    // E-ARRAY-FUNCTIONS-ON-A-ROW: SORT sorts rows (Excel's SORT page: by_col
    // FALSE sorts by row), and a row constant is one row, so it stays as it
    // is: INDEX(SORT({3,1,2}), 1) is 3, as LibreOffice 26 gives it (audit
    // lane, validation/sweep/arrayf.py case s_row_by_rows).
    #[test]
    fn sort_of_a_row_keeps_the_row() {
        use super::super::super::tests::is_exactly;
        is_exactly("INDEX(SORT({3,1,2}), 1)", 3.0);
        is_exactly("COLUMNS(SORT({3,1,2}))", 3.0);
    }

    // E-UNIQUE-SORT-TEXT: SORT orders numbers, then text, then logical
    // values, then empty cells, and keeps every row. Measured 2026-12-09 in
    // the maintainer's Excel (iOS): SORT({"b";2;TRUE;1;"a";FALSE}) is 1, 2,
    // a, b, FALSE, TRUE (validation/sweep/excel_asked.py, rows 7 to 12).
    // Text is compared without case, as Excel's sort does.
    #[test]
    fn sort_orders_numbers_then_text_then_logical_values() {
        use super::super::super::tests::{is_exactly_in, table, texts};
        let ctx = EvalContext::new();
        let text = |s: &str| Value::Text(s.to_string());
        assert_eq!(
            eval("SORT({\"b\";2;TRUE;1;\"a\";FALSE})", &ctx),
            Ok(Value::Array(
                vec![
                    Value::Number(1.0),
                    Value::Number(2.0),
                    text("a"),
                    text("b"),
                    Value::Boolean(false),
                    Value::Boolean(true),
                ]
                .into()
            ))
        );
        // The investigator's column g: b, a, B, c; Excel and LibreOffice
        // keep all four, in the order a, b, B, c (b before B, as given)
        let g = table(&[("g", texts(&["b", "a", "B", "c"]))]);
        is_exactly_in("ROWS(SORT(t.g))", &g, 4.0);
        is_exactly_in("XMATCH(\"c\", SORT(t.g))", &g, 4.0);
        assert_eq!(
            eval("SORT(t.g)", &g),
            Ok(Value::Array(
                vec![text("a"), text("b"), text("B"), text("c")].into()
            ))
        );
        // n: 1, empty, 3, empty: the empty cells are kept, last
        let n = table(&[(
            "n",
            vec![
                Value::Number(1.0),
                Value::Null,
                Value::Number(3.0),
                Value::Null,
            ],
        )]);
        is_exactly_in("ROWS(SORT(t.n))", &n, 4.0);
        assert_eq!(
            eval("SORT(t.n)", &n),
            Ok(Value::Array(
                vec![
                    Value::Number(1.0),
                    Value::Number(3.0),
                    Value::Null,
                    Value::Null
                ]
                .into()
            ))
        );
        // A column of logical values: TRUE, FALSE, TRUE, TRUE is 4 rows (Excel 4)
        let b = table(&[(
            "b",
            vec![
                Value::Boolean(true),
                Value::Boolean(false),
                Value::Boolean(true),
                Value::Boolean(true),
            ],
        )]);
        is_exactly_in("ROWS(SORT(t.b))", &b, 4.0);
        assert_eq!(eval("INDEX(SORT(t.b), 1)", &b), Ok(Value::Boolean(false)));
    }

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
mod row_formula_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table};

    // E-UNIQUE-SORT-TEXT: a row formula =SORT(g) of the text b, a, B, c
    // calculates, where it failed with 'the result has 0 values' (SORT gave
    // nothing for text). A row formula reads g's value in its own row, and
    // SORT of one value is that value (the maintainer's Excel, 2026-12-09:
    // SORT(5) is 5), so each row keeps its own: b, a, B, c.
    #[test]
    fn sort_in_a_row_formula_calculates() {
        let mut model = ParsedModel::new();
        let mut d = Table::new("d".to_string());
        d.add_column(Column::new(
            "g".to_string(),
            ColumnValue::Text(["b", "a", "B", "c"].map(String::from).to_vec()),
        ));
        d.add_row_formula("s".to_string(), "=SORT(g)".to_string());
        model.add_table(d);
        let result = ArrayCalculator::new(model).calculate_all();
        let sorted = result
            .ok()
            .and_then(|model| model.tables.get("d").cloned())
            .and_then(|d| d.columns.get("s").map(|s| s.values.clone()));
        assert_eq!(
            sorted,
            Some(ColumnValue::Text(
                ["b", "a", "B", "c"].map(String::from).to_vec()
            ))
        );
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
