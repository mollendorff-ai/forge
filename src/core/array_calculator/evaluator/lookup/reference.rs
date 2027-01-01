//! Reference function implementations: INDIRECT, ADDRESS, ROW, COLUMN, ROWS, COLUMNS (OFFSET is in `offset`)
//!
//! Functions

use super::super::typed::is_typed;
use super::offset::{is_place_call, place_of_column, refer, Referred};
use crate::core::array_calculator::evaluator::{
    evaluate, require_args, require_args_range, EvalContext, EvalError, Expr, Grid, Value,
};
use crate::core::array_calculator::evaluator::{evaluate_without_row, number_or};
use crate::core::array_calculator::parser::Reference;
use crate::core::precision;
use num_traits::ToPrimitive;

/// Evaluate INDIRECT function
/// `INDIRECT(ref_text`, [a1])
/// Returns the reference specified by a text string
pub fn eval_indirect(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    match indirect(args, ctx)? {
        Referred::Place(place) => place.cells(ctx),
        Referred::Value(value) => Ok(value),
    }
}

/// What INDIRECT's text names: a scalar's value, or the place of a table's
/// column, `table.column` split at the first dot
pub fn indirect(args: &[Expr], ctx: &EvalContext) -> Result<Referred, EvalError> {
    require_args("INDIRECT", args, 1)?;
    let ref_str = evaluate(&args[0], ctx)?.as_text();
    if let Some(val) = ctx.get_scalar(&ref_str) {
        return Ok(Referred::Value(val.clone()));
    }
    let column = ref_str
        .split_once('.')
        .and_then(|(table, column)| Some((table, column, ctx.tables.get(table)?.get(column)?)));
    if let Some((table, column, values)) = column {
        return Ok(Referred::Place(place_of_column(table, column, values, ctx)));
    }
    // A formula column or scalar the context does not hold yet is
    // calculated after this formula
    if ctx.formula_names.contains(ref_str.as_str()) {
        return Err(EvalError::refusal(format!(
            "INDIRECT: {ref_str} is a formula not calculated before this formula: Forge \
             orders formulas by the names they read, and a text built here is not one. Name \
             it in the formula too, such as + 0 * COUNT({ref_str})"
        )));
    }
    let message = format!("INDIRECT: cannot resolve '{ref_str}'");
    Err(if names_a_cell(&ref_str) {
        EvalError::refusal(message)
    } else {
        EvalError::new(message)
    })
}

/// Whether `text` is a cell or a range of a sheet (`C1`, `Sheet1!$A$1:$B$2`,
/// `A:A`, `1:1`), which Excel reads and Forge has none of
fn names_a_cell(text: &str) -> bool {
    let place = text.rsplit_once('!').map_or(text, |(_, place)| place);
    match place.split_once(':') {
        Some((from, to)) => {
            let from = cell_parts(from);
            from != (false, false) && from == cell_parts(to)
        },
        None => cell_parts(place) == (true, true),
    }
}

/// Whether `cell` has a column, A to XFD, and a row, 1 to 1,048,576, each
/// after a `$` or none: neither when it is no such text
fn cell_parts(cell: &str) -> (bool, bool) {
    let cell = cell.strip_prefix('$').unwrap_or(cell);
    let after = cell.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let column = cell[..cell.len() - after.len()].to_ascii_uppercase();
    // `$1` is a row, whose `$` is gone already
    let row = after
        .strip_prefix('$')
        .filter(|_| !column.is_empty())
        .unwrap_or(after);
    let a_column = (1..=3).contains(&column.len()) && (column.len() < 3 || *column <= *"XFD");
    let a_row = row.bytes().all(|b| b.is_ascii_digit())
        && row
            .parse::<u32>()
            .is_ok_and(|row| (1..=1_048_576).contains(&row));
    if (a_column || column.is_empty()) && (a_row || after.is_empty()) {
        (a_column, a_row)
    } else {
        (false, false)
    }
}

