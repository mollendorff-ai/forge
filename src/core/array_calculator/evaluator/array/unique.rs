//! UNIQUE and COUNTUNIQUE array functions

use crate::core::array_calculator::evaluator::{
    collect_values_as_vec, evaluate, require_args, EvalContext, EvalError, Expr, Grid, Value,
};
use crate::core::precision;

/// What makes two values the same for UNIQUE and COUNTUNIQUE: the same text
/// without regard to case (Excel's `ROWS(UNIQUE({"a";"A"}))` is 1, measured
/// in the maintainer's Excel on iOS, 2026-12-12), and a number, a logical value
/// and a text of the same digits are three values, as `=` takes them.
fn same_value_key(v: &Value) -> (String, bool) {
    (v.as_text().to_lowercase(), matches!(v, Value::Text(_)))
}

/// Evaluate UNIQUE function - returns the unique rows of an array, the first
/// of each, as Excel's UNIQUE compares rows: a row whose every item is the
/// same as another's is a repeat (E-ARRAY-FUNCTIONS-ON-A-ROW), so the one
/// row of a row constant comes back whole. An empty cell is compared as
/// empty and given back as 0, as a formula never gives an empty cell
/// (ADR-059, decision 3)
pub fn eval_unique(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("UNIQUE", args, 1)?;
    let grid = evaluate(&args[0], ctx)?.into_grid();
    let columns = grid.columns();
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<Value> = grid
        .chunks(columns)
        .filter(|row| seen.insert(row.iter().map(same_value_key).collect::<Vec<_>>()))
        .flatten()
        .map(|value| match value {
            Value::Null => Value::Number(0.0),
            other => other.clone(),
        })
        .collect();
    Ok(Value::Array(Grid::new(unique, columns)))
}

