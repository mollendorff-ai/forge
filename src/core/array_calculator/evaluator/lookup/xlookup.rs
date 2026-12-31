//! XLOOKUP, VLOOKUP, HLOOKUP function implementations
//!
//! Functions

use super::match_fn::{approximate_match, each_value, exact_match, not_one_line, xmatch_index};
use super::range_of;
use crate::core::array_calculator::evaluator::each_item::{at, past};
use crate::core::array_calculator::evaluator::typed::{forget_given, record_given, record_items};
use crate::core::array_calculator::evaluator::{
    evaluate, number_or, require_args_range, EvalContext, EvalError, Expr, Grid, Value,
};
use num_traits::ToPrimitive;
use std::cell::{OnceCell, RefCell};

/// Evaluate XLOOKUP function
/// `XLOOKUP(lookup_value`, `lookup_array`, `return_array`, [`if_not_found`], [`match_mode`], [`search_mode`])
pub fn eval_xlookup(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("XLOOKUP", args, 3, 6)?;

    let lookup_val = evaluate(&args[0], ctx)?;

    let lookup_values = range_of(&args[1], ctx, "XLOOKUP lookup_array must be an array")?;
    let return_values = range_of(&args[2], ctx, "XLOOKUP return_array must be an array")?;

    let match_mode = if args.len() > 4 {
        number_or(&args[4], ctx, 0.0)?
    } else {
        0.0
    };
    let search_mode = if args.len() > 5 {
        number_or(&args[5], ctx, 1.0)?
    } else {
        1.0
    };

    if lookup_values.is_table() {
        return Err(EvalError::new(format!(
            "#VALUE!: XLOOKUP: {}",
            not_one_line(&lookup_values)
        )));
    }

    // Across a row it returns a column of the return array, and down a column
    // a row, one cell being one row (`LibreOffice` 26.2): a row and a column
    // do not pair up, as in Excel
    let across = lookup_values.rows() == 1 && lookup_values.len() > 1;
    let paired = if across {
        return_values.columns()
    } else {
        return_values.rows()
    };
    if lookup_values.len() != paired {
        return Err(EvalError::new(format!(
            "#VALUE!: XLOOKUP: lookup_array ({}) and return_array ({paired}) must have same length, counted in {}",
            lookup_values.len(),
            if across { "columns" } else { "rows" },
        )));
    }
    let several_given = matches!(&lookup_val, Value::Array(values) if values.len() > 1);
    if several_given && return_values.len() > paired {
        return Err(EvalError::refusal(
            "XLOOKUP: a return_array of several rows and columns is read for one value at a time",
        ));
    }

    // The fallback is read once, and only when a value is not found: an
    // error in it is no answer to a match (E-ERROR-IN-AN-ARGUMENT)
    let fallback = OnceCell::new();
    // The argument each value gave, for N to read it by: the return array or
    // the fallback
    let given = RefCell::new(Vec::new());
    let several = match &lookup_val {
        Value::Array(values) if values.len() > 1 => Some(values.columns()),
        _ => None,
    };
    let result = each_value(&lookup_val, |value, place| {
        let found = xmatch_index("XLOOKUP", value, &lookup_values, match_mode, search_mode);
        given.borrow_mut().push(match &found {
            Ok(Some(_)) => 2,
            Ok(None) => 3,
            Err(_) => args.len(),
        });
        if let Some(i) = found? {
            return Ok(line(&return_values, i, across));
        }
        let Some(if_not_found) = args.get(3) else {
            return Err(EvalError::new("#N/A: XLOOKUP: no match found"));
        };
        match (
            fallback
                .get_or_init(|| evaluate(if_not_found, ctx))
                .clone()?,
            several,
        ) {
            // A list of fallbacks pairs up with the values, as an argument
            // of one value does
            (Value::Array(items), Some(columns)) => {
                let (row, column) = (place / columns, place % columns);
                at(&items, row, column)
                    .cloned()
                    .ok_or_else(|| past("XLOOKUP", row, column))
            },
            (whole, _) => Ok(whole),
        }
    });
    let given = given.into_inner();
    match given.split_first() {
        Some((first, others)) if others.iter().all(|other| other == first) => {
            record_given(args, Some(*first));
        },
        // some gave the one and some the other, each item its own
        _ => {
            forget_given(args);
            record_items(args, several.unwrap_or(1), given);
        },
    }
    result
}

/// Column `i` of `table` when `across`, else row `i`: its one value when it
/// has one
fn line(table: &Grid, i: usize, across: bool) -> Value {
    let columns = table.columns();
    let (start, step, length) = if across {
        (i, columns, table.rows())
    } else {
        (i * columns, 1, columns)
    };
    let items: Vec<Value> = table
        .iter()
        .skip(start)
        .step_by(step)
        .take(length)
        .cloned()
        .collect();
    match items.as_slice() {
        [one] => one.clone(),
        _ => Value::Array(Grid::new(items, if across { 1 } else { columns })),
    }
}

/// Evaluate VLOOKUP function
/// `VLOOKUP(lookup_value`, `table_array`, `col_index`, [`range_lookup`])
pub fn eval_vlookup(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    first_line_lookup(&ONE_COLUMN, args, ctx)
}

/// Evaluate HLOOKUP function
/// `HLOOKUP(lookup_value`, `table_array`, `row_index`, [`range_lookup`])
pub fn eval_hlookup(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    first_line_lookup(&ONE_ROW, args, ctx)
}

/// What tells VLOOKUP and HLOOKUP apart in their messages
struct Orientation {
    function: &'static str,
    /// The third argument: `col_index` or `row_index`
    index: &'static str,
    /// What the table has one of: `column` or `row`
    line: &'static str,
}

const ONE_COLUMN: Orientation = Orientation {
    function: "VLOOKUP",
    index: "col_index",
    line: "column",
};

const ONE_ROW: Orientation = Orientation {
    function: "HLOOKUP",
    index: "row_index",
    line: "row",
};