/// Evaluate ADDRESS function
/// `ADDRESS(row_num`, `column_num`, [`abs_num`], [a1], [`sheet_text`])
/// Returns a cell reference as a text string
pub fn eval_address(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("ADDRESS", args, 2, 5)?;
    let row_num = evaluate(&args[0], ctx)?.number_for("ADDRESS: row must be a number")?;
    let col_num = evaluate(&args[1], ctx)?.number_for("ADDRESS: column must be a number")?;
    let abs_num = if args.len() > 2 {
        number_or(&args[2], ctx, 1.0)?
    } else {
        1.0
    };
    let a1_style = if args.len() > 3 {
        evaluate(&args[3], ctx)?.argument_flag()?
    } else {
        true
    };

    // Excel: #VALUE! outside the sheet, or for an abs_num other than 1 to 4,
    // each cut to a whole number first
    let Some(row_num) = row_num.to_u32().filter(|r| (1..=1_048_576).contains(r)) else {
        return Err(EvalError::new("#VALUE!: ADDRESS: row out of range"));
    };
    let Some(col_num) = col_num.to_usize().filter(|c| (1..=16384).contains(c)) else {
        return Err(EvalError::new("ADDRESS: column out of range"));
    };
    let Some(abs_num) = abs_num.to_u8().filter(|a| (1..=4).contains(a)) else {
        return Err(EvalError::new("#VALUE!: ADDRESS: abs_num must be 1 to 4"));
    };

    // Convert column number to letter(s)
    let col_letter = col_to_letter(col_num);

    // abs_num: 1=absolute, 2=absolute row/relative col, 3=relative row/absolute col, 4=relative
    let address = if a1_style {
        match abs_num {
            2 => format!("{col_letter}${row_num}"),
            3 => format!("${col_letter}{row_num}"),
            4 => format!("{col_letter}{row_num}"),
            _ => format!("${col_letter}${row_num}"), // 1 and default: absolute
        }
    } else {
        // R1C1 style: brackets mark the relative part
        match abs_num {
            2 => format!("R{row_num}C[{col_num}]"),
            3 => format!("R[{row_num}]C{col_num}"),
            4 => format!("R[{row_num}]C[{col_num}]"),
            _ => format!("R{row_num}C{col_num}"),
        }
    };
    // sheet_text: `Sheet1!$A$1`, quoted when the name needs it (`'My Sheet'!`)
    if args.len() > 4 {
        let sheet = evaluate(&args[4], ctx)?.as_text();
        let plain = sheet
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            && !sheet.starts_with(|c: char| c.is_ascii_digit());
        let prefix = if plain {
            sheet
        } else {
            format!("'{}'", sheet.replace('\'', "''"))
        };
        return Ok(Value::Text(format!("{prefix}!{address}")));
    }
    Ok(Value::Text(address))
}

/// Evaluate ROW function
/// ROW([reference])
///
/// A row's number as `ROW()` counts it: a table's first row is 1 (the
/// export writes it as the sheet's row less the header). `ROW()` is the
/// formula's own row. `ROW(column)` is the row the column is read at in a
/// row formula, and every row's number, 1 to the column's length, where the
/// column is read whole (a scalar formula, or inside `SUM`), as Excel's
/// `ROW(A2:A4)` is `{2; 3; 4}`. Anything but a table column has no row:
/// `#VALUE!` for a value, as in Excel, and a refusal for a scalar, whose cell
/// has a row there.
///
/// # Errors
///
/// Returns `EvalError` if the reference is not a table column, or cannot be
/// read.
pub fn eval_row(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("ROW", args, 0, 1)?;
    let Some(reference) = args.first() else {
        return Ok(Value::Number(precision::count(ctx.row_number())));
    };
    if is_place_call(reference) {
        let Referred::Place(place) = refer(reference, ctx)? else {
            return Err(not_a_column("ROW", reference, ctx));
        };
        return Ok(numbers(place.rows(), true));
    }
    if !matches!(reference, Expr::Reference(_)) {
        return Err(not_a_column("ROW", reference, ctx));
    }
    let Value::Array(column) = evaluate_without_row(reference, ctx)? else {
        return Err(not_a_column("ROW", reference, ctx));
    };
    if let Some(row) = ctx.row() {
        // Read as the row formula reads it, so a shorter table is refused
        evaluate(reference, ctx)?;
        return Ok(Value::Number(precision::count(row + 1)));
    }
    Ok(Value::Array(
        (1..=column.len())
            .map(|row| Value::Number(precision::count(row)))
            .collect::<Vec<_>>()
            .into(),
    ))
}

/// Evaluate COLUMN function
/// COLUMN([reference])
///
/// A column's number as `forge export` lays its table out: the table's
/// columns in model order, the first being 1 (column A). `COLUMN()` is the
/// row formula's own column; `COLUMN(column)` that column's, `t.b` or a bare
/// name of the formula's table. A scalar has no column, as `ROW` of one has
/// no row: refused.
///
/// # Errors
///
/// Returns `EvalError` outside a row formula without a reference, for a
/// reference that is not a table column, or one that cannot be read.
pub fn eval_column(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("COLUMN", args, 0, 1)?;
    let number = match args.first() {
        None => ctx.formula_column.ok_or_else(|| {
            EvalError::new(
                "#VALUE!: COLUMN() is the column of a table's row formula: a scalar has no column",
            )
        })?,
        // A table column, or the cells OFFSET, INDEX or INDIRECT give: what
        // is not one, a name LET binds among them, has no column
        Some(reference) => {
            let Referred::Place(place) = refer(reference, ctx)? else {
                return Err(not_a_column("COLUMN", reference, ctx));
            };
            // The columns across, a row (Excel's COLUMN page)
            return Ok(numbers(
                place
                    .columns()
                    .ok_or_else(|| not_a_column("COLUMN", reference, ctx))?,
                false,
            ));
        },
    };
    Ok(Value::Number(precision::count(number)))
}

/// Numbers as ROW and COLUMN give them: one, or a list of them, a column of
/// rows or a row of columns
fn numbers(numbers: Vec<usize>, column: bool) -> Value {
    match numbers.as_slice() {
        [one] => Value::Number(precision::count(*one)),
        _ => Value::Array(Grid::constant(
            numbers
                .into_iter()
                .map(|number| Value::Number(precision::count(number)))
                .collect(),
            column,
        )),
    }
}

/// The error of ROW or COLUMN given `reference`, which is not a table column:
/// a refusal for a cell, which has a row and a column in Excel, and #VALUE!
/// for a value, which is no reference
fn not_a_column(function: &str, reference: &Expr, ctx: &EvalContext) -> EvalError {
    let message =
        format!("#VALUE!: {function} needs a table column: only a column has rows and a number");
    if is_typed(reference, ctx) {
        EvalError::new(message)
    } else {
        EvalError::refusal(message)
    }
}

