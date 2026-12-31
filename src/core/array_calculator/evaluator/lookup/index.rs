//! INDEX function implementation

use crate::core::array_calculator::evaluator::{
    number_or, require_args_range, EvalContext, EvalError, Expr, Grid, Value,
};
use num_traits::ToPrimitive;

/// Evaluate INDEX function
/// INDEX(array, `row_num`, [`col_num`])
/// Returns the value at a given row and column of an array, which keeps its
/// rows and columns however it arrives (E-ROW-AND-COLUMN-SHAPE). Given one
/// number, an array of one row is indexed by its column, as Microsoft's
/// INDEX page says, one of one column by its row, and one of more rows and
/// columns gives the whole row. A row or column of 0 is the whole row or
/// column (the whole array when both are 0), and a row or column past the
/// array is #REF!, as in Excel
pub fn eval_index(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("INDEX", args, 2, 3)?;

    // The whole array; one value is an array of one, as in Excel (`INDEX(5, 1)` is 5)
    // An item in error is picked as any other, and is the error if it is
    // the one given (ADR-093)
    let grid = super::super::error_item::holding(&args[0], ctx)?.into_grid();
    let row_num = from_zero("row_num", number_or(&args[1], ctx, f64::NAN)?)?;
    let col_num = match args.get(2) {
        Some(arg) => Some(from_zero("col_num", number_or(arg, ctx, f64::NAN)?)?),
        None => None,
    };
    let (row, column) = match col_num {
        Some(col) => (row_num, col),
        None if grid.columns() == 1 => (row_num, Some(1.0)),
        None if grid.rows() == 1 => (Some(1.0), row_num),
        None => (row_num, None),
    };
    let columns = grid.columns();
    let picked: Vec<Value> = match (row, column) {
        (Some(row), Some(column)) => {
            let row = within("row", row, grid.rows())?;
            let column = within("column", column, columns)?;
            return Ok(grid[row * columns + column].clone());
        },
        (Some(row), None) => {
            let row = within("row", row, grid.rows())?;
            grid[row * columns..(row + 1) * columns].to_vec()
        },
        (None, Some(column)) => {
            let column = within("column", column, columns)?;
            grid.iter().skip(column).step_by(columns).cloned().collect()
        },
        (None, None) => return Ok(whole(grid)),
    };
    Ok(match (row, column) {
        (Some(_), None) => whole(Grid::row(picked)),
        _ => whole(Grid::from(picked)),
    })
}

/// The array as INDEX gives it: one value is that value, as in Excel
fn whole(grid: Grid) -> Value {
    match grid.as_slice() {
        [one] => one.clone(),
        _ => Value::Array(grid),
    }
}

/// A row or column number, from 1, as a place from 0 among `count`: one
/// past them is #REF!, as in Excel
fn within(what: &str, number: f64, count: usize) -> Result<usize, EvalError> {
    number
        .to_usize()
        .filter(|at| *at <= count)
        .map(|at| at - 1)
        .ok_or_else(|| {
            EvalError::new(format!(
                "#REF!: INDEX {what} {number} is past the array's last {what}, {count}"
            ))
        })
}