/// VLOOKUP and HLOOKUP: a table column, a list or an array constant is a
/// table of one column (or row), the only one to return from, and
/// `CHOOSE({1,2}, t.key, t.other)` one of two. Excel's rules for the index (Microsoft's VLOOKUP page): a
/// fraction is cut to a whole number, below 1 is #VALUE!, past the table is
/// #REF!, both before the search. The approximate search (`range_lookup`
/// TRUE, the default) is MATCH's with match type 1, the exact one MATCH's
/// with match type 0, so VLOOKUP gives what INDEX and MATCH give.
fn first_line_lookup(
    o: &Orientation,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Value, EvalError> {
    require_args_range(o.function, args, 3, 4)?;

    let lookup_val = evaluate(&args[0], ctx)?;
    let lookup_arr = range_of(
        &args[1],
        ctx,
        &format!("{}: table_array must be an array", o.function),
    )?;
    let index = evaluate(&args[2], ctx)?
        .number_for(format_args!(
            "#VALUE!: {}: {} must be a number",
            o.function, o.index
        ))?
        .trunc();
    let range_lookup = if args.len() > 3 {
        evaluate(&args[3], ctx)?.argument_flag()?
    } else {
        true
    };

    if index.is_nan() || index < 1.0 {
        return Err(EvalError::new(format!(
            "#VALUE!: {}: {} {index} is less than 1",
            o.function, o.index
        )));
    }
    // How far apart the items are along a line and from one line to the
    // next, how many a line has, and how many lines
    let (rows, columns) = (lookup_arr.rows(), lookup_arr.columns());
    let (along, across, length, lines) = if !lookup_arr.is_table() {
        (1, 0, lookup_arr.len(), 1)
    } else if o.line == ONE_COLUMN.line {
        (columns, 1, rows, columns)
    } else {
        (1, columns, columns, rows)
    };
    let line = index.to_usize().unwrap_or(usize::MAX) - 1;
    if line >= lines && lines > 1 {
        return Err(EvalError::new(format!(
            "#REF!: {}: {} {index} is past the table's {lines} {}s",
            o.function, o.index, o.line
        )));
    }
    if line >= lines {
        return Err(EvalError::new(format!(
            "#REF!: {f}: {i} {index} is past the table, which has one {l}: \
             Forge has no two-dimensional values. To return a value from \
             another column, use XLOOKUP(value, t.key, t.other) or \
             INDEX(t.other, MATCH(value, t.key, 0))",
            f = o.function,
            i = o.index,
            l = o.line
        )));
    }

    let first: Vec<Value> = lookup_arr
        .iter()
        .step_by(along)
        .take(length)
        .cloned()
        .collect();
    let idx = if range_lookup {
        approximate_match(&lookup_val, &first, false)
    } else {
        first.iter().position(|v| exact_match(&lookup_val, v, true))
    };

    idx.map_or_else(
        || {
            Err(EvalError::new(format!(
                "#N/A: {}: value not found",
                o.function
            )))
        },
        |i| Ok(lookup_arr[i * along + line * across].clone()),
    )
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::evaluator::tests::eval;
    use crate::core::array_calculator::evaluator::{EvalContext, Value};
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};
    use std::collections::HashMap;

    #[test]
    fn test_vlookup() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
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

        // Exact match (range_lookup = FALSE)
        assert_eq!(
            eval("VLOOKUP(20, t.data, 1, FALSE())", &ctx).unwrap(),
            Value::Number(20.0)
        );
    }

    #[test]
    fn test_xlookup_exact_match() {
        let mut model = ParsedModel::new();

        let mut products = Table::new("products".to_string());
        products.add_column(Column::new(
            "product_id".to_string(),
            ColumnValue::Number(vec![101.0, 102.0, 103.0]),
        ));
        products.add_column(Column::new(
            "product_name".to_string(),
            ColumnValue::Text(vec![
                "Widget A".to_string(),
                "Widget B".to_string(),
                "Widget C".to_string(),
            ]),
        ));
        model.add_table(products);

        let mut sales = Table::new("sales".to_string());
        sales.add_column(Column::new(
            "product_id".to_string(),
            ColumnValue::Number(vec![102.0, 103.0, 101.0]),
        ));
        sales.add_row_formula(
            "product_name".to_string(),
            "=XLOOKUP(product_id, products.product_id, products.product_name)".to_string(),
        );
        model.add_table(sales);

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");
        let result_table = result.tables.get("sales").unwrap();

        let product_name = result_table.columns.get("product_name").unwrap();
        let texts = product_name.values.texts().unwrap();
        assert_eq!(texts[0], "Widget B");
        assert_eq!(texts[1], "Widget C");
        assert_eq!(texts[2], "Widget A");
    }

    /// Several values are each looked up on their own, as MATCH's are
    /// (E-LOOKUP-OF-SEVERAL-VALUES): SUM(XLOOKUP({1,2}, {1,2}, {5,6}, 7)) was
    /// 7, the fallback, as if one value no item equals were looked up, where
    /// it is 5 + 6. By hand, each value alone and then the sum; `LibreOffice`
    /// 24.2 gives VLOOKUP's and HLOOKUP's
    /// Each item is read by the argument it was given: of 1 (found: the date
    /// 2024-01-15, day 45306) and 9 (the fallback, text), N gives 45306 + 0,
    /// one is text and one a number (Excel's N, ISTEXT and XLOOKUP pages). An
    /// item in error was given neither: found, #N/A
    #[test]
    fn each_item_is_read_by_what_it_was_given() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[
            ("k", h::numbers(&[1.0, 2.0])),
            ("d", h::texts(&["2024-01-15", "2024-02-01"])),
        ]);
        let lookup = "XLOOKUP({1,9}, t.k, t.d, \"2024-01-15\")";
        for (formula, expected) in [
            (format!("SUM(N({lookup}))"), 45306.0),
            (format!("SUM(ISTEXT({lookup}) * 1)"), 1.0),
            (format!("SUM(ISNUMBER({lookup}) * 1)"), 1.0),
            (
                "SUM(ISNUMBER(XLOOKUP({1,9}, t.k, t.d)) * 1)".to_string(),
                1.0,
            ),
        ] {
            h::is_exactly_in(&formula, &ctx, expected);
        }
    }

    #[test]
    fn several_values_are_each_looked_up() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, expected) in [
            ("SUM(XLOOKUP({1,2}, {1,2}, {5,6}, 7))", 11.0),
            ("SUM(XLOOKUP({1,9}, {1,2}, {5,6}, 7))", 12.0),
            ("SUM(XLOOKUP({8,9}, {1,2}, {5,6}, 7))", 14.0),
            ("SUM(IFERROR(XLOOKUP({1,9}, {1,2}, {5,6}), 8))", 13.0),
            ("ROWS(XLOOKUP({1;2;1}, {1,2}, {5,6}))", 3.0),
            // a list of fallbacks pairs up with the values: 5 + 8
            ("SUM(XLOOKUP({1,9}, {1,2}, {5,6}, {7,8}))", 13.0),
            ("SUM(XLOOKUP({1;2} + {0,7}, {1,2}, {5,6}, {7;30}))", 48.0),
            // and one past its columns is #N/A
            ("SUM(IFERROR(XLOOKUP({7,8,9}, {1}, {5}, {1,2}), 40))", 43.0),
            ("SUM(XMATCH({2,1,2}, {1,2}))", 5.0),
            ("SUM(IFERROR(XMATCH({2,9}, {1,2}), 40))", 42.0),
            (
                "SUM(VLOOKUP({1,3}, CHOOSE({1,2}, {1;2;3}, {10;20;30}), 2, FALSE))",
                40.0,
            ),
            (
                "SUM(IFERROR(VLOOKUP({1,9}, CHOOSE({1,2}, {1;2}, {10;20}), 2, FALSE), 3))",
                13.0,
            ),
            (
                "SUM(HLOOKUP({1;3}, CHOOSE({1;2}, {1,2,3}, {10,20,30}), 2, FALSE))",
                40.0,
            ),
            // the text of each is text to N: 0, and 0
            (
                "SUM(N(XLOOKUP({1,9}, {1}, {\"2024-01-15\"}, \"2024-01-16\")))",
                0.0,
            ),
            // both found: the numbers of the return array, whatever the fallback
            ("SUM(N(XLOOKUP({1,2}, {1,2}, {5,6}, \"a\")))", 11.0),
        ] {
            h::is_exactly(formula, expected);
        }
        h::fails_with(
            "SUM(XLOOKUP({1,9}, {1,2}, {5,6}))",
            "#N/A: XLOOKUP: no match found (item 2 of 2)",
        );
    }

    /// The fallback is read only when nothing is found, so an error there is
    /// no answer to a match (E-ERROR-IN-AN-ARGUMENT): Excel's XLOOKUP page,
    /// "Where a valid match is not found, return the [`if_not_found`] text you
    /// supply", and `LibreOffice` 26.2 gives 5. It failed the formula
    #[test]
    fn the_fallback_is_read_only_when_nothing_is_found() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, expected) in [
            ("XLOOKUP(1, {1,2}, {5,6}, NA())", 5.0),
            ("XLOOKUP(2, {1,2}, {5,6}, 1/0)", 6.0),
            ("XLOOKUP(9, {1,2}, {5,6}, 7)", 7.0),
            ("IFERROR(XLOOKUP(9, {1,2}, {5,6}, 1/0), 8)", 8.0),
            // item by item: 5 is found, and 9 is the fallback's error, 8
            ("SUM(IFERROR(XLOOKUP({1,9}, {1,2}, {5,6}, NA()), 8))", 13.0),
        ] {
            h::is_exactly(formula, expected);
        }
        h::fails_with("XLOOKUP(9, {1,2}, {5,6}, NA())", "#N/A: NA()");
        h::fails_with("XLOOKUP(9, {1,2}, {5,6}, 1/0)", "Division by zero");
        h::fails_with("XLOOKUP(1, {1,2}, {5,6}, NA(), 1/0)", "Division by zero");
    }

    #[test]
    fn test_xlookup_with_if_not_found() {
        let mut model = ParsedModel::new();

        let mut products = Table::new("products".to_string());
        products.add_column(Column::new(
            "product_id".to_string(),
            ColumnValue::Number(vec![101.0, 102.0, 103.0]),
        ));
        products.add_column(Column::new(
            "product_name".to_string(),
            ColumnValue::Text(vec![
                "Widget A".to_string(),
                "Widget B".to_string(),
                "Widget C".to_string(),
            ]),
        ));
        model.add_table(products);

        let mut sales = Table::new("sales".to_string());
        sales.add_column(Column::new(
            "product_id".to_string(),
            ColumnValue::Number(vec![102.0, 999.0, 101.0]),
        ));
        sales.add_row_formula(
            "product_name".to_string(),
            "=XLOOKUP(product_id, products.product_id, products.product_name, \"Not Found\")"
                .to_string(),
        );
        model.add_table(sales);

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");
        let result_table = result.tables.get("sales").unwrap();

        let product_name = result_table.columns.get("product_name").unwrap();
        let texts = product_name.values.texts().unwrap();
        assert_eq!(texts[0], "Widget B");
        assert_eq!(texts[1], "Not Found");
        assert_eq!(texts[2], "Widget A");
    }

    /// A whole table is not a value in Forge: VLOOKUP over one is refused by
    /// name, and a column of it is the table (one column), so its third
    /// column is #REF! and its first is the value found
    #[test]
    fn test_vlookup_exact_match() {
        let calculate = |formula: &str| {
            let mut model = products_and_data();
            model
                .tables
                .get_mut("data")
                .unwrap()
                .row_formulas
                .insert("found".to_string(), formula.to_string());
            ArrayCalculator::new(model).calculate_all()
        };
        let whole_table = calculate("=VLOOKUP(search_id, products, 3, FALSE)")
            .unwrap_err()
            .to_string();
        assert!(
            whole_table.contains("Unknown variable: products"),
            "{whole_table}"
        );
        let third = calculate("=VLOOKUP(search_id, products.id, 3, FALSE)")
            .unwrap_err()
            .to_string();
        assert!(third.contains("#REF!: VLOOKUP: col_index 3"), "{third}");
        let first = calculate("=VLOOKUP(search_id, products.id, 1, FALSE)").unwrap();
        assert_eq!(
            first.tables["data"].columns["found"].values,
            ColumnValue::Number(vec![102.0])
        );
    }

    fn products_and_data() -> ParsedModel {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("products".to_string());
        lookup_table.add_column(Column::new(
            "id".to_string(),
            ColumnValue::Number(vec![101.0, 102.0, 103.0]),
        ));
        lookup_table.add_column(Column::new(
            "name".to_string(),
            ColumnValue::Text(vec![
                "Apple".to_string(),
                "Banana".to_string(),
                "Cherry".to_string(),
            ]),
        ));
        lookup_table.add_column(Column::new(
            "price".to_string(),
            ColumnValue::Number(vec![1.50, 0.75, 3.00]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "search_id".to_string(),
            ColumnValue::Number(vec![102.0]),
        ));
        model.add_table(data);
        model
    }

    #[test]
    fn test_xlookup_employee_salary() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("employees".to_string());
        lookup_table.add_column(Column::new(
            "id".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        lookup_table.add_column(Column::new(
            "salary".to_string(),
            ColumnValue::Number(vec![50000.0, 60000.0, 70000.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "emp_id".to_string(),
            ColumnValue::Number(vec![2.0]),
        ));
        data.row_formulas.insert(
            "emp_salary".to_string(),
            "=XLOOKUP(emp_id, employees.id, employees.salary, 0, 0)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let table = model.tables.get("data").unwrap();
        let col = table.columns.get("emp_salary").unwrap();
        let vals = col.values.numbers().unwrap();
        let vals = vals.as_ref();
        assert_exact!(vals[0], 60000.0);
    }

    #[test]
    fn test_xlookup_default_value() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("employees".to_string());
        lookup_table.add_column(Column::new(
            "id".to_string(),
            ColumnValue::Number(vec![1.0, 2.0]),
        ));
        lookup_table.add_column(Column::new(
            "salary".to_string(),
            ColumnValue::Number(vec![50000.0, 60000.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "emp_id".to_string(),
            ColumnValue::Number(vec![99.0]),
        ));
        data.row_formulas.insert(
            "emp_salary".to_string(),
            "=XLOOKUP(emp_id, employees.id, employees.salary, -1, 0)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let table = model.tables.get("data").unwrap();
        let col = table.columns.get("emp_salary").unwrap();
        let vals = col.values.numbers().unwrap();
        let vals = vals.as_ref();
        assert_exact!(vals[0], -1.0);
    }

    #[test]
    fn test_xlookup_not_found_fallback() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("items".to_string());
        data.add_column(Column::new(
            "code".to_string(),
            ColumnValue::Text(vec!["A1".to_string(), "B2".to_string(), "C3".to_string()]),
        ));
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
        ));
        model.add_table(data);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=XLOOKUP(\"D4\", items.code, items.value, -1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_ok(),
            "XLOOKUP not found fallback should calculate successfully"
        );
        let model_result = result.unwrap();
        let val = model_result.scalars.get("result").unwrap().value.unwrap();
        assert_exact!(val, -1.0);
    }

    #[test]
    fn test_xlookup_exact() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "keys".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=XLOOKUP(2, data.keys, data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(20.0));
    }

    #[test]
    fn test_xlookup_not_found() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "keys".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=XLOOKUP(5, data.keys, data.values, 0)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(0.0));
    }

    #[test]
    fn test_xlookup_first_edge() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "keys".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=XLOOKUP(1, data.keys, data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(10.0));
    }

    #[test]
    fn test_xlookup_last_edge() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "keys".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=XLOOKUP(3, data.keys, data.values)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(30.0));
    }

    /// The table argument of VLOOKUP, HLOOKUP and OFFSET in a row formula
    /// reads the whole column (it is evaluated with the row hidden, no
    /// longer in a copy of the context)
    #[test]
    fn test_lookups_in_a_row_formula_read_the_whole_column() {
        let mut model = ParsedModel::new();
        let mut t = Table::new("t".to_string());
        t.add_column(Column::new(
            "k".to_string(),
            ColumnValue::Number(vec![3.0, 1.0, 2.0]),
        ));
        t.add_column(Column::new(
            "v".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        for (name, formula) in [
            ("vl", "=VLOOKUP(k, t.k, 1, FALSE)"),
            ("hl", "=HLOOKUP(k, t.k, 1, FALSE)"),
            // One cell, as Excel reads it: a height of 3 is a range
            // (E-OFFSET-ONE-VALUE)
            ("off", "=OFFSET(t.v, k - 1, 0, 1, 1)"),
            ("total", "=k + SUM(t.v)"),
        ] {
            t.row_formulas.insert(name.to_string(), formula.to_string());
        }
        model.add_table(t);
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        let column = |name: &str| result.tables["t"].columns[name].values.clone();
        let numbers = |values: &[f64]| ColumnValue::Number(values.to_vec());
        assert_eq!(column("vl"), numbers(&[3.0, 1.0, 2.0]));
        assert_eq!(column("hl"), numbers(&[3.0, 1.0, 2.0]));
        assert_eq!(column("off"), numbers(&[30.0, 10.0, 20.0]));
        assert_eq!(column("total"), numbers(&[63.0, 61.0, 62.0]));
    }

    /// Wrong answers found by sweeping the statistical, lookup, math and text
    /// functions against Gnumeric and `LibreOffice` (`validation/sweep`), each pinned
    /// to what both engines give, or to Excel's documentation where they differ.
    mod sweep {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn xlookup_searches_from_the_end_when_asked() {
            assert_exact!(h::sweep_number("XLOOKUP(2, t.lu, t.pr, -1, 0, -1)"), 40.0);
            assert_exact!(h::sweep_number("XLOOKUP(2, t.lu, t.pr, -1, 0, 1)"), 20.0);
            assert_exact!(h::sweep_number("XLOOKUP(3, t.lu, t.pr, -1, 1, -1)"), 60.0);
        }
    }

    /// VLOOKUP and HLOOKUP read their table as one column (VLOOKUP) or one
    /// row (HLOOKUP), since Forge has no two-dimensional values, so the only
    /// column or row to return from is the first. Each answer here was checked
    /// in `LibreOffice` 2026-11-17 on a range of cells; Excel's documentation
    /// gives #VALUE! below 1 and #REF! past the table, where `LibreOffice`
    /// gives Err:502 for both.
    mod one_column {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn an_index_past_the_table_is_ref() {
            let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0]))]);
            for formula in [
                "VLOOKUP(2, {1;2;3}, 5, FALSE)",
                "VLOOKUP(2, t.v, 2, FALSE)",
                "VLOOKUP(2.5, t.v, 2, TRUE)",
                "HLOOKUP(2, {1,2,3}, 2, FALSE)",
                "HLOOKUP(2, t.v, 3)",
            ] {
                h::fails_in(formula, &ctx, "#REF!");
            }
        }

        /// The index is checked before the search: a value that is not there
        /// is still #REF!, not #N/A
        #[test]
        fn the_index_is_checked_before_the_search() {
            let ctx = crate::core::array_calculator::evaluator::EvalContext::new();
            h::fails_in("VLOOKUP(9, {1;2;3}, 5, FALSE)", &ctx, "#REF!");
            h::fails_in("HLOOKUP(9, {1,2,3}, 2, FALSE)", &ctx, "#REF!");
            h::fails_in("VLOOKUP(9, {1;2;3}, 0, FALSE)", &ctx, "#VALUE!");
        }

        #[test]
        fn an_index_below_one_is_value() {
            let ctx = crate::core::array_calculator::evaluator::EvalContext::new();
            for index in ["0", "-1", "0.5", "-0.5"] {
                h::fails_in(
                    &format!("VLOOKUP(2, {{1;2;3}}, {index}, FALSE)"),
                    &ctx,
                    "#VALUE!",
                );
                h::fails_in(
                    &format!("HLOOKUP(2, {{1,2,3}}, {index}, FALSE)"),
                    &ctx,
                    "#VALUE!",
                );
            }
        }

        /// A fraction is cut, and TRUE and "1" are 1, as in `LibreOffice`
        #[test]
        fn an_index_is_cut_to_a_whole_number() {
            for index in ["1", "1.9", "TRUE", "\"1\""] {
                h::is_exactly(&format!("VLOOKUP(2, {{1;2;3}}, {index}, FALSE)"), 2.0);
                h::is_exactly(&format!("HLOOKUP(2, {{1,2,3}}, {index}, FALSE)"), 2.0);
            }
        }

        /// A column given for the index gives an answer for each
        /// (E-K-AND-INDEX-OF-SEVERAL): the table of one column has the first,
        /// and the others are past it, each its item's error
        #[test]
        fn a_column_for_the_index_is_each_index() {
            let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0]))]);
            for name in ["VLOOKUP", "HLOOKUP"] {
                let each = format!("{name}(2, t.v, t.v, FALSE)");
                h::fails_in(&each, &ctx, "#REF!");
                h::is_exactly_in(&format!("SUM(IFERROR({each}, 5))"), &ctx, 12.0);
            }
        }

        /// A single number is no table to search
        #[test]
        fn a_number_for_the_table_fails() {
            let ctx = crate::core::array_calculator::evaluator::EvalContext::new();
            h::fails_in(
                "VLOOKUP(2, 2, 1)",
                &ctx,
                "VLOOKUP: table_array must be an array",
            );
            h::fails_in(
                "HLOOKUP(2, 2, 1)",
                &ctx,
                "HLOOKUP: table_array must be an array",
            );
        }

        /// The approximate search is MATCH's with match type 1: the same
        /// halving search, so on values not sorted ascending it finds what
        /// MATCH finds. `LibreOffice` gives VLOOKUP(v, range, 1, TRUE) =
        /// INDEX(range, MATCH(v, range, 1)) on every one of these.
        #[test]
        fn the_approximate_search_is_match_type_1() {
            let ctx = h::table(&[
                ("a", h::numbers(&[5.0, 1.0, 9.0, 2.0])),
                ("b", h::numbers(&[4.0, 2.0, 9.0, 2.0, 7.0, 4.0])),
                ("s", h::numbers(&[1.0, 2.0, 3.0])),
            ]);
            for column in ["a", "b", "s"] {
                for v in [0.0, 1.0, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0, 10.0] {
                    let via_match = format!("INDEX(t.{column}, MATCH({v}, t.{column}, 1))");
                    for lookup in [
                        format!("VLOOKUP({v}, t.{column}, 1, TRUE)"),
                        format!("VLOOKUP({v}, t.{column}, 1)"),
                        format!("HLOOKUP({v}, t.{column}, 1, TRUE)"),
                    ] {
                        match h::eval(&via_match, &ctx) {
                            Ok(want) => assert_eq!(h::eval(&lookup, &ctx), Ok(want), "{lookup}"),
                            Err(_) => h::fails_in(&lookup, &ctx, "#N/A"),
                        }
                    }
                }
            }
            // Where the two searches part: a search from the first finds 2,
            // the largest value at most 3; MATCH's halving search finds 1
            h::is_exactly_in("VLOOKUP(3, t.a, 1, TRUE)", &ctx, 1.0);
            // On sorted values, the largest at most the lookup value
            h::is_exactly_in("VLOOKUP(2.5, t.s, 1, TRUE)", &ctx, 2.0);
            h::fails_in("VLOOKUP(0, t.s, 1, TRUE)", &ctx, "#N/A");
        }

        /// Text takes part in the approximate search, ignoring case, as in
        /// `LibreOffice`: "b" finds "a", the last text before it
        #[test]
        fn text_is_found_approximately_and_exactly() {
            let ctx = h::table(&[("w", h::texts(&["a", "c"]))]);
            assert_eq!(h::text_in("VLOOKUP(\"b\", t.w, 1, TRUE)", &ctx), "a");
            assert_eq!(h::text_in("HLOOKUP(\"b\", t.w, 1)", &ctx), "a");
            assert_eq!(h::text_in("VLOOKUP(\"A\", t.w, 1, FALSE)", &ctx), "a");
            h::fails_in("VLOOKUP(\"b\", t.w, 1, FALSE)", &ctx, "#N/A");
        }
    }

    /// Text where a number goes, or an argument that is an error, is an error
    #[test]
    fn an_argument_that_is_no_number_fails() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0]))]);
        assert!(
            h::error_in("VLOOKUP(1, t.v, \"x\")", &ctx).contains("col_index must be a number"),
            "VLOOKUP(1, t.v, \"x\")"
        );
        assert!(
            h::error_in("HLOOKUP(1, t.v, \"x\")", &ctx).contains("row_index must be a number"),
            "HLOOKUP(1, t.v, \"x\")"
        );
    }

    /// An error in any argument is passed on, text for VLOOKUP's and
    /// HLOOKUP's index is refused, and what is looked in and returned from
    /// must be arrays of one length
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::{each_argument, fails_with};
        each_argument(
            "XLOOKUP",
            &[("2", None), ("{1, 2, 3}", None), ("{10, 20, 30}", None)],
        );
        // the fallback is read, and checked, when nothing is found
        let nothing = "XLOOKUP(9, {1, 2, 3}, {10, 20, 30}";
        fails_with(&format!("{nothing}, nope)"), "Unknown variable: nope");
        fails_with(&format!("{nothing}, 0, nope)"), "Unknown variable: nope");
        fails_with(&format!("{nothing}, 0, 0, nope)"), "Unknown variable: nope");
        for name in ["VLOOKUP", "HLOOKUP"] {
            let index = if name == "VLOOKUP" {
                "col_index"
            } else {
                "row_index"
            };
            let message = format!("#VALUE!: {name}: {index} must be a number");
            each_argument(
                name,
                &[
                    ("2", None),
                    ("{1, 2, 3}", None),
                    ("1", Some(&message)),
                    ("FALSE", None),
                ],
            );
        }
        fails_with(
            "XLOOKUP(1, 5, {1})",
            "XLOOKUP lookup_array must be an array",
        );
        fails_with(
            "XLOOKUP(1, {1}, 5)",
            "XLOOKUP return_array must be an array",
        );
        fails_with(
            "XLOOKUP(1, {1, 2}, {1})",
            "XLOOKUP: lookup_array (2) and return_array (1) must have same length",
        );
        fails_with("XLOOKUP(1, {1}, {1}, 0, 5)", "XLOOKUP");
    }

    /// A lookup across a row returns a column of the return array, so the two
    /// must agree in direction, else #VALUE!: Excel's XLOOKUP page (the
    /// `return_array` must be compatible with the `lookup_array`), and
    /// `LibreOffice` 26.2, which gives #VALUE! for both mixed pairs
    /// (E-XLOOKUP-ROW-AGAINST-COLUMN)
    #[test]
    fn a_row_against_a_column_is_a_value_error() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = EvalContext::new();
        h::fails_in(
            "XLOOKUP(4, {1,2,4,7,9}, {4;1;9;2;7}, -1, 0, 1)",
            &ctx,
            "#VALUE!",
        );
        h::fails_in(
            "XLOOKUP(4, {1;2;4;7;9}, {4,1,9,2,7}, -1, 0, 1)",
            &ctx,
            "#VALUE!",
        );
        // Both rows, both columns, and one item either way still look up
        h::is_exactly("XLOOKUP(4, {1,2,4,7,9}, {4,1,9,2,7})", 9.0);
        h::is_exactly("XLOOKUP(4, {1;2;4;7;9}, {4;1;9;2;7})", 9.0);
    }

    /// Blind cases (ADR-090) of the shapes of XLOOKUP's arrays, by a fresh
    /// agent from Excel's XLOOKUP page and the item
    #[test]
    fn blind_cases_of_the_shapes() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = EvalContext::new();
        for formula in [
            "XLOOKUP(4,{1;2;4;7;9},{4,1,9,2,7})",
            "XLOOKUP(4,{1,2,4},{4,1})",
            "XLOOKUP(4,{1,2,4},{4,1,9,2})",
            "XLOOKUP(99,{1,2,4},{1;2;4},\"none\")",
            "XLOOKUP(5,{1,2,4,7,9},{4;1;9;2;7},0,-1)",
        ] {
            h::fails_in(formula, &ctx, "#VALUE!");
        }
        h::fails_in("XLOOKUP(4, SEQUENCE(2,2), {10,20,30,40})", &ctx, "#VALUE!");
        h::is_exactly("XLOOKUP(4,{1;2;4;7;9},{4;1;9;2;7})", 9.0);
        h::is_exactly("XLOOKUP(5,{1,2,4,7,9},{4,1,9,2,7},0,1)", 2.0);
        h::is_exactly("XLOOKUP(1,{1},{5})", 5.0);
    }

    /// Arrays of different lengths are refused for their length, whatever
    /// their direction: a single item is no row and no column, and a row or
    /// a column against two-dimensional arrays is a shape mismatch (a
    /// hand count: the lengths are 1 and 2 or 3, and 2 and 3)
    /// (E-XLOOKUP-ROW-AGAINST-COLUMN)
    #[test]
    fn a_single_item_is_no_row_and_no_column() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = EvalContext::new();
        let length = "must have same length";
        h::fails_in("XLOOKUP(1,{1},{5;6})", &ctx, length);
        // One item is one row, and gives the row of several (`LibreOffice`
        // 26.2 of a cell and two: their sum)
        h::is_exactly("SUM(XLOOKUP(1,{1},{5,6}))", 11.0);
        h::fails_in("XLOOKUP(1,{1;2},{5})", &ctx, length);
        h::fails_in("XLOOKUP(1,{1,2},{5})", &ctx, length);
        h::fails_in("XLOOKUP(1,{1;2;3},{5;6})", &ctx, length);
        h::fails_in("XLOOKUP(1,{1,2,3},{5,6})", &ctx, length);
    }

    /// A table of two columns, `CHOOSE({1,2}, key, value)`, is read as one:
    /// VLOOKUP looks in its first column and returns from the second
    /// (Microsoft's VLOOKUP page: `col_index` 1 is the leftmost column, past
    /// the last is #REF!), and 20, in the second alone, is not found.
    /// HLOOKUP does so by rows: SEQUENCE(3,4) is 1 to 12 in rows of four, so
    /// 2 is over 6 and 10. MATCH, XMATCH and XLOOKUP look in one row or one
    /// column. Found by a code review: each read the table as one list
    #[test]
    fn a_table_of_two_columns_is_looked_up_as_a_table() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[
            ("a", h::numbers(&[1.0, 2.0, 3.0])),
            ("b", h::numbers(&[10.0, 20.0, 30.0])),
            ("n", h::texts(&["x", "y", "z"])),
        ]);
        for (formula, expected) in [
            ("VLOOKUP(\"y\", CHOOSE({1,2}, t.n, t.a), 2, FALSE)", 2.0),
            ("VLOOKUP(2.5, CHOOSE({1,2}, t.a, t.b), 2)", 20.0),
            ("VLOOKUP(3, CHOOSE({1,2}, t.a, t.b), 1, FALSE)", 3.0),
            ("HLOOKUP(2, SEQUENCE(3,4), 3, FALSE)", 10.0),
            ("HLOOKUP(9, SEQUENCE(3,4), 2)", 8.0),
        ] {
            h::is_exactly_in(formula, &ctx, expected);
        }
        for (formula, error) in [
            ("VLOOKUP(20, CHOOSE({1,2}, t.a, t.b), 1, FALSE)", "#N/A"),
            ("VLOOKUP(2, CHOOSE({1,2}, t.a, t.b), 3)", "#REF!: VLOOKUP: col_index 3 is past the table's 2 columns"),
            ("HLOOKUP(2, SEQUENCE(3,4), 4)", "#REF!: HLOOKUP: row_index 4 is past the table's 3 rows"),
            // One column is no table: the message says what to write instead
            ("VLOOKUP(2, t.a, 2)", "#REF!: VLOOKUP: col_index 2 is past the table, which has one column: "),
            ("MATCH(20, CHOOSE({1,2}, t.a, t.b), 0)", "#N/A: MATCH: lookup_array must be one row or one column, and has 3 rows and 2 columns"),
            ("XMATCH(20, CHOOSE({1,2}, t.a, t.b))", "#VALUE!: XMATCH: lookup_array must be"),
            ("XLOOKUP(20, CHOOSE({1,2}, t.a, t.b), t.a)", "#VALUE!: XLOOKUP: lookup_array must be"),
        ] {
            h::fails_in(formula, &ctx, error);
        }
    }

    /// Blind cases (ADR-090), as an agent that had not seen the code wrote
    /// them: figures by hand from Microsoft's VLOOKUP, HLOOKUP, MATCH, XMATCH,
    /// XLOOKUP and SEQUENCE pages. `LibreOffice` 24.2 gave 28 of them with the
    /// tables as constants; it has no XMATCH, and did not match `ban*`
    #[test]
    fn blind_cases_of_a_lookup_over_a_table() {
        for (formula, expected) in [
            ("VLOOKUP(1,SEQUENCE(4,3),1,FALSE)", 1.0),
            ("VLOOKUP(10,SEQUENCE(4,3),3,FALSE)", 12.0),
            ("IFERROR(VLOOKUP(4,SEQUENCE(4,3),4,FALSE),-1)", -1.0),
            ("IFERROR(VLOOKUP(4,SEQUENCE(4,3),0,FALSE),-1)", -1.0),
            ("IFERROR(VLOOKUP(4,SEQUENCE(4,3),-1,FALSE),-1)", -1.0),
            ("VLOOKUP(4,SEQUENCE(4,3),2.9,FALSE)", 5.0),
            ("--ISNA(VLOOKUP(5,SEQUENCE(4,3),2,FALSE))", 1.0),
            ("VLOOKUP(5,SEQUENCE(4,3),2)", 5.0),
            ("--ISNA(VLOOKUP(0,SEQUENCE(4,3),2,TRUE))", 1.0),
            ("VLOOKUP(100,SEQUENCE(4,3),3,TRUE)", 12.0),
            ("VLOOKUP(40,SEQUENCE(4,3)*10,3,FALSE)", 60.0),
            (
                r#"VLOOKUP("Y",CHOOSE({1,2},{"x";"y";"z"},{10;20;30}),2,FALSE)"#,
                20.0,
            ),
            (
                r#"VLOOKUP("ban*",CHOOSE({1,2},{"apple";"banana";"cherry"},{1;2;3}),2,FALSE)"#,
                2.0,
            ),
            (
                r#"VLOOKUP("a",CHOOSE({1,2},{"a";"b";"a"},{7;8;9}),2,FALSE)"#,
                7.0,
            ),
            (
                "VLOOKUP(2,CHOOSE({1,2,3},{1;2;3},{10;20;30},{100;200;300}),3,FALSE)",
                200.0,
            ),
            ("HLOOKUP(2,SEQUENCE(3,4),3,FALSE)", 10.0),
            ("HLOOKUP(4,SEQUENCE(3,4),1,FALSE)", 4.0),
            ("IFERROR(HLOOKUP(2,SEQUENCE(3,4),4,FALSE),-1)", -1.0),
            ("IFERROR(HLOOKUP(2,SEQUENCE(3,4),0.9,FALSE),-1)", -1.0),
            ("HLOOKUP(3.5,SEQUENCE(3,4),2)", 7.0),
            ("--ISNA(HLOOKUP(5,SEQUENCE(3,4),2,FALSE))", 1.0),
            ("HLOOKUP(99,SEQUENCE(3,4),2.9,TRUE)", 8.0),
            ("IFERROR(HLOOKUP(0.5,SEQUENCE(3,4),2),-1)", -1.0),
            ("HLOOKUP(10,CHOOSE({1,2},{1;2},{10;20}),2,FALSE)", 20.0),
            ("IFERROR(MATCH(4,SEQUENCE(4,3),0),-1)", -1.0),
            ("IFERROR(XMATCH(4,SEQUENCE(4,3)),-1)", -1.0),
            ("IFERROR(XLOOKUP(4,SEQUENCE(4,3),SEQUENCE(4,3)),-1)", -1.0),
            ("MATCH(3,SEQUENCE(1,4),0)", 3.0),
            ("MATCH(7,SEQUENCE(4,1)*2,1)", 3.0),
            ("XMATCH(3,SEQUENCE(4,1))", 3.0),
        ] {
            crate::core::array_calculator::evaluator::tests::is_exactly(formula, expected);
        }
    }

    mod one_cell_and_tables {
        //! A lookup's range of one cell, and `XLOOKUP` over a table of several
        //! columns (E-LOOKUP-IN-A-SINGLE-VALUE), each figure from
        //! `LibreOffice` 26.2 unless a derivation is given.

        use crate::core::array_calculator::evaluator::{tests as h, EvalContext, Value};

        fn ctx() -> EvalContext {
            let numbers = |n: [f64; 3]| n.map(Value::Number).to_vec();
            let mut ctx = h::table(&[
                ("a", numbers([1.0, 2.0, 3.0])),
                ("b", numbers([10.0, 20.0, 30.0])),
                ("c", numbers([100.0, 200.0, 300.0])),
            ]);
            ctx.scalars.insert("s.y".to_string(), Value::Number(7.0));
            ctx.scalars.insert("s.z".to_string(), Value::Number(8.0));
            ctx
        }

        #[test]
        fn a_cell_is_a_range_of_one() {
            for (formula, expected) in [
                ("MATCH(7, s.y, 0)", 1.0),
                ("XMATCH(7, s.y)", 1.0),
                ("VLOOKUP(7, s.y, 1, FALSE)", 7.0),
                ("HLOOKUP(7, s.y, 1, FALSE)", 7.0),
                ("XLOOKUP(7, s.y, s.z)", 8.0),
                // A cell INDEX gives is a reference too
                ("MATCH(20, INDEX(t.b, 2), 0)", 1.0),
            ] {
                h::is_exactly_in(formula, &ctx(), expected);
            }
        }

        /// A typed or worked-out number is no range: `LibreOffice` refuses
        /// each of these (Err:504)
        #[test]
        fn a_number_that_is_no_cell_is_refused() {
            for (formula, why) in [
                ("MATCH(7, 7, 0)", "MATCH requires an array"),
                ("MATCH(7, s.y + 0, 0)", "MATCH requires an array"),
                ("XMATCH(7, 7)", "XMATCH requires an array"),
                ("VLOOKUP(7, 7, 1, FALSE)", "table_array must be an array"),
                ("HLOOKUP(7, 7, 1, FALSE)", "table_array must be an array"),
                ("XLOOKUP(7, 7, s.z)", "lookup_array must be an array"),
                ("XLOOKUP(7, s.y, 8)", "return_array must be an array"),
            ] {
                let err = h::eval(formula, &ctx()).unwrap_err();
                assert!(err.message.contains(why), "{formula}: {}", err.message);
                assert!(err.refused, "{formula}");
            }
        }

        #[test]
        fn xlookup_gives_the_row_or_the_column_of_a_table() {
            let table = "CHOOSE({1,2}, t.b, t.c)";
            let across = "CHOOSE({1;2}, {10,20,30}, {100,200,300})";
            for (formula, expected) in [
                (
                    "SUM(XLOOKUP(2, t.a, CHOOSE({1,2}, t.a, t.b)))".to_string(),
                    22.0,
                ),
                (format!("SUM(XLOOKUP(2, t.a, {table}))"), 220.0),
                (format!("ROWS(XLOOKUP(2, t.a, {table}))"), 1.0),
                (format!("COLUMNS(XLOOKUP(2, t.a, {table}))"), 2.0),
                (format!("SUM(XLOOKUP(9, t.a, {table}, s.z))"), 8.0),
                // Across, the column under 3: 30 + 300
                (format!("SUM(XLOOKUP(3, {{1,2,3}}, {across}))"), 330.0),
                (format!("ROWS(XLOOKUP(3, {{1,2,3}}, {across}))"), 2.0),
                // One cell is one row, and gives the row beside it
                ("SUM(XLOOKUP(7, s.y, {10,100}))".to_string(), 110.0),
            ] {
                h::is_exactly_in(&formula, &ctx(), expected);
            }
        }

        #[test]
        fn a_table_that_does_not_pair_up_is_no_answer() {
            let table = "CHOOSE({1,2}, t.b, t.c)";
            let across = "CHOOSE({1;2}, {10,20,30}, {100,200,300})";
            for formula in [
                format!("SUM(XLOOKUP(2, t.a, {across}))"),
                format!("SUM(XLOOKUP(2, {{1,2,3}}, {table}))"),
                format!("SUM(XLOOKUP(7, s.y, {table}))"),
                "SUM(XLOOKUP(7, s.y, t.b))".to_string(),
                "XLOOKUP(2, t.a, s.z)".to_string(),
            ] {
                let err = h::eval(&formula, &ctx()).unwrap_err();
                assert!(
                    err.message.contains("#VALUE!"),
                    "{formula}: {}",
                    err.message
                );
            }
            // Several values looked up in a table of several columns: not
            // worked, and said so
            let several = format!("SUM(XLOOKUP({{1;3}}, t.a, {table}))");
            let err = h::eval(&several, &ctx()).unwrap_err();
            assert!(err.refused && err.message.contains("one value at a time"));
        }

        /// The `if_not_found` XLOOKUP gives is the value typed there, not a
        /// cell (`LibreOffice` 26.2: Err:504 for the MATCH, and the figures)
        #[test]
        fn a_fallback_given_is_as_it_was_typed() {
            let refused = h::eval("MATCH(7, XLOOKUP(99, t.a, t.b, 7), 0)", &ctx());
            assert!(refused.unwrap_err().refused);
            for (formula, expected) in [
                ("MATCH(7, XLOOKUP(99, t.a, t.b, s.y), 0)", 1.0),
                ("MATCH(20, XLOOKUP(2, t.a, t.b, 7), 0)", 1.0),
                ("SUM(XLOOKUP(99, t.a, t.b, TRUE))", 1.0),
                ("IF(ISREF(XLOOKUP(99, t.a, t.b, 7)), 1, 0)", 0.0),
                ("IF(ISREF(XLOOKUP(1, t.a, t.b, 7)), 1, 0)", 1.0),
            ] {
                h::is_exactly_in(formula, &ctx(), expected);
            }
        }

        /// A condition is drawn once: the cell gives 1 and the typed 8 is
        /// refused, where a second draw could take the 8 for a cell (#N/A)
        #[test]
        fn a_volatile_choice_of_the_range_is_drawn_once() {
            let mut found = 0;
            for _ in 0..200 {
                match h::eval("MATCH(7, IF(RAND() > 0.5, s.y, 8), 0)", &ctx()) {
                    Ok(place) => {
                        assert_eq!(place, Value::Number(1.0));
                        found += 1;
                    },
                    Err(e) => assert!(e.refused, "{}", e.message),
                }
            }
            assert!(found > 0 && found < 200, "{found}");
        }

        /// What a blind case gives
        enum Gives {
            Number(f64),
            Text(&'static str),
            Error(&'static str),
        }
        use Gives::{Error, Number, Text};

        /// The blind cases of ADR-090, as a fresh agent wrote them from the
        /// item and Excel's pages, each run in `LibreOffice` 26.2.7 (or, for
        /// #REF!, #VALUE! and "7", from Excel's pages and Gnumeric 1.12.56,
        /// where `LibreOffice` has other codes). Four of them wrote a table laid
        /// across as TRANSPOSE, which Forge does not have: it is the same table,
        /// as `CHOOSE({1;2}, ...)` of rows. An `if_not_found` they left empty is
        /// written `NA()`, what it stands for: Forge takes no empty argument yet.
        fn blind(cases: &[(&str, Gives)]) {
            let mut ctx = ctx();
            for (name, value) in [("s.w", Value::Text("pear".into())), ("s.e", Value::Null)] {
                ctx.scalars.insert(name.to_string(), value);
            }
            let names = ["apple", "pear", "fig"].map(|n| Value::Text(n.into()));
            ctx.tables
                .get_mut("t")
                .unwrap()
                .insert("n".to_string(), names.to_vec().into());
            for (formula, gives) in cases {
                match gives {
                    Number(expected) => h::is_exactly_in(formula, &ctx, *expected),
                    Text(expected) => assert_eq!(
                        h::eval(formula, &ctx).unwrap(),
                        Value::Text(expected.to_string()),
                        "{formula}"
                    ),
                    Error(code) => {
                        let err = h::eval(formula, &ctx).unwrap_err();
                        assert!(err.message.contains(code), "{formula}: {}", err.message);
                    },
                }
            }
        }

        #[test]
        fn blind_cases_of_a_search_in_one_cell() {
            blind(&[
                ("MATCH(7, s.y, 0)", Number(1.0)),
                ("MATCH(8, s.y, 0)", Error("#N/A")),
                ("MATCH(8, s.y, 1)", Number(1.0)),
                ("MATCH(6, s.y, 1)", Error("#N/A")),
                ("MATCH(6, s.y, -1)", Number(1.0)),
                ("MATCH(8, s.y, -1)", Error("#N/A")),
                ("MATCH(\"PEAR\", s.w, 0)", Number(1.0)),
                ("MATCH(\"p?a*\", s.w, 0)", Number(1.0)),
                ("MATCH(0, s.e, 0)", Error("#N/A")),
                ("MATCH(\"7\", s.y, 0)", Error("#N/A")),
                ("XMATCH(7, s.y)", Number(1.0)),
                ("XMATCH(8, s.y)", Error("#N/A")),
                ("XMATCH(8, s.y, -1)", Number(1.0)),
                ("XMATCH(6, s.y, -1)", Error("#N/A")),
                ("XMATCH(6, s.y, 1)", Number(1.0)),
                ("XMATCH(8, s.y, 1)", Error("#N/A")),
                ("XMATCH(\"p*\", s.w, 2)", Number(1.0)),
                ("XMATCH(\"p*\", s.w, 0)", Error("#N/A")),
                ("XMATCH(7, s.y, 0, -1)", Number(1.0)),
                ("XMATCH(7, s.y, 0, 2)", Number(1.0)),
                ("XMATCH(7, s.e)", Error("#N/A")),
                ("VLOOKUP(7, s.y, 1, FALSE)", Number(7.0)),
                ("VLOOKUP(7, s.y, 2, FALSE)", Error("#REF!")),
                ("VLOOKUP(8, s.y, 1, FALSE)", Error("#N/A")),
                ("VLOOKUP(8, s.y, 1, TRUE)", Number(7.0)),
                ("VLOOKUP(6, s.y, 1, TRUE)", Error("#N/A")),
                ("VLOOKUP(7, s.y, 0, FALSE)", Error("#VALUE!")),
                ("VLOOKUP(\"Pear\", s.w, 1, FALSE)", Text("pear")),
                ("HLOOKUP(7, s.y, 1, FALSE)", Number(7.0)),
                ("HLOOKUP(7, s.y, 2, FALSE)", Error("#REF!")),
                ("HLOOKUP(9, s.y, 1)", Number(7.0)),
            ]);
        }

        #[test]
        fn blind_cases_of_xlookup_in_one_cell() {
            blind(&[
                ("XLOOKUP(7, s.y, s.z)", Number(8.0)),
                ("XLOOKUP(9, s.y, s.z)", Error("#N/A")),
                ("XLOOKUP(9, s.y, s.z, \"none\")", Text("none")),
                ("XLOOKUP(8, s.y, s.z, NA(), -1)", Number(8.0)),
                ("XLOOKUP(6, s.y, s.z, NA(), 1)", Number(8.0)),
                ("XLOOKUP(\"P?AR\", s.w, s.z, NA(), 2)", Number(8.0)),
                ("XLOOKUP(7, s.e, s.z)", Error("#N/A")),
                ("XLOOKUP(7, s.y, t.a)", Error("#VALUE!")),
                ("XLOOKUP(2, t.a, s.z)", Error("#VALUE!")),
                (
                    "SUM(XLOOKUP(7, s.y, CHOOSE({1,2}, s.z, s.y)))",
                    Number(15.0),
                ),
                (
                    "SUM(XLOOKUP(7, s.y, CHOOSE({1,2}, s.z, s.y), \"none\"))",
                    Number(15.0),
                ),
                (
                    "SUM(XLOOKUP(7, s.y, CHOOSE({1;2}, s.z, s.y)))",
                    Error("#VALUE!"),
                ),
                // An empty cell returned reads as 0 (`LibreOffice`)
                ("XLOOKUP(7, s.y, s.e) + 0", Number(0.0)),
            ]);
        }

        #[test]
        fn blind_cases_of_a_table_returned() {
            blind(&[
                (
                    "SUM(XLOOKUP(2, t.a, CHOOSE({1,2}, t.b, t.c)))",
                    Number(220.0),
                ),
                (
                    "SUM(XLOOKUP(1, t.a, CHOOSE({1,2}, t.b, t.c)))",
                    Number(110.0),
                ),
                (
                    "SUM(XLOOKUP(3, t.a, CHOOSE({1,2}, t.b, t.c)))",
                    Number(330.0),
                ),
                (
                    "INDEX(XLOOKUP(2, t.a, CHOOSE({1,2}, t.b, t.c)), 2)",
                    Number(200.0),
                ),
                (
                    "COUNT(XLOOKUP(2, t.a, CHOOSE({1,2,3}, t.a, t.b, t.c)))",
                    Number(3.0),
                ),
                (
                    "TEXTJOIN(\"|\", TRUE, XLOOKUP(\"FIG\", t.n, CHOOSE({1,2}, t.n, t.b)))",
                    Text("fig|30"),
                ),
                (
                    "XLOOKUP(9, t.a, CHOOSE({1,2}, t.b, t.c), \"none\")",
                    Text("none"),
                ),
                (
                    "SUM(XLOOKUP(9, t.a, CHOOSE({1,2}, t.b, t.c)))",
                    Error("#N/A"),
                ),
                (
                    "SUM(XLOOKUP(2, t.a, CHOOSE({1,2}, t.b, t.c), \"none\"))",
                    Number(220.0),
                ),
                (
                    "SUM(XLOOKUP(2.5, t.a, CHOOSE({1,2}, t.b, t.c), NA(), -1))",
                    Number(220.0),
                ),
                (
                    "SUM(XLOOKUP(2.5, t.a, CHOOSE({1,2}, t.b, t.c), NA(), 1))",
                    Number(330.0),
                ),
                (
                    "SUM(XLOOKUP(\"*\", t.n, CHOOSE({1,2}, t.b, t.c), NA(), 2, -1))",
                    Number(330.0),
                ),
                (
                    "SUM(XLOOKUP(2, t.a, CHOOSE({1,2}, t.b, t.c), NA(), 0, 2))",
                    Number(220.0),
                ),
                (
                    "SUM(XLOOKUP(2, {1,2,3}, CHOOSE({1;2}, {10,20,30}, {100,200,300})))",
                    Number(220.0),
                ),
                (
                    "INDEX(XLOOKUP(3, {1,2,3}, CHOOSE({1;2}, {10,20,30}, {100,200,300})), 2)",
                    Number(300.0),
                ),
                (
                    "SUM(XLOOKUP(2, t.a, CHOOSE({1;2}, {10,20,30}, {100,200,300})))",
                    Error("#VALUE!"),
                ),
            ]);
        }
    }
}