/// Evaluate COUNTUNIQUE function - returns count of unique values
pub fn eval_countunique(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("COUNTUNIQUE", args, 1)?;
    let values = collect_values_as_vec(&args[0], ctx)?;
    let seen: std::collections::HashSet<_> = values.iter().map(same_value_key).collect();
    Ok(Value::Number(precision::count(seen.len())))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use crate::core::array_calculator::evaluator::{EvalContext, Value};
    use std::collections::HashMap;

    // E-ARRAY-FUNCTIONS-ON-A-ROW: UNIQUE compares rows (Excel's UNIQUE page:
    // by_col FALSE compares rows), and a row constant is one row, so it comes
    // back whole: SUM 4 and COLUMNS 3, as LibreOffice 26 gives them (audit
    // lane, validation/sweep/arrayf.py cases u_row_whole*); by hand, the one
    // row {1,2,1} has no other row to repeat it.
    #[test]
    fn unique_gives_an_empty_cell_back_as_zero() {
        use super::super::super::tests::{is_exactly_in, table};
        // A blind case of workstream 5 (from Excel's pages): UNIQUE of 1,
        // empty, 1, 2 is 1, 0, 2, as a formula never gives an empty cell
        // (ADR-059, decision 3), so COUNTA counts 3 (Forge gave 2)
        let v = table(&[(
            "v",
            vec![
                Value::Number(1.0),
                Value::Null,
                Value::Number(1.0),
                Value::Number(2.0),
            ],
        )]);
        is_exactly_in("COUNTA(UNIQUE(t.v))", &v, 3.0);
        is_exactly_in("INDEX(UNIQUE(t.v), 2)", &v, 0.0);
    }

    #[test]
    fn unique_of_a_row_is_the_row_whole() {
        use super::super::super::tests::is_exactly;
        is_exactly("SUM(UNIQUE({1,2,1}))", 4.0);
        is_exactly("COLUMNS(UNIQUE({1,2,1}))", 3.0);
        is_exactly("ROWS(UNIQUE({1,2,1}))", 1.0);
    }

    #[test]
    fn test_unique() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Text("A".to_string()),
                Value::Text("B".to_string()),
                Value::Text("A".to_string()),
                Value::Text("C".to_string()),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        let result = eval("UNIQUE(t.data)", &ctx).unwrap();
        let text = |t: &str| Value::Text(t.to_string());
        assert_eq!(
            result,
            Value::Array(vec![text("A"), text("B"), text("C")].into())
        );
    }

    // UNIQUE keeps a number and the same digits as text apart, as Excel's
    // `=` does (E-UNIQUE-NUMBER-AND-TEXT). Figure measured in the
    // maintainer's Excel (iOS), 2026-12-09: ROWS(UNIQUE({1;"1"})) is 2.
    #[test]
    fn unique_keeps_a_number_and_its_text_apart() {
        use super::super::super::tests::is_exactly;
        is_exactly("ROWS(UNIQUE({1;\"1\"}))", 2.0);
        is_exactly("ROWS(UNIQUE({1;1}))", 1.0);
        is_exactly("ROWS(UNIQUE({\"1\";\"1\"}))", 1.0);
    }

    // COUNTUNIQUE agrees with ROWS(UNIQUE(...)) (E-COUNTUNIQUE-NUMBER-AND-TEXT).
    // Figure from Excel's ROWS(UNIQUE({1;"1"})), 2, measured 2026-12-09.
    #[test]
    fn countunique_keeps_a_number_and_its_text_apart() {
        use super::super::super::tests::is_exactly;
        is_exactly("COUNTUNIQUE({1;\"1\"})", 2.0);
        is_exactly("COUNTUNIQUE({1;1})", 1.0);
        is_exactly("COUNTUNIQUE({\"1\";\"1\"})", 1.0);
        is_exactly("COUNTUNIQUE({TRUE;1;\"TRUE\"})", 3.0);
    }

    /// COUNTUNIQUE, VARP, STDEVP and the holidays of NETWORKDAYS and WORKDAY
    /// read the column, as COUNTA, VAR.P and Excel's pages of both do, and
    /// read the row's one value: 1, 0, 0, 4 workdays of 5 and the next day
    /// but one. By hand: 1, 1, 2 holds 2 values, whose variance is 2/9 (mean
    /// 4/3); a, b, b holds 2; of Monday 15 to Friday 19 January 2024 the
    /// three holidays between leave 2, and the workday after Monday is Friday
    #[test]
    fn a_row_formula_counts_the_column_and_its_holidays() {
        use crate::core::array_calculator::evaluator::tests as h;
        let day = |text: &'static str| vec![text; 3];
        let ctx = h::table(&[
            ("k", h::numbers(&[1.0, 1.0, 2.0])),
            ("t", h::texts(&["a", "b", "b"])),
            ("from", h::texts(&day("2024-01-15"))),
            ("to", h::texts(&day("2024-01-19"))),
            ("off", h::texts(&["2024-01-16", "2024-01-17", "2024-01-18"])),
        ]);
        for row in 0..3 {
            let ctx = ctx.clone().with_row(row, 3);
            for (formula, expected) in [
                ("COUNTUNIQUE(t.k)", 2.0),
                ("COUNTUNIQUE(t.t)", 2.0),
                ("1 / COUNTUNIQUE(t.k)", 0.5),
                ("VARP(t.k)", 2.0 / 9.0),
                ("STDEVP(t.k)", (2.0_f64 / 9.0).sqrt()),
                ("NETWORKDAYS(t.from, t.to, t.off)", 2.0),
                ("WORKDAY(t.from, 1, t.off) - t.to", 0.0),
            ] {
                let got = h::number_in(formula, &ctx);
                assert!((got - expected).abs() < 1e-12, "{formula}: {got}");
            }
        }
    }

    // Blind cases of a fresh agent (ADR-090) for COUNTUNIQUE, as it wrote
    // them: figures are Excel's ROWS(UNIQUE(x)) by its documentation, or by hand.
    #[test]
    fn countunique_blind_cases() {
        use super::super::super::tests::is_exactly;
        for (formula, expected) in [
            ("COUNTUNIQUE({1})", 1.0),
            ("COUNTUNIQUE({0})", 1.0),
            ("COUNTUNIQUE({1;1;1})", 1.0),
            ("COUNTUNIQUE({1;\"1\";2})", 3.0),
            ("COUNTUNIQUE({0;FALSE;\"\"})", 3.0),
            ("COUNTUNIQUE({-1;1;-1})", 2.0),
            ("COUNTUNIQUE({\"1\";\"01\"})", 2.0),
            ("COUNTUNIQUE({1;2;3;2;1})", 3.0),
            ("COUNTUNIQUE({\"\";\"\"})", 1.0),
            // Excel iOS, 2026-12-12 (maintainer, one-cell array formula):
            // =ROWS(UNIQUE({"a";"A"})) gives 1 (E-UNIQUE-TEXT-CASE)
            ("COUNTUNIQUE({\"a\";\"A\"})", 1.0),
            ("COUNTUNIQUE({1,2,2})", 2.0),
        ] {
            is_exactly(formula, expected);
        }
    }

    // Blind cases of a fresh agent (ADR-090), figures from Excel's rules or by
    // hand as it wrote them: equal values are one, a number, a logical value
    // and a text are three kinds.
    // UNIQUE takes "a" and "A" as one value and keeps the first spelling
    // (E-UNIQUE-TEXT-CASE). Excel iOS, 2026-12-12: ROWS(UNIQUE({"a";"A"})) is 1.
    #[test]
    fn unique_ignores_the_case_of_text_and_keeps_the_first() {
        use super::super::super::tests::is_exactly;
        is_exactly("ROWS(UNIQUE({\"a\";\"A\"}))", 1.0);
        is_exactly("ROWS(UNIQUE({\"a\";\"A\";\"b\"}))", 2.0);
        // the first spelling is kept, compared as exact text
        for (formula, first) in [
            ("INDEX(UNIQUE({\"a\";\"A\";\"b\"}), 1)", "a"),
            ("INDEX(UNIQUE({\"A\";\"a\"}), 1)", "A"),
        ] {
            assert_eq!(
                eval(formula, &EvalContext::new()),
                Ok(Value::Text(first.to_string())),
                "{formula}"
            );
        }
        // a logical value is still no text, whatever its case
        is_exactly("ROWS(UNIQUE({TRUE;\"true\"}))", 2.0);
    }

    #[test]
    fn unique_blind_cases() {
        use super::super::super::tests::is_exactly;
        // equal numbers are one value
        is_exactly("ROWS(UNIQUE({1;1;1}))", 1.0);
        // TRUE, 1 and "TRUE" differ, as `=` takes them
        is_exactly("ROWS(UNIQUE({TRUE;1;\"TRUE\"}))", 3.0);
        // -1 twice is one, 1 another, "-1" a third
        is_exactly("ROWS(UNIQUE({-1;1;-1;\"-1\"}))", 3.0);
        // first occurrences in order: the second row is the text "3"
        is_exactly("IF(ISTEXT(INDEX(UNIQUE({3;\"3\";3}), 2)), 1, 0)", 1.0);
    }

    #[test]
    fn an_error_in_the_argument_is_the_error() {
        use super::super::super::tests::each_argument;
        each_argument("UNIQUE", &[("1", None)]);
        each_argument("COUNTUNIQUE", &[("1", None)]);
    }

    #[test]
    fn test_countunique() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Text("A".to_string()),
                Value::Text("B".to_string()),
                Value::Text("A".to_string()),
                Value::Text("C".to_string()),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(
            eval("COUNTUNIQUE(t.data)", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }
}