/// Evaluate ROWS function
/// ROWS(array)
/// Returns the number of rows in a reference or array: a block OFFSET gives
/// has its height, even one Forge cannot read as a value
pub fn eval_rows(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("ROWS", args, 1)?;
    Ok(Value::Number(precision::count(
        match shape_of(&args[0], ctx)? {
            Referred::Place(place) => place.height(),
            Referred::Value(Value::Array(arr)) => arr.rows(),
            Referred::Value(_) => 1,
        },
    )))
}

/// Evaluate COLUMNS function
/// COLUMNS(array)
/// Returns the number of columns in a reference or array: a table's, or a
/// block's that OFFSET gives
pub fn eval_columns(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("COLUMNS", args, 1)?;
    // Check if the argument is a table reference (bare table name)
    if let Expr::Reference(Reference::Scalar(name)) = &args[0] {
        // Check if this name exists in tables
        if let Some(table) = ctx.tables.get(name) {
            return Ok(Value::Number(precision::count(table.len())));
        }
    }
    // Work the argument out: its error, refusal or unknown function is the
    // answer. An array has its columns (E-ROW-AND-COLUMN-SHAPE), and any
    // other value is one.
    Ok(Value::Number(precision::count(
        match shape_of(&args[0], ctx)? {
            Referred::Place(place) => place.width(),
            Referred::Value(Value::Array(arr)) => arr.columns(),
            Referred::Value(_) => 1,
        },
    )))
}

/// What ROWS and COLUMNS count: the place OFFSET, INDEX or INDIRECT gives,
/// or any other argument's value
fn shape_of(arg: &Expr, ctx: &EvalContext) -> Result<Referred, EvalError> {
    if is_place_call(arg) {
        return refer(arg, ctx);
    }
    // An array's items in error are counted as items (ADR-093)
    Ok(Referred::Value(super::super::error_item::holding(
        arg, ctx,
    )?))
}

/// Convert column number (1-based) to Excel-style letter(s)
pub fn col_to_letter(col: usize) -> String {
    const LETTERS: &[u8; 26] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut result = String::new();
    let mut n = col;
    while n > 0 {
        n -= 1;
        result.insert(0, char::from(LETTERS[n % 26]));
        n /= 26;
    }
    result
}

#[cfg(test)]
mod tests {
    // E-ROW-AND-COLUMN-SHAPE: a row constant is one row of three: ROWS 1
    // and COLUMNS 3 in Excel, LibreOffice and Gnumeric (the item; by hand,
    // `,` separates the columns of a row). A column is three rows of one.
    #[test]
    fn rows_and_columns_tell_a_row_from_a_column() {
        use crate::core::array_calculator::evaluator::tests::is_exactly;
        is_exactly("ROWS({1,2,3})", 1.0);
        is_exactly("COLUMNS({1,2,3})", 3.0);
        is_exactly("ROWS({1;2;3})", 3.0);
        is_exactly("COLUMNS({1;2;3})", 1.0);
    }