/// A row or column number: 1-based, cut to a whole number as Excel cuts it.
/// Text that is no number, or a negative number, is #VALUE! (Microsoft's
/// INDEX page); 0, cut to a whole number, is `None`: the whole column or row
pub(super) fn from_zero(name: &str, number: f64) -> Result<Option<f64>, EvalError> {
    if number.is_nan() {
        return Err(EvalError::new(format!(
            "#VALUE!: INDEX: {name} must be a number"
        )));
    }
    if number.trunc() < 0.0 {
        return Err(EvalError::new(format!(
            "#VALUE!: INDEX: {name} {number} is negative"
        )));
    }
    Ok((number.trunc() >= 1.0).then_some(number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::array_calculator::evaluator::tests::eval;
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};
    use std::collections::HashMap;

    // E-ROW-AND-COLUMN-SHAPE: a row that arrives from an operation or a
    // name is still a row, so INDEX reads its column. By hand: {1,2,3} * 2 is
    // the row 2, 4, 6, -{1,2,3} the row -1, -2, -3, and LET's x the row 1,
    // 2, 3 (Excel 6, -2 and 3, as the item reports; Forge refused them).
    #[test]
    fn index_reads_the_column_of_a_row_however_it_arrives() {
        use crate::core::array_calculator::evaluator::tests::is_exactly;
        is_exactly("INDEX({1,2,3} * 2, 1, 3)", 6.0);
        is_exactly("INDEX(-{1,2,3}, 1, 2)", -2.0);
        is_exactly("LET(x, {1,2,3}, INDEX(x, 1, 3))", 3.0);
    }

    #[test]
    fn test_index_function() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "col".to_string(),
            vec![
                Value::Number(10.0),
                Value::Number(20.0),
                Value::Number(30.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(eval("INDEX(t.col, 1)", &ctx).unwrap(), Value::Number(10.0));
        assert_eq!(eval("INDEX(t.col, 2)", &ctx).unwrap(), Value::Number(20.0));
    }

    #[test]
    fn test_index_basic() {
        let mut model = ParsedModel::new();
        let mut products = Table::new("products".to_string());
        products.add_column(Column::new(
            "product_name".to_string(),
            ColumnValue::Text(vec![
                "Widget A".to_string(),
                "Widget B".to_string(),
                "Widget C".to_string(),
            ]),
        ));
        model.add_table(products);

        let mut test = Table::new("test".to_string());
        test.add_column(Column::new(
            "index".to_string(),
            ColumnValue::Number(vec![1.0, 3.0, 2.0]),
        ));
        test.add_row_formula(
            "name".to_string(),
            "=INDEX(products.product_name, index)".to_string(),
        );
        model.add_table(test);

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");
        let result_table = result.tables.get("test").unwrap();

        let name = result_table.columns.get("name").unwrap();
        let texts = name.values.texts().unwrap();
        assert_eq!(texts[0], "Widget A");
        assert_eq!(texts[1], "Widget C");
        assert_eq!(texts[2], "Widget B");
    }

    #[test]
    fn test_index_function_basic() {
        let mut model = ParsedModel::new();

        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(table);

        model.add_scalar(
            "third".to_string(),
            Variable::new(
                "third".to_string(),
                None,
                Some("=INDEX(data.values, 3)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let val = result.scalars.get("third").unwrap().value.unwrap();
        assert!((val - 30.0).abs() < 0.01);
    }

    #[test]
    fn test_array_index_access() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "first".to_string(),
            Variable::new(
                "first".to_string(),
                None,
                Some("=data.values[0]".to_string()),
            ),
        );
        model.add_scalar(
            "last".to_string(),
            Variable::new(
                "last".to_string(),
                None,
                Some("=data.values[2]".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        assert!((result.scalars.get("first").unwrap().value.unwrap() - 10.0).abs() < 0.01);
        assert!((result.scalars.get("last").unwrap().value.unwrap() - 30.0).abs() < 0.01);
    }

    #[test]
    fn test_index_single_column() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "second".to_string(),
            Variable::new(
                "second".to_string(),
                None,
                Some("=INDEX(data.values, 2)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let second = result.scalars.get("second").unwrap().value.unwrap();
        assert!((second - 200.0).abs() < 0.01);
    }

    #[test]
    fn test_index_bounds_error() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("items".to_string());
        lookup_table.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![10.0, 20.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "idx".to_string(),
            ColumnValue::Number(vec![10.0]),
        ));
        data.row_formulas
            .insert("result".to_string(), "=INDEX(items.value, idx)".to_string());
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_err());
    }

    #[test]
    fn test_index_zero_row_num() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("items".to_string());
        lookup_table.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![10.0, 20.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "idx".to_string(),
            ColumnValue::Number(vec![0.0]),
        ));
        data.row_formulas
            .insert("result".to_string(), "=INDEX(items.value, idx)".to_string());
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_err());
    }

    #[test]
    fn test_array_index_out_of_bounds() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        model.add_table(data);
        model.add_scalar(
            "val".to_string(),
            Variable::new(
                "val".to_string(),
                None,
                Some("=data.values[100]".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_err(),
            "Array index [100] out of bounds [0-2] should error"
        );
    }

    #[test]
    fn test_index_first() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=INDEX(data.values, 1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(10.0));
    }

    #[test]
    fn test_index_last() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=INDEX(data.values, 5)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(50.0));
    }

    #[test]
    fn test_index_middle() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=INDEX(data.values, 3)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(30.0));
    }

    #[test]
    fn test_index_single() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![42.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=INDEX(data.values, 1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(42.0));
    }

    /// A row from 1, cut to a whole number as Excel cuts it
    #[test]
    fn a_row_is_a_whole_number_from_one() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[10.0, 20.0, 30.0]))]);
        h::is_exactly_in("INDEX(t.v, 1.9)", &ctx, 10.0);
        h::is_exactly_in("INDEX(t.v, 3)", &ctx, 30.0);
        // 0.5 is cut to 0: the whole column, as Microsoft's INDEX page says
        h::is_exactly_in("SUM(INDEX(t.v, 0.5))", &ctx, 60.0);
        assert!(h::error_in("INDEX(t.v, 4)", &ctx).contains("past the array's last row, 3"));
        assert!(h::error_in("INDEX(t.v, 1E+20)", &ctx).contains("past the array's last row, 3"));
    }

    /// Text where a number goes, or an argument that is an error, is an error
    #[test]
    fn an_argument_that_is_no_number_fails() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0]))]);
        assert!(
            h::error_in("INDEX(t.v, 1/0)", &ctx).contains(""),
            "INDEX(t.v, 1/0)"
        );
    }

    /// The column argument (E-INDEX-COLUMN-ARGUMENT). Microsoft's INDEX
    /// page: a one-row array is indexed by its column number, and a row or
    /// column past the array is #REF!; `LibreOffice` 26.2 and Gnumeric agree
    /// (`INDEX({1,2,3}, 1, 3)` is 3 in both)
    #[test]
    fn the_column_argument_is_read() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0, 4.0, 5.0]))]);
        // Forge gave 1: the third column of the row 1, 2, 3 is 3
        h::is_exactly_in("INDEX({1,2,3}, 1, 3)", &ctx, 3.0);
        // Forge gave 2: a one-row array has no row 2
        h::fails_in("INDEX({1,2,3}, 2, 1)", &ctx, "#REF!");
        // Forge gave 1: a one-column array has no column 2
        h::fails_in("INDEX({1;2;3}, 1, 2)", &ctx, "#REF!");
        // Forge gave 3: a table column is one column
        h::fails_in("INDEX(t.v, 3, 2)", &ctx, "#REF!");
    }

    /// Column 1 of a column, cut to a whole number as the row is, is the
    /// row's value; a row with no column number is indexed by the one
    /// number, as Microsoft's page says for an array of one row
    #[test]
    fn column_one_and_a_row_without_a_column() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[10.0, 20.0, 30.0]))]);
        h::is_exactly_in("INDEX(t.v, 2, 1)", &ctx, 20.0);
        h::is_exactly_in("INDEX(t.v, 2, 1.9)", &ctx, 20.0);
        h::is_exactly_in("INDEX({1;2;3}, 3, 1)", &ctx, 3.0);
        h::is_exactly_in("INDEX({10,20,30}, 2)", &ctx, 20.0);
        h::is_exactly_in("INDEX({10,20,30}, 1, 2.5)", &ctx, 20.0);
        h::is_exactly_in("INDEX({10,20,30}, 1.7, 1)", &ctx, 10.0);
        h::fails_in("INDEX({10,20,30}, 1, 4)", &ctx, "#REF!");
        h::fails_in("INDEX(5, 1, 2)", &ctx, "#REF!");
        // A column of 0.5 is cut to 0: the row's value (Microsoft's INDEX page)
        h::is_exactly_in("INDEX(t.v, 3, 0.5)", &ctx, 30.0);
        // Row or column 0 is the whole row or column (hand sums: 1 + 2 = 3)
        h::is_exactly_in("SUM(INDEX({1,2}, 1, 0))", &ctx, 3.0);
        h::is_exactly_in("INDEX({1,2}, 0, 1)", &ctx, 1.0);
        h::fails_in(
            "INDEX(t.v, -1)",
            &ctx,
            "#VALUE!: INDEX: row_num -1 is negative",
        );
        h::each_argument(
            "INDEX",
            &[
                ("{1, 2}", None),
                // text that is no number is #VALUE! (E-TEXT-ARGUMENT-READ-AS-ZERO)
                ("1", Some("#VALUE!: \"x\" is not a number")),
                ("2", Some("#VALUE!: \"x\" is not a number")),
            ],
        );
        // -0.5 is cut to 0, not negative: the whole column
        h::is_exactly_in("SUM(INDEX(t.v, -0.5))", &ctx, 60.0);
    }

    /// Blind cases (ADR-090): written by a fresh agent from the roadmap
    /// item, ADR-064 and Excel's INDEX page alone, each with its source as
    /// it gave it. "Microsoft" is Microsoft's INDEX page; "`LibreOffice`" a
    /// figure `LibreOffice` gave the agent; "derived" worked by hand. Those it
    /// marked unsure say so
    #[test]
    fn blind_cases() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0]))]);
        let is = |formula: &str, value: f64| h::is_exactly_in(formula, &ctx, value);
        let fails = |formula: &str, code: &str| h::fails_in(formula, &ctx, code);
        is("INDEX({5},1,1)", 5.0); // Microsoft; LibreOffice 5
        fails("INDEX({5},1,2)", "#REF!"); // Microsoft, past the last column; LibreOffice #REF!
        fails("INDEX({5},2,1)", "#REF!"); // Microsoft, past the last row
        is("INDEX({1,2,3},1,3)", 3.0); // Microsoft
        is("INDEX({1,2,3},1,1)", 1.0); // derived
        is("INDEX({1,2,3},1,2)", 2.0); // derived
        fails("INDEX({1,2,3},1,4)", "#REF!"); // Microsoft, past the last column
        fails("INDEX({1,2,3},2,1)", "#REF!"); // Microsoft, row 2 of one row
        is("INDEX({1,2,3},1,2.9)", 2.0); // Excel cuts a fraction
        is("INDEX({1;2;3},2.9,1)", 2.0); // LibreOffice 2; Excel cuts a fraction
        fails("INDEX({1;2;3},1,3)", "#REF!"); // LibreOffice #REF!
        fails("INDEX({1;2;3},1,2)", "#REF!"); // LibreOffice #REF!
        is("INDEX({1;2;3},2,1)", 2.0); // LibreOffice 2
        is("INDEX({1;2;3;4;5},3,1)", 3.0); // Microsoft; derived
        fails("INDEX({1;2;3;4;5},3,2)", "#REF!"); // Microsoft
        fails("INDEX({1,2,3},1,-1)", "#VALUE!"); // Microsoft, a negative column
        fails("INDEX({1,2,3},1,1E+20)", "#REF!"); // derived; unsure: Excel may give #VALUE!
        assert_eq!(h::text("INDEX({\"a\",\"b\",\"c\"},1,2)"), "b"); // derived
        assert_eq!(
            h::eval("INDEX({TRUE,FALSE,TRUE},1,2)", &ctx).ok(),
            Some(Value::Boolean(false))
        ); // derived
        is("INDEX({1,2,3},1,TRUE)", 1.0); // unsure: Excel reads TRUE as 1
        is("INDEX({1,2,3},1,\"2\")", 2.0); // unsure: Excel reads numeric text
        is("INDEX({1,2,3},3)", 3.0); // Microsoft: one row, one number is the column
    }

    /// One value is an array of one value, as in Excel; an error in an
    /// argument is the error
    #[test]
    fn one_value_and_errors_in_arguments() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("INDEX(5, 1)", 5.0);
        assert_eq!(h::text("INDEX(\"a\", 1)"), "a");
        h::fails_with(
            "INDEX(5, 2)",
            "#REF!: INDEX row 2 is past the array's last row, 1",
        );
        // One number of a table of more rows and columns is its whole row
        // (Excel's INDEX page): SEQUENCE(3, 2) is 1 2 / 3 4 / 5 6, so row 2
        // sums to 7 and row 3 to 11, by hand
        h::is_exactly("SUM(INDEX(SEQUENCE(3, 2), 2))", 7.0);
        h::is_exactly("SUM(INDEX(SEQUENCE(3, 2), 3))", 11.0);
        h::is_exactly("COLUMNS(INDEX(SEQUENCE(3, 2), 3))", 2.0);
        // One number past a table's rows: #REF! (Excel's INDEX page)
        h::fails_with(
            "INDEX(SEQUENCE(2, 3), 3)",
            "#REF!: INDEX row 3 is past the array's last row, 2",
        );
        h::each_argument("INDEX", &[("{1, 2}", None), ("2", None)]);
    }

    /// A row or column of 0 of an array of more rows and columns is the
    /// whole row or column (Microsoft's INDEX page): SEQUENCE(3, 2) is
    /// 1 2 / 3 4 / 5 6, so column 2 is 2, 4, 6 (sum 12), row 2 is 3, 4 (sum
    /// 7), and the whole array sums to 21, by hand
    #[test]
    fn zero_in_a_table_of_more_rows_and_columns() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("SUM(INDEX(SEQUENCE(3, 2), 0, 2))", 12.0);
        h::is_exactly("ROWS(INDEX(SEQUENCE(3, 2), 0, 2))", 3.0);
        h::is_exactly("SUM(INDEX(SEQUENCE(3, 2), 2, 0))", 7.0);
        h::is_exactly("COLUMNS(INDEX(SEQUENCE(3, 2), 2, 0))", 2.0);
        h::is_exactly("SUM(INDEX(SEQUENCE(3, 2), 0, 0))", 21.0);
        h::is_exactly("SUM(INDEX(SEQUENCE(3, 2), 0))", 21.0);
        h::fails_with(
            "INDEX(SEQUENCE(3, 2), 0, 3)",
            "#REF!: INDEX column 3 is past the array's last column, 2",
        );
        h::fails_with(
            "INDEX(SEQUENCE(3, 2), 4, 0)",
            "#REF!: INDEX row 4 is past the array's last row, 3",
        );
    }

    /// Blind cases of INDEX with a row or column of 0, written by a fresh
    /// agent from Microsoft's INDEX page alone (d.v is 1 to 5, so a sum is
    /// 15; {10,20,30} sums to 60 by hand). Each figure is the agent's
    #[test]
    fn blind_cases_of_a_row_or_column_of_zero() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0, 4.0, 5.0]))]);
        for (formula, figure) in [
            ("INDEX({7}, 0, 0)", 7.0),
            ("INDEX(t.v, 1)", 1.0),
            ("INDEX(t.v, 5)", 5.0),
            ("INDEX(t.v, 2.9)", 2.0),
            ("SUM(INDEX(t.v, 0.5))", 15.0),
            ("SUM(INDEX(t.v, 0))", 15.0),
            ("SUM(INDEX(t.v, 0, 0))", 15.0),
            ("SUM(INDEX(t.v, 0, 1))", 15.0),
            ("INDEX(t.v, 3, 0)", 3.0),
            ("INDEX(t.v, \"2\")", 2.0),
            ("INDEX(t.v, TRUE)", 1.0),
            ("INDEX({10,20,30}, 2)", 20.0),
            ("INDEX({10,20,30}, 0, 2)", 20.0),
            ("INDEX({10,20,30}, 0, 3.99)", 30.0),
            ("SUM(INDEX({10,20,30}, 0))", 60.0),
            ("SUM(INDEX({10,20,30}, 0, 0.5))", 60.0),
            ("INDEX({10;20;30}, 2)", 20.0),
            ("LEN(INDEX({10,\"a\",TRUE}, 0, 2))", 1.0),
        ] {
            h::is_exactly_in(formula, &ctx, figure);
        }
        for (formula, code) in [
            ("INDEX(t.v, 6)", "#REF!"),
            ("INDEX(t.v, 1E+300)", "#REF!"),
            ("INDEX(t.v, -1)", "#VALUE!"),
            ("INDEX(t.v, 1, 2)", "#REF!"),
            ("INDEX(t.v, \"two\")", "#VALUE!"),
            ("INDEX({10,20,30}, 4)", "#REF!"),
            ("INDEX({10,20,30}, 1, 4)", "#REF!"),
            ("INDEX({10,20,30}, 0, -1)", "#VALUE!"),
        ] {
            h::fails_in(formula, &ctx, code);
        }
    }
}