#[cfg(test)]
mod integration_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_countunique_function() {
        let mut model = ParsedModel::new();

        let mut sales = Table::new("sales".to_string());
        sales.add_column(Column::new(
            "product".to_string(),
            ColumnValue::Text(vec![
                "Apple".to_string(),
                "Banana".to_string(),
                "Apple".to_string(),
                "Orange".to_string(),
                "Banana".to_string(),
            ]),
        ));
        sales.add_column(Column::new(
            "quantity".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 10.0, 30.0, 20.0]),
        ));
        model.add_table(sales);

        model.add_scalar(
            "unique_products".to_string(),
            Variable::new(
                "unique_products".to_string(),
                None,
                Some("=COUNTUNIQUE(sales.product)".to_string()),
            ),
        );

        model.add_scalar(
            "unique_quantities".to_string(),
            Variable::new(
                "unique_quantities".to_string(),
                None,
                Some("=COUNTUNIQUE(sales.quantity)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let unique_products = result
            .scalars
            .get("unique_products")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(
            unique_products,
            3.0,
            "Should have 3 unique products, got {unique_products}"
        );

        let unique_quantities = result
            .scalars
            .get("unique_quantities")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(
            unique_quantities,
            3.0,
            "Should have 3 unique quantities, got {unique_quantities}"
        );
    }

    #[test]
    fn test_unique_function_as_count() {
        let mut model = ParsedModel::new();

        let mut flags = Table::new("flags".to_string());
        flags.add_column(Column::new(
            "active".to_string(),
            ColumnValue::Boolean(vec![true, false, true, true, false]),
        ));
        model.add_table(flags);

        model.add_scalar(
            "unique_flags".to_string(),
            Variable::new(
                "unique_flags".to_string(),
                None,
                Some("=COUNTUNIQUE(flags.active)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let unique_flags = result.scalars.get("unique_flags").unwrap().value.unwrap();
        assert_exact!(
            unique_flags,
            2.0,
            "Should have 2 unique boolean values (true, false), got {unique_flags}"
        );
    }
}

#[cfg(test)]
mod edge_case_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_unique_all_same() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![5.0, 5.0, 5.0, 5.0, 5.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNT(UNIQUE(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(1.0));
    }

    #[test]
    fn test_unique_all_different() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNT(UNIQUE(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(5.0));
    }

    #[test]
    fn test_countunique_all_same() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![5.0, 5.0, 5.0, 5.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNTUNIQUE(data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(1.0));
    }

    #[test]
    fn test_countunique_all_diff() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNTUNIQUE(data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(5.0));
    }

    #[test]
    fn test_countunique_with_dates() {
        let mut model = ParsedModel::new();

        let mut events = Table::new("events".to_string());
        events.add_column(Column::new(
            "date".to_string(),
            ColumnValue::Date(vec![
                "2024-01-15".to_string(),
                "2024-01-16".to_string(),
                "2024-01-15".to_string(),
                "2024-01-17".to_string(),
            ]),
        ));
        model.add_table(events);

        model.add_scalar(
            "unique_dates".to_string(),
            Variable::new(
                "unique_dates".to_string(),
                None,
                Some("=COUNTUNIQUE(events.date)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let unique_dates = result.scalars.get("unique_dates").unwrap().value.unwrap();
        assert_exact!(unique_dates, 3.0);
    }

    #[test]
    fn test_countunique_edge_cases() {
        let mut model = ParsedModel::new();

        let mut single = Table::new("single".to_string());
        single.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![42.0]),
        ));
        model.add_table(single);

        let mut same = Table::new("same".to_string());
        same.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![5.0, 5.0, 5.0, 5.0]),
        ));
        model.add_table(same);

        let mut different = Table::new("different".to_string());
        different.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        model.add_table(different);

        let mut floats = Table::new("floats".to_string());
        floats.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![1.0, 1.0, 2.0, 2.0]),
        ));
        model.add_table(floats);

        model.add_scalar(
            "single_unique".to_string(),
            Variable::new(
                "single_unique".to_string(),
                None,
                Some("=COUNTUNIQUE(single.value)".to_string()),
            ),
        );

        model.add_scalar(
            "same_unique".to_string(),
            Variable::new(
                "same_unique".to_string(),
                None,
                Some("=COUNTUNIQUE(same.value)".to_string()),
            ),
        );

        model.add_scalar(
            "different_unique".to_string(),
            Variable::new(
                "different_unique".to_string(),
                None,
                Some("=COUNTUNIQUE(different.value)".to_string()),
            ),
        );

        model.add_scalar(
            "floats_unique".to_string(),
            Variable::new(
                "floats_unique".to_string(),
                None,
                Some("=COUNTUNIQUE(floats.value)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        assert_exact!(
            result.scalars.get("single_unique").unwrap().value.unwrap(),
            1.0
        );
        assert_exact!(
            result.scalars.get("same_unique").unwrap().value.unwrap(),
            1.0
        );
        assert_exact!(
            result
                .scalars
                .get("different_unique")
                .unwrap()
                .value
                .unwrap(),
            5.0
        );
        assert_exact!(
            result.scalars.get("floats_unique").unwrap().value.unwrap(),
            2.0
        );
    }

    #[test]
    fn test_countunique_empty_text_values() {
        let mut model = ParsedModel::new();

        let mut mixed = Table::new("mixed".to_string());
        mixed.add_column(Column::new(
            "name".to_string(),
            ColumnValue::Text(vec![
                String::new(),
                "Alice".to_string(),
                String::new(),
                "Bob".to_string(),
                "Alice".to_string(),
            ]),
        ));
        model.add_table(mixed);

        model.add_scalar(
            "unique_names".to_string(),
            Variable::new(
                "unique_names".to_string(),
                None,
                Some("=COUNTUNIQUE(mixed.name)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let unique_names = result.scalars.get("unique_names").unwrap().value.unwrap();
        assert_exact!(unique_names, 3.0);
    }

    #[test]
    fn test_countunique_in_expression() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "category".to_string(),
            ColumnValue::Text(vec![
                "A".to_string(),
                "B".to_string(),
                "A".to_string(),
                "C".to_string(),
            ]),
        ));
        model.add_table(data);

        model.add_scalar(
            "unique_times_10".to_string(),
            Variable::new(
                "unique_times_10".to_string(),
                None,
                Some("=COUNTUNIQUE(data.category) * 10".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let result_val = result
            .scalars
            .get("unique_times_10")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(result_val, 30.0);
    }

    #[test]
    fn test_countunique_numbers() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 2.0, 3.0, 1.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "unique".to_string(),
            Variable::new(
                "unique".to_string(),
                None,
                Some("=COUNTUNIQUE(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let unique = result.scalars.get("unique").unwrap().value.unwrap();
        assert!((unique - 3.0).abs() < 0.01);
    }

    #[test]
    fn test_countunique_numbers_basic() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 2.0, 3.0, 3.0, 3.0]),
        ));
        model.add_table(data);
        model.add_scalar(
            "count".to_string(),
            Variable::new(
                "count".to_string(),
                None,
                Some("=COUNTUNIQUE(data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["count"].value.unwrap(), 3.0);
    }

    #[test]
    fn test_unique_function() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 2.0, 3.0, 3.0]),
        ));
        model.add_table(data);
        model.add_scalar(
            "count".to_string(),
            Variable::new(
                "count".to_string(),
                None,
                Some("=COUNT(UNIQUE(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["count"].value.unwrap(), 3.0);
    }

    #[test]
    fn test_unique_some_dups() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 2.0, 3.0, 3.0, 3.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNT(UNIQUE(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(3.0));
    }

    #[test]
    fn test_unique_sum() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 2.0, 3.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SUM(UNIQUE(data.values))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(6.0));
    }

    #[test]
    fn test_countunique_mixed() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 2.0, 3.0, 3.0, 3.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNTUNIQUE(data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(3.0));
    }
}