    use super::*;
    use crate::core::array_calculator::evaluator::tests::eval;
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};
    use std::collections::HashMap;

    #[test]
    fn test_address() {
        let ctx = EvalContext::new();
        // Default is absolute A1 style
        assert_eq!(
            eval("ADDRESS(1, 1)", &ctx).unwrap(),
            Value::Text("$A$1".to_string())
        );
        // Column 27 = AA
        assert_eq!(
            eval("ADDRESS(1, 27)", &ctx).unwrap(),
            Value::Text("$AA$1".to_string())
        );
        // Relative style (abs_num = 4)
        assert_eq!(
            eval("ADDRESS(1, 1, 4)", &ctx).unwrap(),
            Value::Text("A1".to_string())
        );
    }

    #[test]
    fn test_row_column() {
        let ctx = EvalContext::new();
        assert_eq!(eval("ROW()", &ctx).unwrap(), Value::Number(1.0));
    }

    #[test]
    fn test_rows() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "col".to_string(),
            vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
                Value::Number(4.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(eval("ROWS(t.col)", &ctx).unwrap(), Value::Number(4.0));
    }

    #[test]
    fn test_columns() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert("col".to_string(), vec![Value::Number(1.0)]);
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(eval("COLUMNS(t.col)", &ctx).unwrap(), Value::Number(1.0));
    }

    #[test]
    fn test_col_to_letter() {
        assert_eq!(col_to_letter(1), "A");
        assert_eq!(col_to_letter(26), "Z");
        assert_eq!(col_to_letter(27), "AA");
        assert_eq!(col_to_letter(52), "AZ");
        assert_eq!(col_to_letter(53), "BA");
    }

    #[test]
    fn test_offset() {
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

        assert_eq!(
            eval("OFFSET(t.col, 1, 0, 1, 1)", &ctx).unwrap(),
            Value::Number(20.0)
        );
    }

    #[test]
    fn test_indirect_function() {
        let mut model = ParsedModel::new();

        let mut sales = Table::new("sales".to_string());
        sales.add_column(Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0, 400.0, 500.0]),
        ));
        model.add_table(sales);

        model.add_scalar(
            "inputs.rate".to_string(),
            Variable::new("inputs.rate".to_string(), Some(0.1), None),
        );

        model.add_scalar(
            "sum_indirect".to_string(),
            Variable::new(
                "sum_indirect".to_string(),
                None,
                Some("=SUM(INDIRECT(\"sales.revenue\"))".to_string()),
            ),
        );

        model.add_scalar(
            "rate_indirect".to_string(),
            Variable::new(
                "rate_indirect".to_string(),
                None,
                Some("=INDIRECT(\"inputs.rate\") * 100".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let sum = result.scalars.get("sum_indirect").unwrap().value.unwrap();
        assert!(
            (sum - 1500.0).abs() < 0.001,
            "INDIRECT column SUM should return 1500, got {sum}"
        );

        let rate = result.scalars.get("rate_indirect").unwrap().value.unwrap();
        assert!(
            (rate - 10.0).abs() < 0.001,
            "INDIRECT scalar should return 10, got {rate}"
        );
    }

    #[test]
    fn test_indirect_function_v2() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "indirect_val".to_string(),
            Variable::new(
                "indirect_val".to_string(),
                None,
                Some("=SUM(INDIRECT(\"data.values\"))".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_ok(),
            "INDIRECT function should calculate successfully"
        );
        let model_result = result.unwrap();
        let val = model_result
            .scalars
            .get("indirect_val")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(val, 60.0);
    }

    #[test]
    fn test_indirect_table_column() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("sales".to_string());
        data.add_column(Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
        ));
        model.add_table(data);
        model.add_scalar(
            "total".to_string(),
            Variable::new(
                "total".to_string(),
                None,
                Some("=SUM(INDIRECT(\"sales.revenue\"))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_ok(),
            "INDIRECT table column should calculate successfully"
        );
        let model_result = result.unwrap();
        let val = model_result.scalars.get("total").unwrap().value.unwrap();
        assert_exact!(val, 600.0);
    }

    #[test]
    fn test_offset_function_basic() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "offset_sum".to_string(),
            Variable::new(
                "offset_sum".to_string(),
                None,
                // D3:D7, beside a table of one column: empty cells, whose
                // SUM is 0 in Excel (E-OFFSET-ONE-VALUE; Forge gave 20)
                Some("=SUM(OFFSET(data.values, 1, 3))".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_ok(),
            "OFFSET function should calculate successfully"
        );
        let model_result = result.unwrap();
        let val = model_result
            .scalars
            .get("offset_sum")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(val, 0.0);
    }

    #[test]
    fn test_row_function_basic() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "row_num".to_string(),
            Variable::new("row_num".to_string(), None, Some("=ROW()".to_string())),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("row_num").unwrap().value.unwrap();
        assert_exact!(val, 1.0);
    }

    #[test]
    fn test_row_function_in_expression() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "calc".to_string(),
            Variable::new("calc".to_string(), None, Some("=ROW() * 10".to_string())),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("calc").unwrap().value.unwrap();
        assert_exact!(val, 10.0);
    }

    #[test]
    fn test_rows_function_basic() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "row_count".to_string(),
            Variable::new(
                "row_count".to_string(),
                None,
                Some("=ROWS(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("row_count").unwrap().value.unwrap();
        assert_exact!(val, 5.0);
    }

    #[test]
    fn test_rows_function_single_element() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![42.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "row_count".to_string(),
            Variable::new(
                "row_count".to_string(),
                None,
                Some("=ROWS(data.value)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("row_count").unwrap().value.unwrap();
        assert_exact!(val, 1.0);
    }

    #[test]
    fn test_rows_function_in_calculation() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "items".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "calc".to_string(),
            Variable::new(
                "calc".to_string(),
                None,
                Some("=ROWS(data.items) * 10".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("calc").unwrap().value.unwrap();
        assert_exact!(val, 30.0);
    }

    #[test]
    fn test_columns_function_single_column() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "col_count".to_string(),
            Variable::new(
                "col_count".to_string(),
                None,
                Some("=COLUMNS(data.values)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("col_count").unwrap().value.unwrap();
        assert_exact!(val, 1.0);
    }

    #[test]
    fn test_address_absolute() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "cell_ref".to_string(),
            Variable::new(
                "cell_ref".to_string(),
                None,
                Some("=LEN(ADDRESS(1, 1))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("cell_ref").unwrap().value.unwrap();
        assert_exact!(val, 4.0);
    }

    #[test]
    fn test_address_b2() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "cell_ref".to_string(),
            Variable::new(
                "cell_ref".to_string(),
                None,
                Some("=LEN(ADDRESS(2, 2))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("cell_ref").unwrap().value.unwrap();
        assert_exact!(val, 4.0);
    }

    #[test]
    fn test_address_relative() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "cell_ref".to_string(),
            Variable::new(
                "cell_ref".to_string(),
                None,
                Some("=LEN(ADDRESS(1, 1, 4))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("cell_ref").unwrap().value.unwrap();
        assert_exact!(val, 2.0);
    }

    #[test]
    fn test_offset_positive_offset() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "offset_val".to_string(),
            Variable::new(
                "offset_val".to_string(),
                None,
                Some("=OFFSET(data.values, 2, 0, 1, 1)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_ok(),
            "OFFSET with positive offset should calculate successfully"
        );
        let model_result = result.unwrap();
        // A4 of A2:A6
        let val = model_result.scalars.get("offset_val").unwrap().value;
        assert_eq!(val, Some(30.0));
    }

    #[test]
    fn test_offset_with_sum() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "offset_sum".to_string(),
            Variable::new(
                "offset_sum".to_string(),
                None,
                // C3:C6, empty cells beside a table of one column: SUM 0 in
                // Excel (E-OFFSET-ONE-VALUE; Forge gave 20)
                Some("=SUM(OFFSET(data.values, 1, 2))".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(
            result.is_ok(),
            "OFFSET with SUM should calculate successfully"
        );
        let model_result = result.unwrap();
        let val = model_result
            .scalars
            .get("offset_sum")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(val, 0.0);
    }

    #[test]
    fn test_indirect_column_reference() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("sales".to_string());
        data.add_column(Column::new(
            "revenue".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "total".to_string(),
            Variable::new(
                "total".to_string(),
                None,
                Some("=SUM(INDIRECT(\"sales.revenue\"))".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("total").unwrap().value.unwrap();
        assert_exact!(val, 600.0);
    }

    #[test]
    fn test_indirect_scalar_reference() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "base_rate".to_string(),
            Variable::new("base_rate".to_string(), Some(0.15), None),
        );

        model.add_scalar(
            "rate_multiplied".to_string(),
            Variable::new(
                "rate_multiplied".to_string(),
                None,
                Some("=INDIRECT(\"base_rate\") * 100".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result
            .scalars
            .get("rate_multiplied")
            .unwrap()
            .value
            .unwrap();
        assert_exact!(val, 15.0);
    }

    #[test]
    fn test_indirect_with_index() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "items".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(data);

        model.add_scalar(
            "indirect_index".to_string(),
            Variable::new(
                "indirect_index".to_string(),
                None,
                Some("=INDEX(INDIRECT(\"data.items\"), 2)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let val = result.scalars.get("indirect_index").unwrap().value.unwrap();
        assert_exact!(val, 20.0);
    }

    /// `ADDRESS` as Excel computes it: R1C1 brackets on the relative part,
    /// `sheet_text`, and #VALUE! outside the sheet (it gave `$A$0`).
    #[test]
    fn address_matches_excel() {
        let ctx = EvalContext::new();
        for (formula, text) in [
            ("ADDRESS(2, 3)", "$C$2"),
            ("ADDRESS(2, 3, 2)", "C$2"),
            ("ADDRESS(2, 3, 2, FALSE)", "R2C[3]"),
            ("ADDRESS(2, 3, 3, FALSE)", "R[2]C3"),
            ("ADDRESS(2, 3, 4, FALSE)", "R[2]C[3]"),
            ("ADDRESS(1, 1, 1, TRUE, \"Sheet1\")", "Sheet1!$A$1"),
            ("ADDRESS(1, 1, 1, TRUE, \"My Sheet\")", "'My Sheet'!$A$1"),
            ("ADDRESS(2, 3, 1, FALSE, \"S\")", "S!R2C3"),
        ] {
            assert_eq!(
                eval(formula, &ctx).unwrap(),
                Value::Text(text.to_string()),
                "{formula}"
            );
        }
        for formula in ["ADDRESS(0, 1)", "ADDRESS(1048577, 1)", "ADDRESS(1, 1, 5)"] {
            assert!(eval(formula, &ctx).is_err(), "{formula}");
        }
    }

    /// Rows, columns and `abs_num` are cut to whole numbers, as Excel cuts
    /// them; one past the sheet, or no place in the array, is an error.
    #[test]
    fn offsets_and_addresses_are_whole_places() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[10.0, 20.0, 30.0]))]);
        h::is_exactly_in("OFFSET(t.v, 1.9, 0, 1, 1)", &ctx, 20.0);
        h::is_exactly_in("OFFSET(t.v, -0.5, 0, 1, 1)", &ctx, 10.0);
        h::is_exactly("OFFSET(5, 0.5, -0.5)", 5.0);
        h::fails_with("OFFSET(5, 1, 0)", "cannot offset");
        assert_eq!(h::text("ADDRESS(1.9, 2.9)"), "$B$1");
        assert_eq!(h::text("ADDRESS(1048576, 16384)"), "$XFD$1048576");
        assert_eq!(h::text("ADDRESS(1, 1, 4.9)"), "A1");
        h::fails_with("ADDRESS(1048577, 1)", "row out of range");
        h::fails_with("ADDRESS(1E+20, 1)", "row out of range");
        h::fails_with("ADDRESS(0.5, 1)", "row out of range");
        h::fails_with("ADDRESS(1, 16385)", "column out of range");
        h::fails_with("ADDRESS(1, -1)", "column out of range");
        h::fails_with("ADDRESS(1, 1, 1E+20)", "abs_num");
        h::fails_with("ADDRESS(1, 1, 0)", "abs_num");
        assert_eq!(col_to_letter(26), "Z");
        assert_eq!(col_to_letter(27), "AA");
        assert_eq!(col_to_letter(16384), "XFD");
    }

    /// Text where a number goes, or an argument that is an error, is an error
    #[test]
    fn an_argument_that_is_no_number_fails() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0]))]);
        assert!(
            h::error_in("OFFSET(t.v, \"x\", 0)", &ctx).contains("rows must be a number"),
            "OFFSET(t.v, \"x\", 0)"
        );
        assert!(
            h::error_in("OFFSET(t.v, 0, \"x\")", &ctx).contains("cols must be a number"),
            "OFFSET(t.v, 0, \"x\")"
        );
        assert!(
            h::error_in("ADDRESS(\"x\", 1)", &ctx).contains("row must be a number"),
            "ADDRESS(\"x\", 1)"
        );
        assert!(
            h::error_in("ADDRESS(1, \"x\")", &ctx).contains("column must be a number"),
            "ADDRESS(1, \"x\")"
        );
        assert!(
            h::error_in("ADDRESS(1, 1, 1/0)", &ctx).contains(""),
            "ADDRESS(1, 1, 1/0)"
        );
    }

    /// An error in any argument is passed on, and text where a number is
    /// needed is refused
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::each_argument;
        crate::core::array_calculator::evaluator::tests::fails_with(
            "INDIRECT(nope)",
            "Unknown variable: nope",
        );
        each_argument(
            "OFFSET",
            &[
                ("{1, 2, 3}", None),
                ("1", Some("OFFSET: rows must be a number")),
                ("0", Some("OFFSET: cols must be a number")),
            ],
        );
        each_argument(
            "ADDRESS",
            &[
                ("1", Some("ADDRESS: row must be a number")),
                ("1", Some("ADDRESS: column must be a number")),
                ("1", None),
                ("TRUE", None),
                ("\"S\"", None),
            ],
        );
        each_argument("ROWS", &[("{1, 2}", None)]);
    }

    /// INDIRECT finds a scalar or a table's column, and nothing else
    #[test]
    fn indirect_finds_a_scalar_or_a_column() {
        use crate::core::array_calculator::evaluator::tests as h;
        let mut ctx = h::table(&[("col", h::numbers(&[1.0, 2.0]))]);
        ctx.scalars.insert("rate".into(), Value::Number(0.5));
        h::is_exactly_in("INDIRECT(\"rate\")", &ctx, 0.5);
        h::is_exactly_in("SUM(INDIRECT(\"t.col\"))", &ctx, 3.0);
        // A formula the context does not hold yet: the order is named
        let mut later = ctx.clone();
        later.formula_names = std::rc::Rc::new(std::iter::once("s.w".to_string()).collect());
        h::fails_in(
            "INDIRECT(\"s.w\")",
            &later,
            "INDIRECT: s.w is a formula not calculated before this formula",
        );
        for missing in ["t.nope", "nope.col", "nope"] {
            h::fails_in(
                &format!("INDIRECT(\"{missing}\")"),
                &ctx,
                &format!("INDIRECT: cannot resolve '{missing}'"),
            );
        }
    }

    /// INDIRECT reads a formula column as SUM(d.k) does
    /// (E-INDIRECT-FORMULA-COLUMN): on the item's model, SUM(INDIRECT("d.k"))
    /// is 2 x (10 + 20 + 30) = 120 and SUM(INDIRECT("d.r")) 1 + 2 + 3 = 6, by
    /// hand, and INDIRECT("s.w") 7 x 3 = 21 (`LibreOffice` 26 reads a formula
    /// column's range the same: refs.py `i_formula_column`). Forge refused
    /// the two columns with 'cannot resolve'. A text built in the formula
    /// cannot order it: refused, with the way round named
    #[test]
    fn indirect_reads_a_formula_column() {
        let text = "_forge_version: \"5.4.0\"\nd:\n  a: [10, 20, 30]\n  k: \"=a * 2\"\n  \
                    r: \"=ROW()\"\ns:\n  v: {value: 7}\n  w: {formula: \"=s.v * 3\"}\n  \
                    x: {formula: \"=SUM(INDIRECT(\\\"d.k\\\"))\"}\n  \
                    y: {formula: \"=SUM(INDIRECT(\\\"d.r\\\"))\"}\n  \
                    z: {formula: \"=INDIRECT(\\\"s.w\\\")\"}\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let result = ArrayCalculator::new(model).calculate_all();
        assert!(result.is_ok(), "{:?}", result.err());
        let scalars = result.map(|r| r.scalars).unwrap_or_default();
        assert_eq!(scalars["s.x"].value, Some(120.0));
        assert_eq!(scalars["s.y"].value, Some(6.0));
        assert_eq!(scalars["s.z"].value, Some(21.0));
    }

    /// R1C1 with `abs_num` 1 is absolute both ways; ROWS of one value is 1;
    /// COLUMNS of a table is its number of columns
    #[test]
    fn r1c1_rows_and_columns() {
        use crate::core::array_calculator::evaluator::tests as h;
        assert_eq!(h::text("ADDRESS(2, 3, 1, FALSE)"), "R2C3");
        h::is_exactly("ROWS(5)", 1.0);
        h::is_exactly_in("COLUMNS(t)", &h::sweep_table(), 4.0);
    }

    // COLUMNS works out its argument: an error in it is the answer, and an
    // unknown function or a wrong argument count is refused (E-COLUMNS-IGNORES-ITS-ARGUMENT).
    // Figures from Excel's documentation and LibreOffice 26: COLUMNS(1/0) is
    // #DIV/0!, COLUMNS(NA()) is #N/A.
    #[test]
    fn columns_works_out_its_argument() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::fails_with("COLUMNS(1/0)", "Division by zero");
        h::fails_with("COLUMNS(NA())", "#N/A");
        h::fails_with("COLUMNS(UNKNOWNFN(1))", "Unknown function: UNKNOWNFN");
        h::fails_with(
            "COLUMNS(UNIQUE({1,2,1}, TRUE))",
            "UNIQUE requires 1 argument(s), got 2",
        );
        h::is_exactly("IFERROR(COLUMNS(1/0), -1)", -1.0);
    }

    /// Absolute and relative parts of an address, and a name that is no
    /// table has one column
    #[test]
    fn rows_columns_and_addresses() {
        use crate::core::array_calculator::evaluator::tests as h;
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("x".into(), Value::Number(3.0));
        h::is_exactly_in("COLUMNS(x)", &ctx, 1.0);
        assert_eq!(h::text("ADDRESS(2, 3, 3)"), "$C2");
    }

    /// `ROW()` is the row the formula is in, also inside an argument read as
    /// a whole column, where it was 1 in every row. By hand, for 3, 1, 2 and
    /// in the third row: 6 x 3, a running total of all three, the last one
    /// alone, and the 1 of each row before the third; `LibreOffice` 24.2
    /// gives 18, 6, 2 and 6 from Forge's export
    #[test]
    fn row_is_the_formulas_row_inside_a_whole_column() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[
            ("n", h::numbers(&[3.0, 1.0, 2.0])),
            ("k", h::numbers(&[1.0, 2.0, 3.0])),
        ]);
        for (formula, by_row) in [
            ("SUM(t.n * ROW())", [6.0, 12.0, 18.0]),
            ("SUMPRODUCT(t.n * ROW())", [6.0, 12.0, 18.0]),
            ("SUM(IF(t.k <= ROW(), t.n, 0))", [3.0, 4.0, 6.0]),
            ("SUM(IF(ROW() > 1, t.n, 0))", [0.0, 6.0, 6.0]),
            ("SUM(OFFSET(t.n, 0, 0, ROW()))", [3.0, 4.0, 6.0]),
            ("SUM(OFFSET(t.n, ROW() - 1, 0, 1, 1))", [3.0, 1.0, 2.0]),
            // ISEVEN is worked at each item, whose row is not the formula's:
            // 2 and 0 are even and 1 is not, so twice the row, and 1
            (
                "SUM(IFS(t.n > 9, 0, ISEVEN(t.n - 1), ROW(), TRUE, 1))",
                [3.0, 5.0, 7.0],
            ),
        ] {
            for (row, expected) in by_row.into_iter().enumerate() {
                h::is_exactly_in(formula, &ctx.clone().with_row(row, 3), expected);
            }
        }
        // Outside a table there is no row but the first
        h::is_exactly_in("SUM(t.n * ROW())", &ctx, 6.0);
        h::is_exactly_in(
            "SUM(IFS(t.n > 9, 0, ISEVEN(t.n - 1), ROW(), TRUE, 1))",
            &ctx,
            3.0,
        );
    }

    /// ROW counts a table's rows from 1, as `ROW()` does: the row a column is
    /// read at in a row formula, every row where the column is read whole;
    /// only a table column has rows
    #[test]
    fn row_of_a_column_is_its_row_number() {
        use crate::core::array_calculator::evaluator::tests as h;
        let mut ctx = h::table(&[("a", h::numbers(&[10.0, 20.0, 30.0]))]);
        ctx.tables.insert(
            "u".to_string(),
            std::iter::once(("b".to_string(), h::numbers(&[1.0, 2.0]).into())).collect(),
        );
        ctx.scalars.insert("x".into(), Value::Number(3.0));
        // Read whole: 1, 2, 3, so SUM is 6 and the last row is 3
        assert_eq!(
            eval("ROW(t.a)", &ctx).unwrap(),
            Value::Array(h::numbers(&[1.0, 2.0, 3.0]).into())
        );
        h::is_exactly_in("SUM(ROW(t.a))", &ctx, 6.0);
        h::is_exactly_in("MAX(ROW(t.a)) * 10", &ctx, 30.0);
        // In the second row of a row formula it is 2, as ROW() is
        let row = ctx.clone().with_row(1, 3);
        h::is_exactly_in("ROW(t.a)", &row, 2.0);
        h::is_exactly_in("ROW(t.a) * t.a", &row, 40.0);
        h::is_exactly_in("ROW()", &row, 2.0);
        // A table of another length is not read row by row
        h::fails_in("ROW(u.b)", &row, "Row count mismatch");
        for formula in ["ROW(x)", "ROW(1 + 2)", "ROW(\"t.a\")"] {
            h::fails_in(formula, &ctx, "#VALUE!: ROW needs a table column");
        }
        h::fails_in("ROW(t.nope)", &ctx, "Unknown column: t.nope");
        assert!(eval("ROW(t.a, 1)", &ctx).is_err());
    }

    /// A context of table `t`, columns `a` and `b` (1 and 2), evaluating a
    /// row formula of `t` in column `column`, if any
    fn columns_of_t(column: Option<usize>) -> EvalContext {
        use crate::core::array_calculator::evaluator::tests as h;
        let mut ctx = h::table(&[
            ("a", h::numbers(&[10.0, 20.0])),
            ("b", h::numbers(&[1.0, 2.0])),
        ]);
        for (name, values) in [("a", [10.0, 20.0]), ("b", [1.0, 2.0])] {
            ctx.scalars
                .insert(name.into(), Value::Array(h::numbers(&values).into()));
        }
        ctx.scalars.insert("x".into(), Value::Number(3.0));
        let numbers = [("a".to_string(), 1), ("b".to_string(), 2)];
        ctx.column_numbers = std::rc::Rc::new(
            std::iter::once(("t".to_string(), numbers.into_iter().collect())).collect(),
        );
        ctx.formula_table = Some("t".into());
        ctx.formula_column = column;
        ctx
    }

    /// COLUMN is the formula's own column, or the column named, numbered as
    /// the table is laid out; what is not a table column has no number
    #[test]
    fn column_is_the_number_of_a_table_column() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = columns_of_t(Some(2)).with_row(1, 2);
        h::is_exactly_in("COLUMN()", &ctx, 2.0);
        h::is_exactly_in("COLUMN(a)", &ctx, 1.0);
        h::is_exactly_in("COLUMN(t.b) * 10", &ctx, 20.0);
        h::is_exactly_in("SUM(COLUMN(t.a), COLUMN())", &ctx, 3.0);
        for formula in ["COLUMN(x)", "COLUMN(1 + 2)", "COLUMN(\"t.a\")"] {
            h::fails_in(formula, &ctx, "#VALUE!: COLUMN needs a table column");
        }
        h::fails_in("COLUMN(nope)", &ctx, "Unknown variable: nope");
        h::fails_in("COLUMN(t.nope)", &ctx, "Unknown column: t.nope");
        assert!(eval("COLUMN(a, b)", &ctx).is_err());
        // A table the export does not lay out (an included file's) has no
        // numbers
        let mut unnumbered = ctx.clone();
        unnumbered.tables.insert(
            "u".into(),
            std::iter::once(("c".to_string(), h::numbers(&[1.0, 2.0]).into())).collect(),
        );
        h::fails_in("COLUMN(u.c)", &unnumbered, "COLUMN needs a table column");
        // A scalar `t.a` is read before the column, and has no number, a
        // list among them
        let mut shadowed = ctx.clone();
        shadowed.scalars.insert("t.a".into(), Value::Number(5.0));
        h::fails_in("COLUMN(t.a)", &shadowed, "COLUMN needs a table column");
        shadowed
            .scalars
            .insert("t.a".into(), Value::Array(h::numbers(&[10.0, 20.0]).into()));
        h::fails_in("COLUMN(t.a)", &shadowed, "COLUMN needs a table column");
        // A list LET binds in a row formula is no column of its table
        h::fails_in(
            "LET(z, {1;2}, COLUMN(z))",
            &ctx,
            "COLUMN needs a table column",
        );
        // Outside a row formula: no column of its own, and a bare name is no
        // table's column, but a column named in full has its number
        let mut scalar = columns_of_t(None);
        h::fails_in(
            "COLUMN()",
            &scalar,
            "#VALUE!: COLUMN() is the column of a table's row formula",
        );
        h::is_exactly_in("COLUMN(t.b)", &scalar, 2.0);
        scalar.formula_table = None;
        h::fails_in("COLUMN(a)", &scalar, "COLUMN needs a table column");
    }

    /// In a whole model: a row formula's COLUMN is the letter the export
    /// writes its column in (A is 1), a formula column's and one calculated
    /// row by row with PREV included; a scalar formula's `COLUMN()` is refused
    #[test]
    fn a_models_columns_are_numbered_as_the_export_lays_them_out() {
        use calamine::{Reader, Xlsx};
        let text = "_forge_version: \"5.4.0\"\nt:\n  x: [1, 2, 3]\n  y: \"=COLUMN() * 10\"\n  z: \"=COLUMN(x) + COLUMN(t.y) * x\"\n  w: \"=PREV(w, 0) + COLUMN()\"\ns:\n  n: {formula: \"=COLUMN(t.z)\"}\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        let column = |name: &str| result.tables["t"].columns[name].values.clone();
        assert_eq!(column("y"), ColumnValue::Number(vec![20.0, 20.0, 20.0]));
        // 1 + 2 times x
        assert_eq!(column("z"), ColumnValue::Number(vec![3.0, 5.0, 7.0]));
        // 4, then 4 more each row
        assert_eq!(column("w"), ColumnValue::Number(vec![4.0, 8.0, 12.0]));
        assert_exact!(result.scalars["s.n"].value.unwrap(), 3.0);
        // The export writes x, y, z, w in columns A to D
        let bytes = crate::excel::ExcelExporter::new(result)
            .export_to_buffer()
            .unwrap();
        let mut book = Xlsx::new(std::io::Cursor::new(bytes)).unwrap();
        let sheet = book.worksheet_range("t").unwrap();
        let header: Vec<String> = sheet
            .rows()
            .next()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(header, ["x", "y", "z", "w"]);

        let scalar = "_forge_version: \"5.4.0\"\ns:\n  n: {formula: \"=COLUMN()\"}\n";
        let model = crate::parser::parse_model_text("m.yaml", scalar, &HashMap::new()).unwrap();
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("COLUMN() is the column of a table's row formula"),
            "{err}"
        );
    }
}
